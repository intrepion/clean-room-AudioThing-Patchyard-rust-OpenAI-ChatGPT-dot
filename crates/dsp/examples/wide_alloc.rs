//! Allocation instrumentation is restricted to this independent test binary.
//! It is not a timing benchmark or part of the production engine.
#[path = "support/wide.rs"]
mod wide;
use signalweft_dsp::plan::RenderPlan;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    hint::black_box,
    sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::Relaxed},
};
struct Tracking;
static TRACK: AtomicBool = AtomicBool::new(false);
static LIVE: AtomicI64 = AtomicI64::new(0);
static PEAK: AtomicI64 = AtomicI64::new(0);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static FREES: AtomicUsize = AtomicUsize::new(0);
fn allocated(size: usize) {
    if TRACK.load(Relaxed) {
        ALLOCS.fetch_add(1, Relaxed);
        let now = LIVE.fetch_add(size as i64, Relaxed) + size as i64;
        PEAK.fetch_max(now, Relaxed);
    }
}
fn freed(size: usize) {
    if TRACK.load(Relaxed) {
        FREES.fetch_add(1, Relaxed);
        LIVE.fetch_sub(size as i64, Relaxed);
    }
}
// SAFETY: every allocator operation forwards the original layout/pointer to
// System, and successful operations update only independent atomic counters.
unsafe impl GlobalAlloc for Tracking {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            allocated(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            allocated(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        freed(l.size());
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let next = unsafe { System.realloc(p, l, n) };
        if !next.is_null() {
            freed(l.size());
            allocated(n);
        }
        next
    }
}
#[global_allocator]
static ALLOCATOR: Tracking = Tracking;
fn main() {
    let rack = wide::rack();
    for rate in [44100, 96000] {
        LIVE.store(0, Relaxed);
        PEAK.store(0, Relaxed);
        ALLOCS.store(0, Relaxed);
        FREES.store(0, Relaxed);
        TRACK.store(true, Relaxed);
        let mut plan = RenderPlan::compile(&rack, rate).unwrap();
        assert!(plan.set_monitor(0.1));
        let budget = plan.graph_budget();
        assert_eq!((budget.nodes, budget.cables), (256, 1024));
        let compile_count = ALLOCS.load(Relaxed);
        let retained = LIVE.load(Relaxed);
        let peak = PEAK.load(Relaxed);
        let (before_alloc, before_free) = (ALLOCS.load(Relaxed), FREES.load(Relaxed));
        let mut output = [[0.; 2]; 128];
        for _ in 0..128 {
            for frame in &mut output {
                *frame = plan.sample_stereo_input(black_box([0.25, -0.125]));
            }
            black_box(&output);
        }
        assert_eq!(ALLOCS.load(Relaxed), before_alloc);
        assert_eq!(FREES.load(Relaxed), before_free);
        assert_eq!(LIVE.load(Relaxed), retained);
        assert!(
            output
                .iter()
                .flatten()
                .all(|v| v.is_finite() && v.abs() <= 0.1)
        );
        assert!(output.iter().any(|v| v[0].abs() > 1e-5));
        drop(plan);
        assert_eq!(LIVE.load(Relaxed), 0);
        TRACK.store(false, Relaxed);
        assert!(retained > 0 && peak <= 8 * 1024 * 1024);
        println!(
            "{rate} Hz, 256 nodes/1024 edges: {compile_count} compile allocations, {retained} retained bytes, {peak} peak tracked bytes, zero render allocations/frees, all tracked storage released"
        );
    }
}
