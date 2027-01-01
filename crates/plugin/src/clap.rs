//! Optional CLAP adapter. Host-owned pointers must meet the CLAP ABI contract.
//! Only the documented exclusive lifecycle/audio callbacks access the core;
//! concurrent parameter queries use atomic bits. No native plugin host here.
use crate::{
    GAIN_ID, HostTransport, PluginCore,
    parameter::{self, PARAMETERS},
    state,
    timeline::{HostSnapshot, HostTimeline},
};
use clap_sys::{
    audio_buffer::clap_audio_buffer,
    entry::clap_plugin_entry,
    events::*,
    ext::{audio_ports::*, latency::*, params::*, state::*},
    factory::plugin_factory::*,
    host::clap_host,
    plugin::{clap_plugin, clap_plugin_descriptor},
    process::*,
    stream::{clap_istream, clap_ostream},
    version::{CLAP_VERSION, clap_version_is_compatible},
};
use std::{
    cell::UnsafeCell,
    ffi::{CStr, c_char, c_void},
    mem::{align_of, size_of},
    ptr::{self, null, null_mut},
    sync::atomic::{AtomicU64, AtomicUsize, Ordering},
};

const ID: &CStr = c"com.intrepion.signalweft.stereo";
const EVENT_CAP: usize = 1024;
static ENTRY_USERS: AtomicUsize = AtomicUsize::new(0);
struct Features([*const c_char; 3]);
// These pointers reference immutable static C strings.
unsafe impl Sync for Features {}
static FEATURES: Features = Features([c"audio-effect".as_ptr(), c"stereo".as_ptr(), null()]);
static DESCRIPTOR: clap_plugin_descriptor = clap_plugin_descriptor {
    clap_version: CLAP_VERSION,
    id: ID.as_ptr(),
    name: c"Signalweft Stereo".as_ptr(),
    vendor: c"Intrepion".as_ptr(),
    url: c"https://github.com/intrepion/clean-room-AudioThing-Patchyard-rust-OpenAI-ChatGPT-dot"
        .as_ptr(),
    manual_url: c"".as_ptr(),
    support_url: c"".as_ptr(),
    version: concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast(),
    description: c"Original shared-rack stereo effect; silent until gain is enabled.".as_ptr(),
    features: FEATURES.0.as_ptr(),
};

#[derive(Clone, Copy)]
enum Control {
    Gain(f64),
    Transport(HostSnapshot),
}
#[derive(Clone, Copy)]
struct TimedEvent {
    time: u32,
    control: Control,
}
impl Default for TimedEvent {
    fn default() -> Self {
        Self {
            time: 0,
            control: Control::Gain(0.0),
        }
    }
}
fn host_snapshot(event: &clap_event_transport) -> Option<HostSnapshot> {
    if event.header.size < size_of::<clap_event_transport>() as u32
        || event.header.space_id != CLAP_CORE_EVENT_SPACE_ID
        || event.header.type_ != CLAP_EVENT_TRANSPORT
    {
        return None;
    }
    // The fixed stereo effect is not tempo-dependent. Accept finite positive
    // host tempos outside our internal clock range without dropping audio.
    // Only the internal diagnostic clock is bounded; malformed metadata
    // still rejects the complete block before any parameter mutation.
    let tempo = if event.flags & CLAP_TRANSPORT_HAS_TEMPO != 0 {
        if !event.tempo.is_finite() || event.tempo <= 0.0 || !event.tempo_inc.is_finite() {
            return None;
        }
        Some(event.tempo.clamp(20.0, 300.0))
    } else {
        None
    };
    let transport = HostTransport {
        tempo,
        increment: if tempo.is_some() {
            event.tempo_inc.clamp(-280.0, 280.0)
        } else {
            0.0
        },
        beat_q31: (event.flags & CLAP_TRANSPORT_HAS_BEATS_TIMELINE != 0)
            .then_some(event.song_pos_beats),
        playing: event.flags & CLAP_TRANSPORT_IS_PLAYING != 0,
    };
    let has_beats = event.flags & CLAP_TRANSPORT_HAS_BEATS_TIMELINE != 0;
    let has_seconds = event.flags & CLAP_TRANSPORT_HAS_SECONDS_TIMELINE != 0;
    let loop_active = event.flags & CLAP_TRANSPORT_IS_LOOP_ACTIVE != 0;
    let snapshot = HostSnapshot {
        transport,
        timeline: HostTimeline {
            seconds_q31: has_seconds.then_some(event.song_pos_seconds),
            bar: has_beats.then_some((event.bar_number, event.bar_start)),
            signature: (event.flags & CLAP_TRANSPORT_HAS_TIME_SIGNATURE != 0)
                .then_some((event.tsig_num, event.tsig_denom)),
            loop_active,
            loop_beats: (loop_active && has_beats)
                .then_some((event.loop_start_beats, event.loop_end_beats)),
            loop_seconds: (loop_active && has_seconds)
                .then_some((event.loop_start_seconds, event.loop_end_seconds)),
            recording: event.flags & CLAP_TRANSPORT_IS_RECORDING != 0,
            preroll: event.flags & CLAP_TRANSPORT_IS_WITHIN_PRE_ROLL != 0,
        },
    };
    snapshot.valid().then_some(snapshot)
}
struct Instance {
    core: UnsafeCell<PluginCore>,
    gain: AtomicU64,
    host: *const clap_host,
    events: UnsafeCell<[TimedEvent; EVENT_CAP]>,
}

