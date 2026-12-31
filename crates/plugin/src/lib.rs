//! Host-independent stereo effect contract. The host owns all audio I/O.
use signalweft_dsp::{plan::RenderPlan, transport::TransportPosition};

pub mod discovery;
pub mod host_route;
pub mod latency;
pub mod parameter;
pub mod state;
pub mod timeline;
use timeline::{HostSnapshot, HostTimeline};

pub const MAX_FRAMES: u32 = 16384;
pub const GAIN_ID: u32 = 1;
pub const MAX_GAIN: f64 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Created,
    Initialized,
    Active,
    Processing,
}

/// Host beat positions use signed Q31, as in the CLAP transport contract.
#[derive(Debug, Clone, Copy)]
pub struct HostTransport {
    pub tempo: Option<f64>,
    pub increment: f64,
    pub beat_q31: Option<i64>,
    pub playing: bool,
}
impl HostTransport {
    pub fn valid(self) -> bool {
        self.tempo
            .is_none_or(|v| v.is_finite() && (20.0..=300.0).contains(&v))
            && self.increment.is_finite()
            && self.increment.abs() <= 280.0
            && (self.tempo.is_some() || self.increment == 0.0)
    }
}

pub struct PluginCore {
    phase: Phase,
    plan: Option<RenderPlan>,
    min: u32,
    max: u32,
    gain: f64,
    tempo: f64,
    increment: f64,
    timeline: Option<HostTimeline>,
}

impl Default for PluginCore {
    fn default() -> Self {
        Self {
            phase: Phase::Created,
            plan: None,
            min: 0,
            max: 0,
            gain: 0.0,
            tempo: 120.0,
            increment: 0.0,
            timeline: None,
        }
    }
}

