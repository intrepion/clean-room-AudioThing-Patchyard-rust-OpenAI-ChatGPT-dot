//! Minimal C ABI for native mobile clients. Graph edits require stopped playback;
//! one render caller owns the plan, and the monitor mailbox alone is concurrent.
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, NodeId, Port, Rack},
};
use std::{
    cell::UnsafeCell,
    collections::BTreeMap,
    sync::atomic::{AtomicU64, Ordering},
};
struct PortableState {
    canonical: String,
    ids: BTreeMap<u32, NodeId>,
}
struct State {
    rack: Rack,
    plan: RenderPlan,
    portable: Option<PortableState>,
    legacy_frequency: BTreeMap<NodeId, f64>,
    export: Vec<u8>,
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
            state: UnsafeCell::new(State {
                rack,
                plan,
                portable: None,
                legacy_frequency: BTreeMap::new(),
                export: Vec::new(),
            }),
            monitor: AtomicU64::new(0.0_f64.to_bits()),
        })
    }
    fn edit(&mut self, change: impl FnOnce(&mut Rack) -> Option<u32>) -> u32 {
        let state = self.state.get_mut();
        if state.portable.is_some() {
            return 0;
        }
        let mut rack = state.rack.clone();
        let Some(result) = change(&mut rack) else {
            return 0;
        };
        let Ok(mut plan) = RenderPlan::compile(&rack, self.rate) else {
            return 0;
        };
        let mut frequencies = state.legacy_frequency.clone();
        frequencies.retain(|id, _| rack.kind(*id).is_some());
        for (&id, &hz) in &frequencies {
            if !plan.set_frequency(id, hz) {
                return 0;
            }
        }
        *state = State {
            rack,
            plan,
            portable: None,
            legacy_frequency: frequencies,
            export: Vec::new(),
        };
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
    let rack = Rack::default();
    let Ok(plan) = RenderPlan::compile(&rack, e.rate) else {
        return 0;
    };
    *e.state.get_mut() = State {
        rack,
        plan,
        portable: None,
        legacy_frequency: BTreeMap::new(),
        export: Vec::new(),
    };
    e.monitor.store(0.0_f64.to_bits(), Ordering::Release);
    1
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
    let state = e.state.get_mut();
    if state.portable.is_some() {
        return 0;
    }
    if !state.plan.set_frequency(id, hz) {
        return 0;
    }
    state.legacy_frequency.insert(id, hz);
    state.export.clear();
    1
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

/// Independent, read-only portable review. Never opens a device, file, or
/// network connection; the caller owns the explicit bounded input bytes.
pub struct SignalweftPatchReview {
    doc: signalweft_patch_format::ValidatedPatch,
}
/// # Safety
/// bytes must point to a readable len-byte region until this call returns.
/// A null pointer or oversized length is rejected before dereferencing.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_patch_review_create(
    bytes: *const u8,
    len: usize,
) -> *mut SignalweftPatchReview {
    if bytes.is_null() || len == 0 || len > signalweft_patch_format::MAX_PATCH_BYTES {
        return std::ptr::null_mut();
    }
    let bytes = unsafe { std::slice::from_raw_parts(bytes, len) };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return std::ptr::null_mut();
    };
    let Ok(doc) = signalweft_patch_format::decode(text) else {
        return std::ptr::null_mut();
    };
    Box::into_raw(Box::new(SignalweftPatchReview { doc }))
}
/// # Safety
/// review is null or uniquely owned live handle. No concurrent query during destroy.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_patch_review_destroy(review: *mut SignalweftPatchReview) {
    if !review.is_null() {
        drop(unsafe { Box::from_raw(review) });
    }
}
/// # Safety
/// review is null or a live immutable review handle; no concurrent destruction.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_patch_review_info(
    review: *const SignalweftPatchReview,
    field: u32,
) -> u32 {
    let Some(r) = (unsafe { review.as_ref() }) else {
        return 0;
    };
    match field {
        0 => r.doc.nodes().len() as u32,
        1 => r.doc.cables().len() as u32,
        2 => r.doc.features().len() as u32,
        3 => r.doc.next(),
        _ => 0,
    }
}
/// # Safety
/// review is null or a live immutable review handle.
/// Unknown index/field returns u32::MAX, including zero-valued coordinates.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_patch_review_node(
    review: *const SignalweftPatchReview,
    index: u32,
    field: u32,
) -> u32 {
    let Some(n) = (unsafe { review.as_ref() }).and_then(|r| r.doc.nodes().get(index as usize))
    else {
        return u32::MAX;
    };
    match field {
        0 => n.id,
        1 => n.code as u32,
        2 => n.x,
        3 => n.y,
        4 => n.controls.as_ref().map_or(0, |c| c.len() as u32),
        _ => u32::MAX,
    }
}
/// # Safety
/// review is null or live and immutable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_patch_review_control_id(
    review: *const SignalweftPatchReview,
    node: u32,
    index: u32,
) -> u32 {
    let Some(n) = (unsafe { review.as_ref() }).and_then(|r| r.doc.nodes().get(node as usize))
    else {
        return u32::MAX;
    };
    n.controls
        .as_ref()
        .and_then(|c| c.keys().nth(index as usize))
        .and_then(|k| k.parse().ok())
        .unwrap_or(u32::MAX)
}
/// # Safety
/// review is null or live and immutable. NaN is the unavailable sentinel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_patch_review_control_value(
    review: *const SignalweftPatchReview,
    node: u32,
    index: u32,
) -> f64 {
    (unsafe { review.as_ref() })
        .and_then(|r| r.doc.nodes().get(node as usize))
        .and_then(|n| n.controls.as_ref())
        .and_then(|c| c.values().nth(index as usize))
        .copied()
        .unwrap_or(f64::NAN)
}
/// # Safety
/// review is null or live and immutable. NaN means absent/unavailable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_patch_review_frequency(
    review: *const SignalweftPatchReview,
    node: u32,
) -> f64 {
    (unsafe { review.as_ref() })
        .and_then(|r| r.doc.nodes().get(node as usize))
        .and_then(|n| n.hz)
        .unwrap_or(f64::NAN)
}
/// # Safety
/// review is null or live and immutable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_patch_review_cable(
    review: *const SignalweftPatchReview,
    index: u32,
    field: u32,
) -> u32 {
    let Some(c) = (unsafe { review.as_ref() }).and_then(|r| r.doc.cables().get(index as usize))
    else {
        return u32::MAX;
    };
    match field {
        0 => c.from,
        1 => u32::from(c.out),
        2 => c.to,
        3 => u32::from(c.input),
        _ => u32::MAX,
    }
}
/// # Safety
/// review is null or live and immutable. NaN means unavailable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_patch_review_gain(
    review: *const SignalweftPatchReview,
    index: u32,
) -> f64 {
    (unsafe { review.as_ref() })
        .and_then(|r| r.doc.cables().get(index as usize))
        .map_or(f64::NAN, |c| c.gain.unwrap_or(1.))
}
#[cfg(test)]
mod portable_review_tests {
    use super::*;
    #[test]
    fn bounded_local_review_preserves_authored_ids_and_control_data_without_engine() {
        let osc = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::Sine)
            .unwrap();
        let sink = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::StereoOutput)
            .unwrap();
        let text=r#"{"schema":"signalweft.patch","version":1,"metadata":{"name":"Numeric","tags":[]},"patch":{"next":99,"nodes":[{"id":17,"code":OSC,"x":0,"y":8192,"hz":220,"controls":{"0":440}},{"id":9,"code":SINK,"x":22,"y":33}],"cables":[{"from":17,"out":0,"to":9,"in":0,"gain":-0.5}],"macros":[{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]}],"automation":[]}}"#.replace("OSC",&osc.to_string()).replace("SINK",&sink.to_string());
        unsafe {
            assert!(sw_patch_review_create(std::ptr::null(), 20).is_null());
            assert!(sw_patch_review_create(text.as_ptr(), usize::MAX).is_null());
            assert!(sw_patch_review_create(b"invalid".as_ptr(), 7).is_null());
            let r = sw_patch_review_create(text.as_ptr(), text.len());
            assert!(!r.is_null());
            assert_eq!(sw_patch_review_info(r, 0), 2);
            assert_eq!(sw_patch_review_info(r, 1), 1);
            assert_eq!(sw_patch_review_info(r, 2), 2);
            assert_eq!(sw_patch_review_info(r, 3), 99);
            assert_eq!(sw_patch_review_node(r, 0, 0), 17);
            assert_eq!(sw_patch_review_node(r, 0, 2), 0);
            assert_eq!(sw_patch_review_node(r, 0, 3), 8192);
            assert_eq!(sw_patch_review_control_id(r, 0, 0), 0);
            assert_eq!(sw_patch_review_control_value(r, 0, 0), 440.);
            assert_eq!(sw_patch_review_frequency(r, 0), 220.);
            assert_eq!(sw_patch_review_cable(r, 0, 2), 9);
            assert_eq!(sw_patch_review_gain(r, 0), -0.5);
            assert!(sw_patch_review_gain(r, 1).is_nan());
            assert_eq!(sw_patch_review_node(r, 3, 0), u32::MAX);
            sw_patch_review_destroy(r);
            sw_patch_review_destroy(std::ptr::null_mut());
        }
    }
}

