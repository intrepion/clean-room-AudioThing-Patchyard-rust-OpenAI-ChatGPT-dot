//! Minimal C ABI for native mobile clients. Graph edits require stopped playback;
//! one render caller owns the plan, and the monitor mailbox alone is concurrent.
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, NodeId, Port, Rack},
};
use std::{
    cell::UnsafeCell,
    sync::atomic::{AtomicU64, Ordering},
};
struct State {
    rack: Rack,
    plan: RenderPlan,
}
pub struct SignalweftEngine {
    rate: u32,
    state: UnsafeCell<State>,
    monitor: AtomicU64,
}
impl SignalweftEngine {
    fn new(rate: u32) -> Option<Self> {
        let mut rack = Rack::default();
        let osc = rack.add(ModuleKind::Sine).ok()?;
        let output = rack.add(ModuleKind::StereoOutput).ok()?;
        for index in 0..2 {
            rack.connect(Cable {
                source: Port {
                    node: osc,
                    index: 0,
                },
                destination: Port {
                    node: output,
                    index,
                },
            })
            .ok()?;
        }
        let plan = RenderPlan::compile(&rack, rate).ok()?;
        Some(Self {
            rate,
            state: UnsafeCell::new(State { rack, plan }),
            monitor: AtomicU64::new(0.0_f64.to_bits()),
        })
    }
    fn edit(&mut self, change: impl FnOnce(&mut Rack) -> Option<u32>) -> u32 {
        let state = self.state.get_mut();
        let mut rack = state.rack.clone();
        let Some(result) = change(&mut rack) else {
            return 0;
        };
        let Ok(plan) = RenderPlan::compile(&rack, self.rate) else {
            return 0;
        };
        *state = State { rack, plan };
        self.monitor.store(0.0_f64.to_bits(), Ordering::Release);
        result
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn sw_create(rate: u32) -> *mut SignalweftEngine {
    SignalweftEngine::new(rate).map_or(std::ptr::null_mut(), |e| Box::into_raw(Box::new(e)))
}
/// # Safety
/// Handle must be null or a live uniquely owned handle; no calls may overlap destruction.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_destroy(engine: *mut SignalweftEngine) {
    if !engine.is_null() {
        drop(unsafe { Box::from_raw(engine) });
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn sw_module_count() -> u32 {
    ModuleKind::ALL.len() as u32
}
#[unsafe(no_mangle)]
pub extern "C" fn sw_module_name_ptr(code: u32) -> *const u8 {
    ModuleKind::ALL
        .get(code as usize)
        .map_or(std::ptr::null(), |k| k.descriptor().name.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn sw_module_name_len(code: u32) -> usize {
    ModuleKind::ALL
        .get(code as usize)
        .map_or(0, |k| k.descriptor().name.len())
}
/// # Safety
/// Engine must be live, or null; graph edits require stopped and exclusive access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_clear(engine: *mut SignalweftEngine) -> u32 {
    let Some(e) = (unsafe { engine.as_mut() }) else {
        return 0;
    };
    e.edit(|rack| {
        *rack = Rack::default();
        Some(1)
    })
}
/// # Safety
/// Engine must be live or null; graph edits require stopped and exclusive access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_add(engine: *mut SignalweftEngine, code: u32) -> u32 {
    let (Some(e), Some(kind)) = (
        unsafe { engine.as_mut() },
        ModuleKind::ALL.get(code as usize),
    ) else {
        return 0;
    };
    e.edit(|rack| rack.add(*kind).ok().map(NodeId::get))
}
/// # Safety
/// Engine must be live or null; graph edits require stopped and exclusive access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_remove(engine: *mut SignalweftEngine, id: u32) -> u32 {
    let (Some(e), Some(id)) = (unsafe { engine.as_mut() }, NodeId::from_raw(id)) else {
        return 0;
    };
    e.edit(|rack| rack.remove(id).ok().map(|_| 1))
}
fn cable(source: u32, source_port: u8, target: u32, target_port: u8) -> Option<Cable> {
    Some(Cable {
        source: Port {
            node: NodeId::from_raw(source)?,
            index: source_port,
        },
        destination: Port {
            node: NodeId::from_raw(target)?,
            index: target_port,
        },
    })
}
/// # Safety
/// Engine must be live or null; graph edits require stopped and exclusive access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_connect(
    engine: *mut SignalweftEngine,
    source: u32,
    source_port: u8,
    target: u32,
    target_port: u8,
    gain: f64,
) -> u32 {
    let (Some(e), Some(cable)) = (
        unsafe { engine.as_mut() },
        cable(source, source_port, target, target_port),
    ) else {
        return 0;
    };
    e.edit(|rack| {
        rack.connect(cable).ok()?;
        rack.set_cable_gain(cable, gain).ok()?;
        Some(1)
    })
}
/// # Safety
/// Engine must be live or null; graph edits require stopped and exclusive access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_disconnect(
    engine: *mut SignalweftEngine,
    source: u32,
    source_port: u8,
    target: u32,
    target_port: u8,
) -> u32 {
    let (Some(e), Some(cable)) = (
        unsafe { engine.as_mut() },
        cable(source, source_port, target, target_port),
    ) else {
        return 0;
    };
    e.edit(|rack| rack.disconnect(cable).ok().map(|_| 1))
}
/// # Safety
/// Engine must be live or null; parameter edits require stopped and exclusive access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_frequency(engine: *mut SignalweftEngine, id: u32, hz: f64) -> u32 {
    let (Some(e), Some(id)) = (unsafe { engine.as_mut() }, NodeId::from_raw(id)) else {
        return 0;
    };
    u32::from(e.state.get_mut().plan.set_frequency(id, hz))
}
/// Explicit static declaration at a reference rate. -1 denotes unknown.
#[unsafe(no_mangle)]
pub extern "C" fn sw_module_declared_latency_frames(code: u32, rate: u32) -> i32 {
    ModuleKind::ALL
        .get(code as usize)
        .and_then(|k| k.declared_latency_frames(rate))
        .map_or(-1, |n| n as i32)
}
/// # Safety
/// Engine must be live or null. Stop and join rendering and hold exclusive
/// engine ownership before requesting this non-render snapshot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_declared_path_latency(engine: *mut SignalweftEngine, id: u32) -> i64 {
    let (Some(e), Some(id)) = (unsafe { engine.as_mut() }, NodeId::from_raw(id)) else {
        return -3;
    };
    e.state
        .get_mut()
        .plan
        .declared_path_latency(id)
        .map_or(-3, |p| p.packed())
}
/// # Safety
/// Engine must remain live during the call. This isolated atomic operation may overlap rendering.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_monitor(engine: *const SignalweftEngine, gain: f64) -> u32 {
    let Some(e) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    if !(0.0..=0.2).contains(&gain) {
        return 0;
    }
    e.monitor.store(gain.to_bits(), Ordering::Release);
    1
}
/// # Safety
/// A single render caller may use the live engine. Two output arrays must each
/// contain at least 'frames' writable non-overlapping floats. Neither may alias the engine.
/// All graph edits and destruction must wait for callbacks to finish.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_render_planar(
    engine: *const SignalweftEngine,
    left: *mut f32,
    right: *mut f32,
    frames: usize,
) -> u32 {
    let Some(e) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    if left.is_null() || right.is_null() || left == right || frames > 16384 {
        return 0;
    }
    let (left, right) = unsafe {
        (
            std::slice::from_raw_parts_mut(left, frames),
            std::slice::from_raw_parts_mut(right, frames),
        )
    };
    let state = unsafe { &mut *e.state.get() };
    state
        .plan
        .set_monitor(f64::from_bits(e.monitor.load(Ordering::Acquire)));
    for i in 0..frames {
        let [l, r] = state.plan.sample_stereo();
        left[i] = l;
        right[i] = r;
    }
    1
}
/// # Safety
/// A single render caller may use the live engine. Output must have room for
/// 2*frames writable floats, not alias the engine, and be valid for the call.
/// All graph edits and destruction must wait for callbacks to finish.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_render_interleaved(
    engine: *const SignalweftEngine,
    output: *mut f32,
    frames: usize,
) -> u32 {
    let Some(e) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    if output.is_null() || frames > 16384 {
        return 0;
    }
    let buffer = unsafe { std::slice::from_raw_parts_mut(output, frames * 2) };
    let state = unsafe { &mut *e.state.get() };
    state
        .plan
        .set_monitor(f64::from_bits(e.monitor.load(Ordering::Acquire)));
    for frame in buffer.as_chunks_mut::<2>().0 {
        *frame = state.plan.sample_stereo();
    }
    1
}
#[unsafe(no_mangle)]
pub extern "C" fn sw_module_inputs(code: u32) -> u8 {
    ModuleKind::ALL
        .get(code as usize)
        .map_or(0, |k| k.descriptor().inputs)
}
#[unsafe(no_mangle)]
pub extern "C" fn sw_module_outputs(code: u32) -> u8 {
    ModuleKind::ALL
        .get(code as usize)
        .map_or(0, |k| k.descriptor().outputs)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn handles_silent_independent_and_planar_exact() {
        assert!(sw_create(1).is_null());
        let a = sw_create(48000);
        let b = sw_create(48000);
        let (mut left, mut right) = ([0.0; 777], [0.0; 777]);
        let mut interleaved = [0.0; 1554];
        unsafe {
            assert_eq!(
                sw_render_planar(a, left.as_mut_ptr(), right.as_mut_ptr(), 777),
                1
            );
            assert!(left.iter().all(|x| *x == 0.0));
            sw_destroy(a);
            let a = sw_create(48000);
            assert_eq!(sw_monitor(a, 0.1), 1);
            assert_eq!(sw_monitor(b, 0.1), 1);
            assert_eq!(sw_monitor(a, 0.5), 0);
            sw_render_planar(a, left.as_mut_ptr(), right.as_mut_ptr(), 777);
            sw_render_interleaved(b, interleaved.as_mut_ptr(), 777);
            for i in 0..777 {
                assert_eq!(
                    [left[i], right[i]],
                    [interleaved[i * 2], interleaved[i * 2 + 1]]
                );
            }
            assert!(left.iter().any(|x| x.abs() > 0.05));
            assert_eq!(sw_render_interleaved(a, std::ptr::null_mut(), 3), 0);
            assert_eq!(sw_clear(a), 1);
            assert_eq!(
                sw_render_planar(a, left.as_mut_ptr(), right.as_mut_ptr(), 777),
                1
            );
            assert!(left.iter().all(|x| *x == 0.0));
            let osc = sw_add(a, 0);
            let out = sw_add(a, 23);
            assert_ne!(osc, 0);
            assert_ne!(out, 0);
            assert_eq!(sw_connect(a, osc, 0, out, 0, 0.5), 1);
            assert_eq!(sw_connect(a, osc, 0, osc, 0, 1.0), 0);
            sw_destroy(a);
            sw_destroy(b);
            sw_destroy(std::ptr::null_mut());
        }
    }
}