impl PluginCore {
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn gain(&self) -> f64 {
        self.gain
    }
    pub fn init(&mut self) -> bool {
        if self.phase != Phase::Created {
            return false;
        }
        self.phase = Phase::Initialized;
        true
    }
    pub fn activate(&mut self, rate: f64, min: u32, max: u32) -> bool {
        if self.phase != Phase::Initialized || min == 0 || min > max || max > MAX_FRAMES {
            return false;
        }
        let Ok(mut plan) = RenderPlan::compile_host_stereo(rate) else {
            return false;
        };
        if !plan.set_monitor(self.gain) {
            return false;
        }
        self.plan = Some(plan);
        self.tempo = 120.0;
        self.increment = 0.0;
        self.timeline = None;
        self.min = min;
        self.max = max;
        self.phase = Phase::Active;
        true
    }
    pub fn deactivate(&mut self) -> bool {
        if !matches!(self.phase, Phase::Active | Phase::Processing) {
            return false;
        }
        // Main-thread operation: the host must have quiesced its audio thread.
        self.plan = None;
        self.timeline = None;
        self.phase = Phase::Initialized;
        true
    }
    pub fn start(&mut self) -> bool {
        if self.phase != Phase::Active {
            return false;
        }
        self.phase = Phase::Processing;
        true
    }
    pub fn stop(&mut self) -> bool {
        if self.phase != Phase::Processing {
            return false;
        }
        self.phase = Phase::Active;
        true
    }
    pub fn reset(&mut self) -> bool {
        if self.plan.as_mut().is_some_and(RenderPlan::reset_io_state) {
            self.tempo = 120.0;
            self.increment = 0.0;
            self.timeline = None;
            true
        } else {
            false
        }
    }
    pub fn set_gain(&mut self, value: f64) -> bool {
        if self.phase == Phase::Created
            || !parameter::descriptor(GAIN_ID).is_some_and(|p| p.accepts(value))
        {
            return false;
        }
        if let Some(plan) = self.plan.as_mut()
            && !plan.set_monitor(value)
        {
            return false;
        }
        self.gain = value;
        true
    }
    pub fn save_state(&self) -> Option<[u8; state::STATE_BYTES]> {
        state::encode(self.gain)
    }
    pub fn load_state(&mut self, bytes: &[u8]) -> bool {
        state::decode(bytes).is_some_and(|gain| self.set_gain(gain))
    }
    pub fn accepts_frames(&self, frames: u32) -> bool {
        self.phase == Phase::Processing && (self.min..=self.max).contains(&frames)
    }
    pub fn sample(&mut self, frame: [f32; 2]) -> [f32; 2] {
        if self.phase != Phase::Processing {
            return [0.0; 2];
        }
        let Some(plan) = &mut self.plan else {
            return [0.0; 2];
        };
        let result = plan.sample_stereo_input(frame);
        if self.increment != 0.0 {
            let next = (self.tempo + self.increment).clamp(20.0, 300.0);
            self.tempo = next;
            plan.set_tempo(next);
            if next == 20.0 || next == 300.0 {
                self.increment = 0.0;
            }
        }
        result
    }
    pub fn process(&mut self, input: &[[f32; 2]], output: &mut [[f32; 2]]) -> bool {
        if input.len() != output.len()
            || u32::try_from(input.len())
                .ok()
                .is_none_or(|n| !self.accepts_frames(n))
        {
            output.fill([0.0; 2]);
            return false;
        }
        for (source, destination) in input.iter().zip(output) {
            *destination = self.sample(*source);
        }
        true
    }
    pub fn transport_position(&self) -> Option<TransportPosition> {
        self.plan.as_ref().map(RenderPlan::transport_position)
    }
    pub fn set_transport(&mut self, tempo: f64, playing: bool) -> bool {
        self.host_transport(HostTransport {
            tempo: Some(tempo),
            increment: 0.0,
            beat_q31: None,
            playing,
        })
    }
    pub fn host_timeline(&self) -> Option<HostTimeline> {
        self.timeline
    }
    pub fn host_transport(&mut self, host: HostTransport) -> bool {
        self.host_snapshot(HostSnapshot {
            transport: host,
            timeline: HostTimeline::default(),
        })
    }
    pub fn host_snapshot(&mut self, snapshot: HostSnapshot) -> bool {
        if !snapshot.valid() {
            return false;
        }
        let Some(plan) = &mut self.plan else {
            return false;
        };
        let host = snapshot.transport;
        self.timeline = Some(snapshot.timeline);
        if let Some(tempo) = host.tempo {
            plan.set_tempo(tempo);
            self.tempo = tempo;
        }
        self.increment = host.increment;
        let nonnegative = host
            .beat_q31
            .is_none_or(|beat| plan.sync_host_beat_q31(beat));
        plan.play_transport(host.playing && nonnegative);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn running() -> PluginCore {
        let mut core = PluginCore::default();
        assert!(core.init() && core.activate(48000.0, 1, 16384) && core.start());
        core
    }
    #[test]
    fn checked_lifecycle_and_block_limits() {
        let mut core = PluginCore::default();
        assert!(!core.start() && !core.activate(48000.0, 1, 64) && !core.set_gain(0.1));
        assert!(core.init() && !core.init());
        for rate in [f64::NAN, f64::INFINITY, 0.0, 999.9, 768001.0] {
            assert!(!core.activate(rate, 1, 64));
        }
        assert!(!core.activate(48000.0, 0, 1));
        assert!(!core.activate(48000.0, 65, 64));
        assert!(!core.activate(48000.0, 1, MAX_FRAMES + 1));
        assert!(core.activate(48000.0, 16, 64));
        assert!(!core.activate(48000.0, 16, 64));
        assert!(!core.stop() && core.start() && !core.start());
        let mut invalid = [[1.0; 2]; 15];
        assert!(!core.process(&[[0.3; 2]; 15], &mut invalid));
        assert_eq!(invalid, [[0.0; 2]; 15]);
        assert!(core.stop() && !core.stop() && core.start());
        assert!(core.deactivate() && !core.deactivate() && !core.reset());
        assert_eq!(core.phase(), Phase::Initialized);
    }
    #[test]
    fn fixed_route_uses_exact_fractional_rate_for_gain_and_clock() {
        for rate in [1234.5678, 44_100.0, 48_000.5, 768_000.0] {
            let mut core = PluginCore::default();
            assert!(core.init() && core.activate(rate, 1, 128) && core.start());
            assert!(core.set_gain(0.2));
            assert!(core.set_transport(120.0, true));
            let expected = (0.2 / (rate * 0.005)) as f32;
            assert_eq!(core.sample([1.0, -1.0]), [expected, -expected]);
            let position = core.transport_position().unwrap();
            assert_eq!(
                position.phase_denominator,
                (rate * 60_000_000.0).round() as u64
            );
            assert_eq!(position.phase_numerator, 120_000_000);
            assert!(core.reset());
            assert_eq!(
                core.transport_position().unwrap().phase_denominator,
                position.phase_denominator
            );
            assert_eq!(core.sample([1.0, -1.0]), [expected, -expected]);
            assert!(core.stop() && core.deactivate());
        }
    }

    #[test]
    fn silent_default_stereo_and_reset_preserve_gain() {
        let mut core = running();
        let input = [[0.8, -0.3]; 2048];
        let mut output = [[1.0, 1.0]; 2048];
        assert!(core.process(&input, &mut output));
        assert!(output.iter().all(|f| *f == [0.0; 2]));
        assert!(core.set_gain(0.2) && !core.set_gain(0.201) && !core.set_gain(f64::NAN));
        assert!(core.reset());
        assert!(core.process(&input, &mut output));
        let first = output;
        assert!(first[2047][0] > 0.15 && first[2047][1] < -0.05);
        assert!(first.iter().flatten().all(|v| v.abs() <= 0.2));
        assert!(core.reset() && core.process(&input, &mut output));
        assert_eq!(first, output);
        assert_eq!(core.gain(), 0.2);
        assert!(core.deactivate() && core.activate(44100.0, 1, 4096) && core.start());
        assert_eq!(core.gain(), 0.2);
    }
    #[test]
    fn partition_independent_and_host_data_sanitized() {
        let mut a = running();
        let mut b = running();
        assert!(a.set_gain(0.1) && b.set_gain(0.1));
        let input = [[0.7, -0.2]; 1024];
        let mut x = [[0.0; 2]; 1024];
        let mut y = x;
        assert!(a.process(&input, &mut x));
        for (src, dst) in input.chunks(113).zip(y.chunks_mut(113)) {
            assert!(b.process(src, dst));
        }
        assert_eq!(x, y);
        assert_eq!(a.sample([f32::NAN, f32::INFINITY]), [0.0; 2]);
        assert!(
            b.sample([1e9, -1e9])
                .iter()
                .all(|v| v.is_finite() && v.abs() <= 0.2)
        );
    }
    #[test]
    fn host_transport_runs_only_with_play_flag() {
        let mut core = running();
        assert!(!core.set_transport(400.0, true));
        assert!(core.set_transport(120.0, true));
        for _ in 0..24000 {
            core.sample([0.0; 2]);
        }
        assert_eq!(core.transport_position().unwrap().beat, 1);
        assert!(core.set_transport(120.0, false));
        let previous = core.transport_position().unwrap();
        core.sample([0.0; 2]);
        assert_eq!(
            core.transport_position().unwrap().phase_numerator,
            previous.phase_numerator
        );
        assert!(core.reset());
        assert_eq!(core.transport_position().unwrap().rendered_frames, 0);
    }
}

#[cfg(feature = "clap")]
mod clap;

#[cfg(test)]
mod host_clock_tests {
    use super::*;
    fn active() -> PluginCore {
        let mut core = PluginCore::default();
        assert!(core.init() && core.activate(48000.0, 1, 16384) && core.start());
        core
    }
    #[test]
    fn host_seek_ramp_and_preroll() {
        let mut core = active();
        let initial = HostTransport {
            tempo: Some(120.0),
            increment: 0.25,
            beat_q31: Some(3 * (1 << 31) + (1 << 30)),
            playing: true,
        };
        assert!(core.host_transport(initial));
        let start = core.transport_position().unwrap();
        assert_eq!(start.beat, 3);
        assert_eq!(start.phase_numerator, start.phase_denominator / 2);
        for _ in 0..100 {
            core.sample([0.0; 2]);
        }
        let pos = core.transport_position().unwrap();
        assert_eq!(pos.phase_numerator - start.phase_numerator, 13_237_500_000);
        assert!(!core.host_transport(HostTransport {
            tempo: Some(f64::NAN),
            ..initial
        }));
        assert_eq!(core.transport_position().unwrap(), pos);
        assert!(core.host_transport(HostTransport {
            beat_q31: Some(-1),
            ..initial
        }));
        assert!(!core.transport_position().unwrap().playing);
        assert_eq!(core.transport_position().unwrap().beat, 0);
        assert!(core.host_transport(HostTransport {
            beat_q31: Some(12 * (1 << 31)),
            increment: 0.0,
            ..initial
        }));
        assert_eq!(core.transport_position().unwrap().beat, 12);
    }
}