// SAFETY: audio/lifecycle writes follow the host's exclusive callback contract;
// read-only parameter queries access only the atomic gain.
unsafe impl Sync for Instance {}

// The sign bit is unused by canonical nonnegative gain; it marks a pending
// state load. One atomic word avoids a stale automation write losing a load.
const PENDING: u64 = 1 << 63;
fn bits(gain: f64) -> u64 {
    if gain == 0. { 0 } else { gain.to_bits() }
}
fn current(i: &Instance) -> f64 {
    f64::from_bits(i.gain.load(Ordering::Acquire) & !PENDING)
}
fn apply_pending(i: &Instance, core: &mut PluginCore) {
    if core.phase() == crate::Phase::Created {
        return;
    }
    let old = i.gain.load(Ordering::Acquire);
    if old & PENDING != 0
        && i.gain
            .compare_exchange(old, old & !PENDING, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    {
        core.set_gain(f64::from_bits(old & !PENDING));
    }
}
unsafe fn instance<'a>(plugin: *const clap_plugin) -> Option<&'a Instance> {
    // Host guarantees lifetime of returned plugin handle until destroy.
    unsafe { plugin.as_ref()?.plugin_data.cast::<Instance>().as_ref() }
}

unsafe extern "C" fn entry_init(_: *const c_char) -> bool {
    ENTRY_USERS
        .try_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_add(1))
        .is_ok()
}
unsafe extern "C" fn entry_deinit() {
    let _ = ENTRY_USERS.try_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_sub(1));
}
// The factory count callback has the precise factory-pointer ABI.
unsafe extern "C" fn count(_: *const clap_plugin_factory) -> u32 {
    1
}
unsafe extern "C" fn descriptor(
    _: *const clap_plugin_factory,
    index: u32,
) -> *const clap_plugin_descriptor {
    if index == 0 { &DESCRIPTOR } else { null() }
}
unsafe extern "C" fn create(
    _: *const clap_plugin_factory,
    host: *const clap_host,
    id: *const c_char,
) -> *const clap_plugin {
    let Some(host) = (unsafe { host.as_ref() }) else {
        return null();
    };
    if !clap_version_is_compatible(host.clap_version)
        || id.is_null()
        || unsafe { CStr::from_ptr(id) } != ID
    {
        return null();
    }
    let data = Box::new(Instance {
        core: UnsafeCell::new(PluginCore::default()),
        gain: AtomicU64::new(0),
        host: ptr::from_ref(host),
        events: UnsafeCell::new([TimedEvent::default(); EVENT_CAP]),
    });
    Box::into_raw(Box::new(clap_plugin {
        desc: &DESCRIPTOR,
        plugin_data: Box::into_raw(data).cast(),
        init: Some(init),
        destroy: Some(destroy),
        activate: Some(activate),
        deactivate: Some(deactivate),
        start_processing: Some(start),
        stop_processing: Some(stop),
        reset: Some(reset),
        process: Some(process),
        get_extension: Some(extension),
        on_main_thread: Some(on_main_thread),
    }))
}
static FACTORY: clap_plugin_factory = clap_plugin_factory {
    get_plugin_count: Some(count),
    get_plugin_descriptor: Some(descriptor),
    create_plugin: Some(create),
};
unsafe extern "C" fn get_factory(id: *const c_char) -> *const c_void {
    if ENTRY_USERS.load(Ordering::Acquire) > 0
        && !id.is_null()
        && unsafe { CStr::from_ptr(id) } == CLAP_PLUGIN_FACTORY_ID
    {
        ptr::from_ref(&FACTORY).cast()
    } else {
        null()
    }
}
#[unsafe(no_mangle)]
pub static clap_entry: clap_plugin_entry = clap_plugin_entry {
    clap_version: CLAP_VERSION,
    init: Some(entry_init),
    deinit: Some(entry_deinit),
    get_factory: Some(get_factory),
};