#[cfg(test)]
mod mobile_buffering_tests {
    use super::*;
    fn code(kind: ModuleKind) -> u32 {
        ModuleKind::ALL.iter().position(|&k| k == kind).unwrap() as u32
    }
    #[test]
    fn stopped_mobile_buffering_query_matches_shared_graph_and_distinct_statuses() {
        assert_eq!(
            sw_module_declared_latency_frames(code(ModuleKind::Limiter), 44100),
            221
        );
        assert_eq!(
            sw_module_declared_latency_frames(code(ModuleKind::MultibandLimiter), 96000),
            960
        );
        assert_eq!(
            sw_module_declared_latency_frames(code(ModuleKind::Delay), 48000),
            -1
        );
        assert_eq!(sw_module_declared_latency_frames(u32::MAX, 48000), -1);
        let e = sw_create(48000);
        unsafe {
            assert_eq!(sw_declared_path_latency(std::ptr::null_mut(), 1), -3);
            assert_eq!(sw_declared_path_latency(e, 0), -3);
            assert_eq!(sw_declared_path_latency(e, 2), 0);
            let band = sw_add(e, code(ModuleKind::StereoSpectralBand));
            assert_ne!(band, 0);
            assert_eq!(sw_declared_path_latency(e, band), -2);
            assert_eq!(sw_connect(e, 1, 0, band, 0, 1.), 1);
            assert_eq!(sw_connect(e, band, 0, 2, 0, 1.), 1);
            assert_eq!(sw_declared_path_latency(e, 2), 1024);
            let delay = sw_add(e, code(ModuleKind::Delay));
            assert_ne!(delay, 0);
            assert_eq!(sw_connect(e, 1, 0, delay, 0, 1.), 1);
            assert_eq!(sw_connect(e, delay, 0, 2, 0, 1.), 1);
            assert_eq!(sw_declared_path_latency(e, 2), -1);
            assert_eq!(sw_remove(e, delay), 1);
            assert_eq!(sw_declared_path_latency(e, delay), -3);
            assert_eq!(sw_declared_path_latency(e, 2), 1024);
            sw_destroy(e);
        }
    }
}