/// Atomically prepare a read-only portable playback graph. Legacy graph edits
/// reject while this reviewed state is present; explicit clear transitions back
/// to the legacy editing model. The caller must stop and join before importing.
/// # Safety
/// engine is null or live/exclusive; review is null or live immutable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_patch_import_review(
    engine: *mut SignalweftEngine,
    review: *const SignalweftPatchReview,
) -> u32 {
    use signalweft_patch_format::{
        NATIVE_PORTABLE_FEATURES, compile_timeline, encode_presentation, encode_timeline,
    };
    let (Some(e), Some(r)) = (unsafe { engine.as_mut() }, unsafe { review.as_ref() }) else {
        return 0;
    };
    let doc = &r.doc;
    let Ok(prepared) = doc.build_topology(6, NATIVE_PORTABLE_FEATURES) else {
        return 0;
    };
    let Ok(settings) = doc.scalar_settings(&prepared.ids) else {
        return 0;
    };
    let timeline = doc.timeline();
    let Ok(presentation) = doc.cable_presentation(&prepared.ids) else {
        return 0;
    };
    let Ok(plan) = compile_timeline(&prepared.rack, &settings, &prepared.ids, &timeline, e.rate)
    else {
        return 0;
    };
    let Ok(text) = encode_timeline(
        &prepared.rack,
        &prepared.positions,
        &prepared.ids,
        doc.next(),
        doc.metadata(),
        &settings,
        &timeline,
    ) else {
        return 0;
    };
    let Ok(canonical) = encode_presentation(&text, &prepared.ids, &presentation) else {
        return 0;
    };
    *e.state.get_mut() = State {
        rack: prepared.rack,
        plan,
        portable: Some(PortableState {
            canonical,
            ids: prepared.ids,
        }),
        legacy_frequency: BTreeMap::new(),
        export: Vec::new(),
    };
    e.monitor.store(0.0_f64.to_bits(), Ordering::Release);
    1
}
/// # Safety
/// engine is null or live; stop and join rendering before query.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_patch_runtime_id(engine: *mut SignalweftEngine, authored: u32) -> u32 {
    let Some(e) = (unsafe { engine.as_mut() }) else {
        return 0;
    };
    e.state
        .get_mut()
        .portable
        .as_ref()
        .and_then(|p| p.ids.get(&authored))
        .map_or(0, |id| id.get())
}
/// # Safety
/// stopped exclusive engine. Returns the byte length of an independent local
/// UTF-8 snapshot; legacy state migrates to a numeric portable topology.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_patch_export_prepare(engine: *mut SignalweftEngine) -> usize {
    use signalweft_patch_format::{
        AuthoredTimeline, Metadata, ScalarSettings, ScalarSettingsMap, encode_timeline,
    };
    let Some(e) = (unsafe { engine.as_mut() }) else {
        return 0;
    };
    let s = e.state.get_mut();
    s.export.clear();
    let text = if let Some(p) = &s.portable {
        p.canonical.clone()
    } else {
        let ids: BTreeMap<_, _> = s.rack.nodes().map(|(id, _)| (id.get(), id)).collect();
        let next = ids
            .keys()
            .next_back()
            .copied()
            .unwrap_or(0)
            .saturating_add(1);
        if next > 1_000_000_000 {
            return 0;
        }
        let coords = s
            .rack
            .nodes()
            .enumerate()
            .map(|(i, (id, _))| (id, (32 + (i % 8) as u32 * 250, 64 + (i / 8) as u32 * 180)))
            .collect();
        let settings: ScalarSettingsMap = s
            .legacy_frequency
            .iter()
            .map(|(&id, &hz)| {
                (
                    id,
                    ScalarSettings {
                        hz: Some(hz),
                        ..ScalarSettings::default()
                    },
                )
            })
            .collect();
        let Ok(text) = encode_timeline(
            &s.rack,
            &coords,
            &ids,
            next,
            &Metadata {
                name: "Mobile patch".into(),
                tags: vec![],
            },
            &settings,
            &AuthoredTimeline::default(),
        ) else {
            return 0;
        };
        text
    };
    s.export = text.into_bytes();
    s.export.len()
}
/// # Safety
/// stopped exclusive engine. The returned pointer is valid until the next
/// exclusive edit/export/import or destruction; copy bytes before that.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sw_patch_export_ptr(engine: *mut SignalweftEngine) -> *const u8 {
    let Some(e) = (unsafe { engine.as_mut() }) else {
        return std::ptr::null();
    };
    let out = &e.state.get_mut().export;
    if out.is_empty() {
        std::ptr::null()
    } else {
        out.as_ptr()
    }
}
#[cfg(test)]
mod portable_import_tests {
    use super::*;
    #[test]
    fn portable_import_is_atomic_silent_and_legacy_export_roundtrips() {
        let engine = sw_create(48000);
        unsafe {
            assert_eq!(sw_frequency(engine, 1, 330.), 1);
            let n = sw_patch_export_prepare(engine);
            assert!(n > 0);
            let legacy = std::slice::from_raw_parts(sw_patch_export_ptr(engine), n).to_vec();
            let review = sw_patch_review_create(legacy.as_ptr(), legacy.len());
            assert!(!review.is_null());
            assert_eq!(sw_patch_import_review(engine, review), 1);
            assert_ne!(sw_patch_runtime_id(engine, 1), 0);
            assert_eq!(sw_patch_import_review(engine, std::ptr::null()), 0);
            assert_eq!(sw_add(engine, 0), 0);
            assert_eq!(sw_frequency(engine, 1, 550.), 0);
            let n = sw_patch_export_prepare(engine);
            let restored = std::slice::from_raw_parts(sw_patch_export_ptr(engine), n).to_vec();
            assert_eq!(restored, legacy);
            let mut left = [1f32; 4];
            let mut right = [1f32; 4];
            assert_eq!(
                sw_render_planar(engine, left.as_mut_ptr(), right.as_mut_ptr(), 4),
                1
            );
            assert_eq!(left, [0.; 4]);
            assert_eq!(right, [0.; 4]);
            assert_eq!(sw_clear(engine), 1);
            assert_eq!(sw_patch_runtime_id(engine, 1), 0);
            assert_ne!(sw_add(engine, 0), 0);
            sw_patch_review_destroy(review);
            sw_destroy(engine);
        }
    }
}