unsafe extern "C" fn init(p: *const clap_plugin) -> bool {
    unsafe { instance(p).is_some_and(|i| (&mut *i.core.get()).init()) }
}
unsafe extern "C" fn destroy(p: *const clap_plugin) {
    if !p.is_null() {
        // Host has retired all callbacks, and may destroy a failed-init instance.
        let plugin = unsafe { Box::from_raw(p.cast_mut()) };
        unsafe { drop(Box::from_raw(plugin.plugin_data.cast::<Instance>())) };
    }
}
unsafe extern "C" fn activate(p: *const clap_plugin, rate: f64, min: u32, max: u32) -> bool {
    unsafe {
        instance(p).is_some_and(|i| {
            let core = &mut *i.core.get();
            if core.phase() == crate::Phase::Initialized {
                apply_pending(i, core);
            }
            core.activate(rate, min, max)
        })
    }
}
unsafe extern "C" fn deactivate(p: *const clap_plugin) {
    if let Some(i) = unsafe { instance(p) } {
        unsafe { (&mut *i.core.get()).deactivate() };
    }
}
unsafe extern "C" fn start(p: *const clap_plugin) -> bool {
    unsafe { instance(p).is_some_and(|i| (&mut *i.core.get()).start()) }
}
unsafe extern "C" fn stop(p: *const clap_plugin) {
    if let Some(i) = unsafe { instance(p) } {
        unsafe { (&mut *i.core.get()).stop() };
    }
}
unsafe extern "C" fn reset(p: *const clap_plugin) {
    if let Some(i) = unsafe { instance(p) } {
        let core = unsafe { &mut *i.core.get() };
        apply_pending(i, core);
        core.reset();
    }
}
unsafe extern "C" fn on_main_thread(_: *const clap_plugin) {}

fn range(address: *mut f32, frames: usize) -> Option<std::ops::Range<usize>> {
    let base = address as usize;
    if base == 0 || !base.is_multiple_of(align_of::<f32>()) {
        return None;
    }
    Some(base..base.checked_add(frames.checked_mul(size_of::<f32>())?)?)
}
fn overlaps(a: &std::ops::Range<usize>, b: &std::ops::Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}
unsafe fn channels(buf: clap_audio_buffer, frames: usize) -> Option<[*mut f32; 2]> {
    if buf.channel_count != 2 || buf.data32.is_null() || !buf.data64.is_null() {
        return None;
    }
    let pointers = unsafe { [*buf.data32, *buf.data32.add(1)] };
    range(pointers[0], frames)?;
    range(pointers[1], frames)?;
    Some(pointers)
}
fn valid_aliases(input: [*mut f32; 2], output: [*mut f32; 2], frames: usize) -> bool {
    let (Some(il), Some(ir), Some(ol), Some(or)) = (
        range(input[0], frames),
        range(input[1], frames),
        range(output[0], frames),
        range(output[1], frames),
    ) else {
        return false;
    };
    !overlaps(&ol, &or)
        && !overlaps(&il, &or)
        && !overlaps(&ir, &ol)
        && (il == ol || !overlaps(&il, &ol))
        && (ir == or || !overlaps(&ir, &or))
}

unsafe fn read_events(
    list: *const clap_input_events,
    frames: u32,
    scratch: &mut [TimedEvent; EVENT_CAP],
) -> Option<usize> {
    let Some(list_ref) = (unsafe { list.as_ref() }) else {
        return Some(0);
    };
    let size = unsafe { list_ref.size?(list) } as usize;
    if size > EVENT_CAP {
        return None;
    }
    let get = list_ref.get?;
    let mut count = 0;
    let mut previous = 0;
    for index in 0..size {
        let event_ptr = unsafe { get(list, index as u32) };
        let event = unsafe { event_ptr.as_ref()? };
        if event.size < size_of::<clap_event_header>() as u32
            || event.time >= frames
            || event.time < previous
        {
            return None;
        }
        previous = event.time;
        if event.space_id != CLAP_CORE_EVENT_SPACE_ID {
            continue;
        }
        if event.type_ == CLAP_EVENT_TRANSPORT {
            if event.size < size_of::<clap_event_transport>() as u32 {
                return None;
            }
            let change = unsafe { ptr::read_unaligned(event_ptr.cast::<clap_event_transport>()) };
            scratch[count] = TimedEvent {
                time: event.time,
                control: Control::Transport(host_snapshot(&change)?),
            };
            count += 1;
            continue;
        }
        if event.type_ != CLAP_EVENT_PARAM_VALUE {
            continue;
        }
        if event.size < size_of::<clap_event_param_value>() as u32 {
            return None;
        }
        let change = unsafe { ptr::read_unaligned(event_ptr.cast::<clap_event_param_value>()) };
        if change.param_id != GAIN_ID
            || change.note_id != -1
            || change.port_index != -1
            || change.channel != -1
            || change.key != -1
        {
            continue;
        }
        if !parameter::descriptor(change.param_id).is_some_and(|p| p.accepts(change.value)) {
            return None;
        }
        scratch[count] = TimedEvent {
            time: event.time,
            control: Control::Gain(change.value),
        };
        count += 1;
    }
    Some(count)
}
fn apply(i: &Instance, core: &mut PluginCore, event: TimedEvent) {
    match event.control {
        Control::Gain(value) => {
            if core.set_gain(value) {
                let old = i.gain.load(Ordering::Acquire);
                if old & PENDING == 0 {
                    let _ = i.gain.compare_exchange(
                        old,
                        bits(value),
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    );
                }
            }
        }
        Control::Transport(host) => {
            core.host_snapshot(host);
        }
    }
}

unsafe extern "C" fn process(
    p: *const clap_plugin,
    block: *const clap_process,
) -> clap_process_status {
    let (Some(i), Some(block)) = (unsafe { instance(p) }, unsafe { block.as_ref() }) else {
        return CLAP_PROCESS_ERROR;
    };
    let core = unsafe { &mut *i.core.get() };
    let frames = block.frames_count as usize;
    if !core.accepts_frames(block.frames_count)
        || block.audio_inputs_count != 1
        || block.audio_outputs_count != 1
        || block.audio_inputs.is_null()
        || block.audio_outputs.is_null()
    {
        return CLAP_PROCESS_ERROR;
    }
    let Some(input) = (unsafe { channels(ptr::read(block.audio_inputs), frames) }) else {
        return CLAP_PROCESS_ERROR;
    };
    let Some(output) = (unsafe { channels(ptr::read(block.audio_outputs), frames) }) else {
        return CLAP_PROCESS_ERROR;
    };
    if !valid_aliases(input, output, frames) {
        return CLAP_PROCESS_ERROR;
    }
    let scratch = unsafe { &mut *i.events.get() };
    let initial = if block.transport.is_null() {
        Some(HostSnapshot {
            transport: HostTransport {
                tempo: None,
                increment: 0.0,
                beat_q31: None,
                playing: false,
            },
            timeline: HostTimeline::default(),
        })
    } else {
        unsafe { block.transport.as_ref() }
            .and_then(host_snapshot)
            .filter(|_| unsafe { (*block.transport).header.time == 0 })
    };
    let parsed = initial.zip(unsafe { read_events(block.in_events, block.frames_count, scratch) });
    let Some((initial, count)) = parsed else {
        for channel in output {
            unsafe { ptr::write_bytes(channel, 0, frames) };
        }
        unsafe {
            (*block.audio_outputs).constant_mask = 3;
        }
        return CLAP_PROCESS_ERROR;
    };
    apply_pending(i, core);
    core.host_snapshot(initial);
    let mut event = 0;
    for frame in 0..frames {
        while event < count && scratch[event].time == frame as u32 {
            apply(i, core, scratch[event]);
            event += 1;
        }
        // Load both channels first, permitting exact in-place pairs without borrowing aliasing slices.
        let pair = unsafe { [*input[0].add(frame), *input[1].add(frame)] };
        let result = core.sample(pair);
        unsafe {
            *output[0].add(frame) = result[0];
            *output[1].add(frame) = result[1];
        }
    }
    unsafe {
        (*block.audio_outputs).constant_mask = 0;
    }
    CLAP_PROCESS_CONTINUE
}

fn copy_text<const N: usize>(dest: &mut [c_char; N], text: &[u8]) {
    for (slot, byte) in dest.iter_mut().zip(text.iter().take(N - 1)) {
        *slot = *byte as c_char;
    }
}
unsafe extern "C" fn port_count(_: *const clap_plugin, _: bool) -> u32 {
    1
}
unsafe extern "C" fn port_info(
    _: *const clap_plugin,
    index: u32,
    is_input: bool,
    info: *mut clap_audio_port_info,
) -> bool {
    if index != 0 || info.is_null() {
        return false;
    }
    let mut name = [0; clap_sys::string_sizes::CLAP_NAME_SIZE];
    copy_text(
        &mut name,
        if is_input {
            b"Stereo input"
        } else {
            b"Stereo output"
        },
    );
    unsafe {
        info.write(clap_audio_port_info {
            id: if is_input { 10 } else { 11 },
            name,
            flags: CLAP_AUDIO_PORT_IS_MAIN,
            channel_count: 2,
            port_type: CLAP_PORT_STEREO.as_ptr(),
            in_place_pair: if is_input { 11 } else { 10 },
        });
    }
    true
}
static PORTS: clap_plugin_audio_ports = clap_plugin_audio_ports {
    count: Some(port_count),
    get: Some(port_info),
};
unsafe extern "C" fn param_count(_: *const clap_plugin) -> u32 {
    PARAMETERS.len() as u32
}
unsafe extern "C" fn param_info(
    _: *const clap_plugin,
    index: u32,
    info: *mut clap_param_info,
) -> bool {
    let Some(p) = PARAMETERS.get(index as usize) else {
        return false;
    };
    if info.is_null() {
        return false;
    }
    let mut name = [0; clap_sys::string_sizes::CLAP_NAME_SIZE];
    let mut module = [0; clap_sys::string_sizes::CLAP_PATH_SIZE];
    copy_text(&mut name, p.name.as_bytes());
    copy_text(&mut module, p.module.as_bytes());
    unsafe {
        info.write(clap_param_info {
            id: p.id,
            flags: (if p.automatable {
                CLAP_PARAM_IS_AUTOMATABLE
            } else {
                0
            }) | (if p.requires_process {
                CLAP_PARAM_REQUIRES_PROCESS
            } else {
                0
            }),
            cookie: null_mut(),
            name,
            module,
            min_value: p.min,
            max_value: p.max,
            default_value: p.default,
        });
    }
    true
}
unsafe extern "C" fn get_value(p: *const clap_plugin, id: u32, out: *mut f64) -> bool {
    let Some(i) = (unsafe { instance(p) }) else {
        return false;
    };
    if id != GAIN_ID || out.is_null() {
        return false;
    }
    unsafe {
        out.write(current(i));
    }
    true
}
unsafe extern "C" fn value_text(
    _: *const clap_plugin,
    id: u32,
    gain: f64,
    out: *mut c_char,
    capacity: u32,
) -> bool {
    if out.is_null() {
        return false;
    }
    let Some(text) = parameter::descriptor(id).and_then(|p| p.format(gain)) else {
        return false;
    };
    if text.len() >= capacity as usize {
        return false;
    }
    unsafe {
        ptr::copy_nonoverlapping(text.as_ptr().cast(), out, text.len());
        *out.add(text.len()) = 0;
    }
    true
}
unsafe extern "C" fn text_value(
    _: *const clap_plugin,
    id: u32,
    text: *const c_char,
    out: *mut f64,
) -> bool {
    if text.is_null() || out.is_null() {
        return false;
    }
    let Some(gain) = (unsafe { CStr::from_ptr(text) })
        .to_str()
        .ok()
        .and_then(|s| parameter::descriptor(id).and_then(|p| p.parse(s)))
    else {
        return false;
    };
    unsafe {
        out.write(gain);
    }
    true
}
unsafe extern "C" fn flush(
    p: *const clap_plugin,
    list: *const clap_input_events,
    _: *const clap_output_events,
) {
    let Some(i) = (unsafe { instance(p) }) else {
        return;
    };
    let core = unsafe { &mut *i.core.get() };
    let scratch = unsafe { &mut *i.events.get() };
    if let Some(count) = unsafe { read_events(list, 1, scratch) } {
        apply_pending(i, core);
        for event in &scratch[..count] {
            if matches!(event.control, Control::Gain(_)) {
                apply(i, core, *event);
            }
        }
    }
}
static PARAMS: clap_plugin_params = clap_plugin_params {
    count: Some(param_count),
    get_info: Some(param_info),
    get_value: Some(get_value),
    value_to_text: Some(value_text),
    text_to_value: Some(text_value),
    flush: Some(flush),
};
unsafe extern "C" fn save_state(p: *const clap_plugin, stream: *const clap_ostream) -> bool {
    let (Some(i), Some(s)) = (unsafe { instance(p) }, unsafe { stream.as_ref() }) else {
        return false;
    };
    let (Some(bytes), Some(write)) = (state::encode(current(i)), s.write) else {
        return false;
    };
    let mut offset = 0;
    while offset < bytes.len() {
        let n = unsafe {
            write(
                stream,
                bytes[offset..].as_ptr().cast(),
                (bytes.len() - offset) as u64,
            )
        };
        if n <= 0 || n as u64 > (bytes.len() - offset) as u64 {
            return false;
        }
        offset += n as usize;
    }
    true
}
unsafe extern "C" fn load_state(p: *const clap_plugin, stream: *const clap_istream) -> bool {
    let (Some(i), Some(s)) = (unsafe { instance(p) }, unsafe { stream.as_ref() }) else {
        return false;
    };
    let Some(read) = s.read else {
        return false;
    };
    let mut bytes = [0u8; state::STATE_BYTES];
    let mut offset = 0;
    while offset < bytes.len() {
        let n = unsafe {
            read(
                stream,
                bytes[offset..].as_mut_ptr().cast(),
                (bytes.len() - offset) as u64,
            )
        };
        if n <= 0 || n as u64 > (bytes.len() - offset) as u64 {
            return false;
        }
        offset += n as usize;
    }
    let mut trailing = 0u8;
    if unsafe { read(stream, ptr::from_mut(&mut trailing).cast(), 1) } != 0 {
        return false;
    }
    let Some(gain) = state::decode(&bytes) else {
        return false;
    };
    i.gain.store(bits(gain) | PENDING, Ordering::Release);
    // State callbacks are main-thread. The host owns this pointer until destroy.
    if let Some(host) = unsafe { i.host.as_ref() }
        && let Some(ext) = host.get_extension
    {
        let params = unsafe {
            ext(i.host, CLAP_EXT_PARAMS.as_ptr())
                .cast::<clap_host_params>()
                .as_ref()
        };
        if let Some(rescan) = params.and_then(|p| p.rescan) {
            unsafe { rescan(i.host, CLAP_PARAM_RESCAN_VALUES) };
        }
    }
    true
}
static STATE: clap_plugin_state = clap_plugin_state {
    save: Some(save_state),
    load: Some(load_state),
};
// The current fixed input/output route introduces no sample delay. It never
// changes while activated, and the main-thread query does not borrow the core.
unsafe extern "C" fn latency(_: *const clap_plugin) -> u32 {
    crate::latency::OWNED_LATENCY_FRAMES
}
static LATENCY: clap_plugin_latency = clap_plugin_latency { get: Some(latency) };
unsafe extern "C" fn extension(_: *const clap_plugin, id: *const c_char) -> *const c_void {
    if id.is_null() {
        return null();
    }
    match unsafe { CStr::from_ptr(id) } {
        v if v == CLAP_EXT_AUDIO_PORTS => ptr::from_ref(&PORTS).cast(),
        v if v == CLAP_EXT_PARAMS => ptr::from_ref(&PARAMS).cast(),
        v if v == CLAP_EXT_STATE => ptr::from_ref(&STATE).cast(),
        v if v == CLAP_EXT_LATENCY => ptr::from_ref(&LATENCY).cast(),
        _ => null(),
    }
}
