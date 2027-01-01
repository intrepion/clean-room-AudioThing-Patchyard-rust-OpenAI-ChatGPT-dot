//! Sample-clock control generators and processors.

/// A configurable normalized Schmitt threshold. The lower threshold never
/// reaches zero, so a released zero-valued gate always releases the envelope.
#[derive(Debug, Clone)]
pub(crate) struct GateThreshold {
    rising: f64,
    hysteresis: f64,
}
impl Default for GateThreshold {
    fn default() -> Self {
        Self {
            rising: 0.5,
            hysteresis: 0.0,
        }
    }
}
impl GateThreshold {
    pub(crate) fn control(&mut self, parameter: u32, value: f64) -> bool {
        match parameter {
            55 if (0.01..=1.0).contains(&value) => {
                self.rising = value;
                true
            }
            56 if (0.0..=1.0).contains(&value) => {
                self.hysteresis = value;
                true
            }
            _ => false,
        }
    }
    pub(crate) fn high(&self, input: f64, was_high: bool) -> bool {
        let threshold = if was_high {
            (self.rising - self.hysteresis).max(0.01)
        } else {
            self.rising
        };
        input.is_finite() && input >= threshold
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdsrSettings {
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
}
impl Default for AdsrSettings {
    fn default() -> Self {
        Self {
            attack: 0.01,
            decay: 0.2,
            sustain: 0.65,
            release: 0.3,
        }
    }
}
impl AdsrSettings {
    fn valid(self) -> bool {
        [self.attack, self.decay, self.release]
            .into_iter()
            .all(|v| v.is_finite() && (0.0..=30.0).contains(&v))
            && self.sustain.is_finite()
            && (0.0..=1.0).contains(&self.sustain)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Debug, Clone)]
pub(crate) struct Adsr {
    settings: AdsrSettings,
    stage: Stage,
    value: f64,
    start: f64,
    goal: f64,
    length: u32,
    elapsed: u32,
    held: bool,
    attack_curve: f64,
    release_curve: f64,
    gate_threshold: GateThreshold,
}
impl Default for Adsr {
    fn default() -> Self {
        Self {
            settings: AdsrSettings::default(),
            stage: Stage::Idle,
            value: 0.0,
            start: 0.0,
            goal: 0.0,
            length: 0,
            elapsed: 0,
            held: false,
            attack_curve: 0.0,
            release_curve: 0.0,
            gate_threshold: GateThreshold::default(),
        }
    }
}
impl Adsr {
    pub(crate) fn configure(&mut self, settings: AdsrSettings) -> bool {
        if !settings.valid() {
            return false;
        }
        self.settings = settings;
        true
    }

    /// Restart-only authored controls. Existing linear settings/defaults remain
    /// unchanged; curve settings blend toward a normalized exponential.
    pub(crate) fn control(&mut self, parameter: u32, value: f64) -> bool {
        match parameter {
            55..=56 => self.gate_threshold.control(parameter, value),
            43 if (0.0..=1.0).contains(&value) => {
                self.attack_curve = value;
                true
            }
            44 if (0.0..=1.0).contains(&value) => {
                self.release_curve = value;
                true
            }
            45..=48 => {
                let mut settings = self.settings;
                match parameter {
                    45 => settings.attack = value,
                    46 => settings.decay = value,
                    47 => settings.sustain = value,
                    48 => settings.release = value,
                    _ => unreachable!(),
                }
                self.configure(settings)
            }
            _ => false,
        }
    }

    fn begin(&mut self, stage: Stage, rate: f64) {
        self.stage = stage;
        let (goal, seconds) = match stage {
            Stage::Attack => (1.0, self.settings.attack),
            Stage::Decay | Stage::Sustain => (self.settings.sustain, self.settings.decay),
            Stage::Release => (0.0, self.settings.release),
            Stage::Idle => (0.0, 0.0),
        };
        self.start = self.value;
        self.goal = goal;
        self.length = (seconds * rate).round() as u32;
        self.elapsed = 0;
    }

    pub(crate) fn sample(&mut self, gate: f64, rate: f64) -> f64 {
        let high = self.gate_threshold.high(gate, self.held);
        if high && !self.held {
            self.begin(Stage::Attack, rate);
        }
        if !high && self.held {
            self.begin(Stage::Release, rate);
        }
        self.held = high;
        // Skip instantaneous stages without consuming a sample; at most three transitions.
        loop {
            match self.stage {
                Stage::Idle => {
                    self.value = 0.0;
                    return self.value;
                }
                Stage::Sustain => {
                    self.value = self.settings.sustain;
                    return self.value;
                }
                _ => {}
            }
            if self.length == 0 {
                self.value = self.goal;
            } else {
                self.elapsed += 1;
                let curve = match self.stage {
                    Stage::Attack => self.attack_curve,
                    Stage::Release => self.release_curve,
                    _ => 0.0,
                };
                self.value = if curve == 0.0 {
                    self.start
                        + (self.goal - self.start) * f64::from(self.elapsed)
                            / f64::from(self.length)
                } else {
                    let t = f64::from(self.elapsed) / f64::from(self.length);
                    let shaped = (-5.0 * t).exp_m1() / (-5.0_f64).exp_m1();
                    self.start + (self.goal - self.start) * (t + curve * (shaped - t))
                };
                if self.elapsed < self.length {
                    return self.value;
                }
                self.value = self.goal;
            }
            let instantaneous = self.length == 0;
            self.begin(
                match self.stage {
                    Stage::Attack => Stage::Decay,
                    Stage::Decay => Stage::Sustain,
                    _ => Stage::Idle,
                },
                rate,
            );
            if !instantaneous {
                return self.value;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exponential_attack_and_release_have_exact_endpoints_and_retrigger_from_current() {
        for rate in [8000.0, 48000.0, 384000.0] {
            let mut e = Adsr::default();
            for (id, v) in [
                (43, 1.0),
                (44, 1.0),
                (45, 0.001),
                (46, 0.0),
                (47, 1.0),
                (48, 0.002),
            ] {
                assert!(e.control(id, v));
            }
            let n = (rate * 0.001) as u32;
            let m = (rate * 0.002) as u32;
            let progress = |t: f64| (1.0 - (-5.0 * t).exp()) / (1.0 - (-5.0_f64).exp());
            for i in 1..=n {
                assert!(
                    (e.sample(1.0, rate) - progress(f64::from(i) / f64::from(n))).abs() < 1e-12
                );
            }
            assert_eq!(e.sample(1.0, rate), 1.0);
            for i in 1..=m {
                assert!(
                    (e.sample(0.0, rate) - (1.0 - progress(f64::from(i) / f64::from(m)))).abs()
                        < 1e-12
                );
            }
            assert_eq!(e.sample(0.0, rate), 0.0);
            let current = e.sample(1.0, rate);
            let released = e.sample(0.0, rate);
            assert!((released - current * (1.0 - progress(1.0 / f64::from(m)))).abs() < 1e-12);
            let retrigger = e.sample(1.0, rate);
            assert!(
                (retrigger - (released + (1.0 - released) * progress(1.0 / f64::from(n)))).abs()
                    < 1e-12
            );
        }
        let mut e = Adsr::default();
        for (id, v) in [
            (43, -0.1),
            (44, 1.1),
            (45, 31.0),
            (46, f64::NAN),
            (47, 2.0),
            (48, -1.0),
            (49, 0.0),
        ] {
            assert!(!e.control(id, v));
        }
    }

    #[test]
    fn envelope_gate_hysteresis_rejects_chatter_and_releases_at_zero() {
        let mut e = Adsr::default();
        for (id, v) in [
            (45, 0.0),
            (46, 0.0),
            (47, 1.0),
            (48, 0.0),
            (55, 0.7),
            (56, 0.2),
        ] {
            assert!(e.control(id, v));
        }
        for (voltage, expected) in [
            (0.69, 0.0),
            (0.70, 1.0),
            (0.55, 1.0),
            (0.69, 1.0),
            (0.49, 0.0),
            (0.69, 0.0),
            (0.70, 1.0),
            (f64::NAN, 0.0),
        ] {
            assert_eq!(e.sample(voltage, 48000.0), expected);
        }
        assert!(e.control(56, 1.0));
        assert_eq!(e.sample(1.0, 48000.0), 1.0);
        assert_eq!(e.sample(0.01, 48000.0), 1.0);
        assert_eq!(e.sample(0.0, 48000.0), 0.0);
        for (id, v) in [(55, 0.0), (55, 1.1), (56, -0.1), (56, f64::NAN)] {
            assert!(!e.control(id, v));
        }
    }

    #[test]
    fn adsr_exact_sample_counts_and_release_from_current_level() {
        let mut e = Adsr::default();
        assert!(e.configure(AdsrSettings {
            attack: 0.0005,
            decay: 0.0005,
            sustain: 0.5,
            release: 0.0005
        }));
        assert_eq!(e.sample(0.0, 8000.0), 0.0);
        for expected in [0.25, 0.5, 0.75, 1.0, 0.875, 0.75, 0.625, 0.5, 0.5] {
            assert_eq!(e.sample(1.0, 8000.0), expected);
        }
        for expected in [0.375, 0.25, 0.125, 0.0, 0.0] {
            assert_eq!(e.sample(0.0, 8000.0), expected);
        }
        assert_eq!(e.sample(1.0, 8000.0), 0.25);
        assert_eq!(e.sample(0.0, 8000.0), 0.1875);
        assert_eq!(e.sample(1.0, 8000.0), 0.390625);
    }
    #[test]
    fn zero_segments_and_bad_settings_are_safe() {
        let mut e = Adsr::default();
        assert!(e.configure(AdsrSettings {
            attack: 0.0,
            decay: 0.0,
            sustain: 0.8,
            release: 0.0
        }));
        assert!(!e.configure(AdsrSettings {
            attack: f64::NAN,
            ..AdsrSettings::default()
        }));
        assert!(!e.configure(AdsrSettings {
            sustain: 1.1,
            ..AdsrSettings::default()
        }));
        assert_eq!(e.sample(1.0, 48000.0), 0.8);
        assert_eq!(e.sample(0.0, 48000.0), 0.0);
    }
}

/// Hysteretic threshold shared by switches and edge-triggered utilities.
#[derive(Debug, Clone, Default)]
pub(crate) struct Edge {
    high: bool,
}
impl Edge {
    pub(crate) fn update(&mut self, input: f64) -> bool {
        let was = self.high;
        self.high = if was { input > 0.4 } else { input >= 0.6 };
        self.high && !was
    }
    pub(crate) fn high(&self) -> bool {
        self.high
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Trigger {
    edge: Edge,
    seconds: f64,
    remaining: u32,
}
impl Default for Trigger {
    fn default() -> Self {
        Self {
            edge: Edge::default(),
            seconds: 0.001,
            remaining: 0,
        }
    }
}
impl Trigger {
    pub(crate) fn set_duration(&mut self, seconds: f64) -> bool {
        if !seconds.is_finite() || !(0.00001..=1.0).contains(&seconds) {
            return false;
        }
        self.seconds = seconds;
        true
    }
    pub(crate) fn sample(&mut self, input: f64, rate: f64) -> f64 {
        if self.edge.update(input) {
            self.remaining = (self.seconds * rate).round().max(1.0) as u32;
        }
        if self.remaining == 0 {
            0.0
        } else {
            self.remaining -= 1;
            1.0
        }
    }
}

#[cfg(test)]
mod edge_tests {
    use super::*;
    #[test]
    fn gate_hysteresis_has_no_middle_band_chatter() {
        let mut gate = Edge::default();
        for (input, rising, high) in [
            (0.5, false, false),
            (0.6, true, true),
            (0.5, false, true),
            (0.41, false, true),
            (0.4, false, false),
            (0.5, false, false),
            (0.7, true, true),
        ] {
            assert_eq!(gate.update(input), rising);
            assert_eq!(gate.high(), high);
        }
    }
    #[test]
    fn trigger_is_fixed_length_and_rearms_only_after_fall() {
        let mut t = Trigger::default();
        assert!(t.set_duration(0.0005));
        assert!(!t.set_duration(f64::NAN));
        for expected in [1.0, 1.0, 1.0, 1.0, 0.0, 0.0] {
            assert_eq!(t.sample(1.0, 8000.0), expected)
        }
        assert_eq!(t.sample(0.0, 8000.0), 0.0);
        assert_eq!(t.sample(1.0, 8000.0), 1.0);
        assert_eq!(t.sample(0.0, 8000.0), 1.0);
        assert_eq!(t.sample(1.0, 8000.0), 1.0);
        for expected in [1.0, 1.0, 1.0, 0.0] {
            assert_eq!(t.sample(1.0, 8000.0), expected)
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Follower {
    attack: f64,
    release: f64,
    value: f64,
}
impl Follower {
    pub(crate) fn new(rate: f64) -> Self {
        let mut state = Self {
            attack: 1.0,
            release: 1.0,
            value: 0.0,
        };
        state.configure(0.01, 0.1, rate);
        state
    }
    pub(crate) fn configure(&mut self, attack: f64, release: f64, rate: f64) -> bool {
        if ![attack, release]
            .into_iter()
            .all(|v| v.is_finite() && (0.0..=10.0).contains(&v))
        {
            return false;
        }
        fn alpha(seconds: f64, rate: f64) -> f64 {
            if seconds == 0.0 {
                1.0
            } else {
                -(-1.0 / (seconds * rate)).exp_m1()
            }
        }
        self.attack = alpha(attack, rate);
        self.release = alpha(release, rate);
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let target = input.abs().min(1.0);
        let alpha = if target > self.value {
            self.attack
        } else {
            self.release
        };
        self.value += (target - self.value) * alpha;
        self.value
    }
}

#[cfg(test)]
mod follower_tests {
    use super::*;
    #[test]
    fn follows_rectified_steps_with_separate_time_constants() {
        let mut f = Follower::new(8000.0);
        assert!(f.configure(0.01, 0.02, 8000.0));
        assert!(!f.configure(0.01, f64::INFINITY, 8000.0));
        for _ in 0..80 {
            f.sample(-1.0);
        }
        assert!((f.value - (1.0 - (-1.0_f64).exp())).abs() < 1e-12);
        let peak = f.value;
        for _ in 0..160 {
            f.sample(0.0);
        }
        assert!((f.value - peak * (-1.0_f64).exp()).abs() < 1e-12);
        assert!(f.configure(0.0, 0.0, 8000.0));
        assert_eq!(f.sample(-9.0), 1.0);
        assert_eq!(f.sample(0.0), 0.0);
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SampleHold {
    edge: Edge,
    held: f64,
}
impl SampleHold {
    pub(crate) fn sample(&mut self, value: f64, trigger: f64) -> f64 {
        if self.edge.update(trigger) {
            self.held = value.clamp(-16.0, 16.0);
        }
        self.held
    }
}
#[cfg(test)]
mod hold_tests {
    use super::*;
    #[test]
    fn sample_hold_updates_only_on_rising_edge() {
        let mut h = SampleHold::default();
        for (v, t, expected) in [
            (4.0, 0.0, 0.0),
            (0.5, 1.0, 0.5),
            (3.0, 1.0, 0.5),
            (2.0, 0.5, 0.5),
            (6.0, 0.0, 0.5),
            (-20.0, 0.6, -16.0),
        ] {
            assert_eq!(h.sample(v, t), expected);
        }
    }
}

/// Asymmetric linear slew rates in signal units per second.
#[derive(Debug, Clone)]
pub(crate) struct Slew {
    rise: f64,
    fall: f64,
    value: f64,
}
impl Default for Slew {
    fn default() -> Self {
        Self {
            rise: 10.0,
            fall: 10.0,
            value: 0.0,
        }
    }
}
impl Slew {
    pub(crate) fn configure(&mut self, rise: f64, fall: f64) -> bool {
        if ![rise, fall]
            .into_iter()
            .all(|v| v.is_finite() && (0.001..=384000.0).contains(&v))
        {
            return false;
        }
        self.rise = rise;
        self.fall = fall;
        true
    }
    pub(crate) fn sample(&mut self, input: f64, rate: f64) -> f64 {
        self.value +=
            (input.clamp(-16.0, 16.0) - self.value).clamp(-self.fall / rate, self.rise / rate);
        self.value
    }
}
#[cfg(test)]
mod slew_tests {
    use super::*;
    #[test]
    fn asymmetric_ramps_stop_at_target_without_overshoot() {
        let mut s = Slew::default();
        assert!(s.configure(4000.0, 2000.0));
        assert!(!s.configure(0.0, 2000.0));
        assert!(!s.configure(4000.0, f64::NAN));
        for e in [0.5, 1.0, 1.1, 1.1] {
            assert!((s.sample(1.1, 8000.0) - e).abs() < 1e-12);
        }
        for e in [0.85, 0.6, 0.35, 0.1, 0.0, 0.0] {
            assert!((s.sample(0.0, 8000.0) - e).abs() < 1e-12);
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Affine {
    scale: f64,
    offset: f64,
}
impl Default for Affine {
    fn default() -> Self {
        Self {
            scale: 1.0,
            offset: 0.0,
        }
    }
}
impl Affine {
    pub(crate) fn configure(&mut self, scale: f64, offset: f64) -> bool {
        if !scale.is_finite()
            || !(-2.0..=2.0).contains(&scale)
            || !offset.is_finite()
            || !(-10.0..=10.0).contains(&offset)
        {
            return false;
        }
        self.scale = scale;
        self.offset = offset;
        true
    }
    pub(crate) fn sample(&self, input: f64) -> f64 {
        (input * self.scale + self.offset).clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod affine_tests {
    use super::*;
    #[test]
    fn invert_offset_and_bound() {
        let mut a = Affine::default();
        assert_eq!(a.sample(-0.5), -0.5);
        assert!(a.configure(-2.0, 0.5));
        assert!(!a.configure(2.1, 0.5));
        assert!(!a.configure(-2.0, f64::NAN));
        assert_eq!(a.sample(0.5), -0.5);
        assert_eq!(a.sample(100.0), -16.0);
        assert!(a.configure(0.0, -1.0));
        assert_eq!(a.sample(8.0), -1.0);
    }
}

/// Equal divisions of an octave; pitch voltages are octave units.
#[derive(Debug, Clone)]
pub(crate) struct Quantizer {
    divisions: u8,
    root: f64,
}
impl Default for Quantizer {
    fn default() -> Self {
        Self {
            divisions: 12,
            root: 0.0,
        }
    }
}
impl Quantizer {
    pub(crate) fn configure(&mut self, divisions: u8, root: f64) -> bool {
        if !(1..=96).contains(&divisions) || !root.is_finite() || !(-1.0..=1.0).contains(&root) {
            return false;
        }
        self.divisions = divisions;
        self.root = root;
        true
    }
    pub(crate) fn sample(&self, input: f64) -> f64 {
        let divisions = f64::from(self.divisions);
        (((input.clamp(-10.0, 10.0) - self.root) * divisions).round() / divisions + self.root)
            .clamp(-10.0, 10.0)
    }
}
#[cfg(test)]
mod quantizer_tests {
    use super::*;
    #[test]
    fn rounds_octave_divisions_with_root_and_negative_values() {
        let mut q = Quantizer::default();
        assert!((q.sample(0.1) - 1.0 / 12.0).abs() < 1e-12);
        assert!((q.sample(-0.1) + 1.0 / 12.0).abs() < 1e-12);
        assert!(q.configure(4, 0.125));
        assert!(!q.configure(0, 0.125));
        assert!(!q.configure(100, 0.125));
        assert!(!q.configure(4, f64::NAN));
        assert_eq!(q.sample(0.3), 0.375);
        assert_eq!(q.sample(-0.2), -0.125);
        assert_eq!(q.sample(1000.0), 10.0);
    }
}

/// Linear time is seconds per unit; exponential time is a 63.2% time constant.
/// An explicit track input bypasses slew without leaving stale state.
#[derive(Debug, Clone)]
pub(crate) struct AsymmetricSlew {
    rate: f64,
    steps: [f64; 2],
    coefficients: [f64; 2],
    value: f64,
    exponential: bool,
}
impl AsymmetricSlew {
    pub(crate) fn new(rate: u32) -> Self {
        let mut s = Self {
            rate: f64::from(rate),
            steps: [0.; 2],
            coefficients: [0.; 2],
            value: 0.,
            exponential: false,
        };
        s.set_time(0, 0.1);
        s.set_time(1, 0.2);
        s
    }
    fn set_time(&mut self, direction: usize, seconds: f64) {
        let count = seconds * self.rate;
        self.steps[direction] = if count == 0. {
            32.
        } else {
            (1. / count).min(32.)
        };
        self.coefficients[direction] = if count == 0. {
            1.
        } else {
            -(-1. / count).exp_m1()
        };
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            494..=495 if (0. ..=10.).contains(&value) => self.set_time((id - 494) as usize, value),
            496 if !live && (value == 0. || value == 1.) => self.exponential = value == 1.,
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, input: f64, track: f64) -> f64 {
        if !input.is_finite() || !track.is_finite() {
            return self.value;
        }
        let target = input.clamp(-16., 16.);
        let change = target - self.value;
        let direction = usize::from(change < 0.);
        if track >= 0.5 {
            self.value = target;
        } else if self.exponential {
            self.value = if change.abs() < 1e-12 {
                target
            } else {
                self.value + change * self.coefficients[direction]
            };
        } else {
            let step = self.steps[direction];
            self.value = if change.abs() <= step {
                target
            } else {
                self.value + step.copysign(change)
            };
        }
        self.value
    }
}
#[cfg(test)]
mod asymmetric_curve_tests {
    use super::*;
    #[test]
    fn linear_and_exponential_reference_preserve_direction_rate_and_track_state() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut s = AsymmetricSlew::new(rate);
            assert!(s.control(494, 0.1, true));
            assert!(s.control(495, 0.2, true));
            for i in 1..=rate / 20 {
                let y = s.sample(1., 0.);
                assert!((y - f64::from(i) / (0.1 * f64::from(rate))).abs() < 1e-11);
            }
            assert_eq!(s.sample(0.25, 1.), 0.25);
            let expected = 0.25 - 1. / (0.2 * f64::from(rate));
            assert!((s.sample(-1., 0.) - expected).abs() < 1e-12);
            assert!(s.control(496, 1., false));
            assert_eq!(s.sample(0., 1.), 0.);
            for i in 1..=rate / 10 {
                let y = s.sample(1., 0.);
                let want = 1. - (-f64::from(i) / (0.1 * f64::from(rate))).exp();
                assert!((y - want).abs() < 1e-11);
            }
            assert_eq!(s.sample(1., 1.), 1.);
            for i in 1..=rate / 10 {
                let y = s.sample(-1., 0.);
                let want = -1. + 2. * (-f64::from(i) / (0.2 * f64::from(rate))).exp();
                assert!((y - want).abs() < 1e-11);
            }
            assert!(s.control(494, 0., true));
            assert_eq!(s.sample(2., 0.), 2.);
            assert!(s.control(495, 0., true));
            assert_eq!(s.sample(-2., 0.), -2.);
            assert_eq!(s.sample(f64::NAN, 0.), -2.);
            assert_eq!(s.sample(1., f64::NAN), -2.);
            assert!(!s.control(496, 0., true));
            assert!(!s.control(496, 0.5, false));
            assert!(!s.control(494, -1., false));
            assert!(!s.control(495, 11., false));
            assert!(!s.control(999, 0., false));
        }
    }
}

/// Two independent held values with shared or separate Schmitt triggers.
/// Socket order is values A/B then triggers A/B, not an audio stereo pair.
#[derive(Debug, Clone, Default)]
pub(crate) struct DualSampleHold {
    edges: [Edge; 2],
    values: [f64; 2],
    shared: bool,
}
impl DualSampleHold {
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            499 if value == 0. || value == 1. => self.shared = value == 1.,
            500..=501 if (-16. ..=16.).contains(&value) => self.values[(id - 500) as usize] = value,
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, [a, b, ta, tb]: [f64; 4]) -> [f64; 2] {
        let b_trigger = if self.shared { ta } else { tb };
        for (i, (value, trigger)) in [(a, ta), (b, b_trigger)].into_iter().enumerate() {
            if self.edges[i].update(trigger) && value.is_finite() {
                self.values[i] = value.clamp(-16., 16.);
            }
        }
        self.values
    }
}
#[cfg(test)]
mod dual_hold_tests {
    use super::*;
    #[test]
    fn separate_and_shared_sampling_preserve_independence_and_hysteresis() {
        let mut s = DualSampleHold::default();
        assert!(s.control(500, 0.25));
        assert!(s.control(501, -0.25));
        assert_eq!(s.sample([1., -1., 0.5, 0.5]), [0.25, -0.25]);
        assert_eq!(s.sample([1., -1., 0.6, 0.5]), [1., -0.25]);
        assert_eq!(s.sample([2., -2., 0.5, 0.6]), [1., -2.]);
        assert_eq!(s.sample([3., -3., 0.4, 0.4]), [1., -2.]);
        assert_eq!(s.sample([4., -4., 0.6, 0.5]), [4., -2.]);
        let mut shared = DualSampleHold::default();
        assert!(shared.control(499, 1.));
        assert_eq!(shared.sample([1., -1., 0., 1.]), [0., 0.]);
        assert_eq!(shared.sample([2., -2., 0.6, 0.]), [2., -2.]);
        assert_eq!(shared.sample([3., -3., 0.5, 1.]), [2., -2.]);
        assert_eq!(shared.sample([3., -3., 0.4, 1.]), [2., -2.]);
        assert_eq!(shared.sample([f64::NAN, 20., 1., 0.]), [2., 16.]);
        for (id, v) in [(499, 0.5), (500, -16.1), (501, 16.1), (999, 0.)] {
            assert!(!shared.control(id, v));
            assert!(!shared.control(id, f64::NAN));
        }
    }
}

/// Measure the most recent complete input period (up to ten seconds),
/// interpolate integer subdivisions without accumulating fractional drift,
/// and freewheel only until the explicit missing-clock timeout.
#[derive(Debug, Clone)]
pub(crate) struct ClockMultiplier {
    clock: Edge,
    reset: Edge,
    age: u64,
    period: u64,
    previous_subdivision: u64,
    seen: bool,
    factor: u64,
    timeout: u64,
    max_period: u64,
}
impl ClockMultiplier {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            clock: Edge::default(),
            reset: Edge::default(),
            age: 0,
            period: 0,
            previous_subdivision: 0,
            seen: false,
            factor: 2,
            timeout: 2,
            max_period: u64::from(rate) * 10,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        if !(1. ..=8.).contains(&value) || value.fract() != 0. {
            return false;
        }
        match id {
            506 => self.factor = value as u64,
            507 => self.timeout = value as u64,
            _ => return false,
        }
        true
    }
    fn clear(&mut self) {
        self.age = 0;
        self.period = 0;
        self.previous_subdivision = 0;
        self.seen = false;
    }
    pub(crate) fn sample(&mut self, clock: f64, reset: f64) -> [f64; 2] {
        let rise = self.clock.update(clock);
        let restart = self.reset.update(reset);
        self.age = self.age.saturating_add(1);
        if restart {
            self.clear();
            return [0., 0.];
        }
        // Forget a stale measurement before admitting an arriving edge.
        if (self.period > 0
            && (self.age > self.period * self.timeout
                || (self.age == self.period * self.timeout && !rise)))
            || (self.period == 0 && self.age > self.max_period)
        {
            self.clear();
        }
        if rise {
            self.period = if self.seen && (1..=self.max_period).contains(&self.age) {
                self.age
            } else {
                0
            };
            self.age = 0;
            self.previous_subdivision = 0;
            self.seen = true;
            return [1., f64::from(self.period > 0)];
        }
        if self.period == 0 {
            return [0., 0.];
        }
        let subdivision = self.age * self.factor / self.period;
        let pulse = subdivision > self.previous_subdivision;
        self.previous_subdivision = subdivision;
        [f64::from(pulse), 1.]
    }
}
#[cfg(test)]
mod clock_multiplier_tests {
    use super::*;
    #[test]
    fn fractional_subdivisions_realign_and_timeout_on_exact_samples() {
        let mut c = ClockMultiplier::new(8000);
        assert!(c.control(506, 3.));
        assert!(c.control(507, 2.));
        assert_eq!(c.sample(1., 0.), [1., 0.]);
        for _ in 1..11 {
            assert_eq!(c.sample(0., 0.), [0., 0.]);
        }
        assert_eq!(c.sample(1., 0.), [1., 1.]);
        for age in 1..22 {
            let want = [4, 8, 11, 15, 19].contains(&age);
            assert_eq!(c.sample(0., 0.), [f64::from(want), 1.]);
        }
        assert_eq!(c.sample(0., 0.), [0., 0.]);
        assert_eq!(c.sample(1., 0.), [1., 0.]);
        for _ in 1..7 {
            c.sample(0., 0.);
        }
        assert_eq!(c.sample(1., 0.), [1., 1.]);
        assert_eq!(c.sample(0., 0.), [0., 1.]);
        assert_eq!(c.sample(1., 1.), [0., 0.]);
        assert_eq!(c.sample(1., 1.), [0., 0.]);
        assert_eq!(c.sample(0., 0.), [0., 0.]);
        assert_eq!(c.sample(1., 0.), [1., 0.]);
        let mut tight = ClockMultiplier::new(8000);
        assert!(tight.control(507, 1.));
        assert_eq!(tight.sample(1., 0.), [1., 0.]);
        for _ in 1..8 {
            tight.sample(0., 0.);
        }
        assert_eq!(tight.sample(1., 0.), [1., 1.]);
        for _ in 1..8 {
            tight.sample(0., 0.);
        }
        assert_eq!(tight.sample(1., 0.), [1., 1.]);
        for _ in 1..8 {
            tight.sample(0., 0.);
        }
        assert_eq!(tight.sample(0., 0.), [0., 0.]);
        assert!(!c.control(506, 0.));
        assert!(!c.control(507, 8.1));
        assert!(!c.control(506, 1.5));
        assert!(!c.control(999, 1.));
        assert!(!c.control(507, f64::NAN));
    }
}

/// Two independent bipolar Schmitt states. Complement uses signed -1/+1
/// values; the unipolar threshold is configurable for conventional gates.
#[derive(Debug, Clone)]
pub(crate) struct BipolarLogic {
    high: [bool; 2],
    mode: u8,
    threshold: f64,
    margin: f64,
}
impl Default for BipolarLogic {
    fn default() -> Self {
        Self {
            high: [false; 2],
            mode: 0,
            threshold: 0.,
            margin: 0.1,
        }
    }
}
impl BipolarLogic {
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            508 if !live && (0. ..=3.).contains(&value) && value.fract() == 0. => {
                self.mode = value as u8
            }
            509 if (-10. ..=10.).contains(&value) => self.threshold = value,
            510 if (0. ..=2.).contains(&value) => self.margin = value,
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, a: f64, b: f64) -> [f64; 2] {
        for (state, input) in self.high.iter_mut().zip([a, b]) {
            *state = input.is_finite()
                && input
                    >= if *state {
                        self.threshold - self.margin
                    } else {
                        self.threshold + self.margin
                    };
        }
        let [a, b] = self.high;
        let result = match self.mode {
            0 => a && b,
            1 => a || b,
            2 => a ^ b,
            _ => !(a && b),
        };
        let y = if result { 1. } else { -1. };
        [y, -y]
    }
}
#[cfg(test)]
mod bipolar_logic_tests {
    use super::*;
    #[test]
    fn independent_schmitt_memory_and_all_truth_tables() {
        for mode in 0..=3 {
            let mut c = BipolarLogic::default();
            assert!(c.control(508, f64::from(mode), false));
            for a in [false, true] {
                for b in [false, true] {
                    let x = if a { 1. } else { -1. };
                    let y = if b { 1. } else { -1. };
                    let want = match mode {
                        0 => a && b,
                        1 => a || b,
                        2 => a != b,
                        _ => !(a && b),
                    };
                    let v = if want { 1. } else { -1. };
                    assert_eq!(c.sample(x, y), [v, -v]);
                    assert_eq!(c.sample(0., 0.), [v, -v]);
                }
            }
        }
        let mut c = BipolarLogic::default();
        assert!(c.control(508, 2., false));
        assert!(c.control(509, 0.25, true));
        assert!(c.control(510, 0.125, true));
        assert_eq!(c.sample(0.375, 0.25), [1., -1.]);
        assert_eq!(c.sample(0.125, 0.375), [-1., 1.]);
        assert_eq!(c.sample(0.124, 0.25), [1., -1.]);
        assert_eq!(c.sample(f64::NAN, f64::NAN), [-1., 1.]);
        for (id, v) in [(508, 4.), (508, 1.5), (509, 10.1), (510, -0.01), (999, 0.)] {
            assert!(!c.control(id, v, false));
            assert!(!c.control(id, f64::NAN, true));
        }
        assert!(!c.control(508, 0., true));
    }
}

/// Fixed-count one-sample pulses, exact spacing, and cancel dominance.
#[derive(Debug, Clone)]
pub(crate) struct TriggerBurst {
    rate: u32,
    trigger: Edge,
    cancel: Edge,
    count: u32,
    spacing: u32,
    remaining: u32,
    until: u32,
    retrigger: bool,
}
impl TriggerBurst {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            rate,
            trigger: Edge::default(),
            cancel: Edge::default(),
            count: 4,
            spacing: (f64::from(rate) * 0.02).round().max(1.) as u32,
            remaining: 0,
            until: 0,
            retrigger: true,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            515 if (1. ..=16.).contains(&value) && value.fract() == 0. => self.count = value as u32,
            516 if (1. ..=1000.).contains(&value) => {
                self.spacing = (value / 1000. * f64::from(self.rate)).round().max(1.) as u32
            }
            517 if value == 0. || value == 1. => self.retrigger = value == 1.,
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, trigger: f64, cancel: f64) -> [f64; 2] {
        let start = self.trigger.update(trigger);
        let stop = self.cancel.update(cancel);
        if stop {
            self.remaining = 0;
            self.until = 0;
            return [0., 0.];
        }
        let pulse = if start && (self.retrigger || self.remaining == 0) {
            self.remaining = self.count - 1;
            self.until = self.spacing;
            true
        } else if self.remaining > 0 {
            self.until -= 1;
            if self.until == 0 {
                self.remaining -= 1;
                self.until = self.spacing;
                true
            } else {
                false
            }
        } else {
            false
        };
        [f64::from(pulse), f64::from(self.remaining > 0)]
    }
}
#[cfg(test)]
mod trigger_burst_tests {
    use super::*;
    #[test]
    fn burst_count_spacing_retrigger_and_cancel_are_exact() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut b = TriggerBurst::new(rate);
            assert!(b.control(515, 3.));
            assert!(b.control(516, 1.));
            assert!(b.control(517, 0.));
            let gap = rate / 1000;
            for i in 0..=gap * 3 {
                let start = if i == 0 || i == gap / 2 { 1. } else { 0. };
                let pulse = i == 0 || i == gap || i == gap * 2;
                assert_eq!(
                    b.sample(start, 0.),
                    [f64::from(pulse), f64::from(i < gap * 2)]
                );
            }
            assert!(b.control(517, 1.));
            assert_eq!(b.sample(1., 0.), [1., 1.]);
            b.sample(0., 0.);
            assert_eq!(b.sample(1., 0.), [1., 1.]);
            b.sample(0., 0.);
            assert_eq!(b.sample(1., 1.), [0., 0.]);
            for _ in 0..gap * 3 {
                assert_eq!(b.sample(0., 0.), [0., 0.]);
            }
            assert!(b.control(515, 1.));
            assert_eq!(b.sample(1., 0.), [1., 0.]);
            assert_eq!(b.sample(1., 0.), [0., 0.]);
            for (id, v) in [
                (515, 0.),
                (515, 3.5),
                (516, 0.),
                (516, 1001.),
                (517, 0.5),
                (999, 0.),
            ] {
                assert!(!b.control(id, v));
                assert!(!b.control(id, f64::NAN));
            }
        }
    }
}

/// Monotonic fixed-capacity trigger deadlines; new events are dropped when
/// full and a one-sample overflow flag reports the drop. Cancel wins.
#[derive(Debug, Clone)]
pub(crate) struct TriggerDelay {
    rate: u32,
    trigger: Edge,
    cancel: Edge,
    frame: u64,
    delay: u64,
    deadlines: [u64; 16],
    head: usize,
    len: usize,
}
impl TriggerDelay {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            rate,
            trigger: Edge::default(),
            cancel: Edge::default(),
            frame: 0,
            delay: (f64::from(rate) * 0.1).round() as u64,
            deadlines: [0; 16],
            head: 0,
            len: 0,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        if id != 518 || !(0. ..=2000.).contains(&value) {
            return false;
        }
        self.delay = (value / 1000. * f64::from(self.rate)).round() as u64;
        self.len = 0;
        self.head = 0;
        true
    }
    pub(crate) fn sample(&mut self, trigger: f64, cancel: f64) -> [f64; 2] {
        let start = self.trigger.update(trigger);
        let stop = self.cancel.update(cancel);
        self.frame = self.frame.saturating_add(1);
        if stop {
            self.len = 0;
            self.head = 0;
            return [0., 0.];
        }
        let mut pulse = false;
        if self.len > 0 && self.deadlines[self.head] <= self.frame {
            pulse = true;
            self.head = (self.head + 1) % self.deadlines.len();
            self.len -= 1;
        }
        let mut overflow = false;
        if start {
            if self.delay == 0 {
                pulse = true;
            } else if self.len == self.deadlines.len() {
                overflow = true;
            } else {
                let i = (self.head + self.len) % self.deadlines.len();
                self.deadlines[i] = self.frame.saturating_add(self.delay);
                self.len += 1;
            }
        }
        [f64::from(pulse), f64::from(overflow)]
    }
}
#[cfg(test)]
mod trigger_delay_tests {
    use super::*;
    #[test]
    fn queued_edges_exact_deadlines_wrap_cancel_and_capacity() {
        let mut d = TriggerDelay::new(8000);
        assert!(d.control(518, 10.));
        for i in 0..160 {
            let start = i < 40 && i % 2 == 0;
            let pulse = (80..112).contains(&i) && i % 2 == 0;
            let overflow = (32..40).contains(&i) && i % 2 == 0;
            assert_eq!(
                d.sample(f64::from(start), 0.),
                [f64::from(pulse), f64::from(overflow)]
            );
        }
        // Queue had wrapped and all accepted timestamps survived the overflow.
        assert_eq!(d.sample(1., 0.), [0., 0.]);
        for _ in 0..79 {
            assert_eq!(d.sample(0., 0.), [0., 0.]);
        }
        assert_eq!(d.sample(1., 1.), [0., 0.]);
        for _ in 0..160 {
            assert_eq!(d.sample(0., 0.), [0., 0.]);
        }
        assert!(d.control(518, 0.));
        assert_eq!(d.sample(1., 0.), [1., 0.]);
        assert_eq!(d.sample(1., 0.), [0., 0.]);
        assert!(!d.control(518, -1.));
        assert!(!d.control(518, 2001.));
        assert!(!d.control(518, f64::NAN));
        assert!(!d.control(999, 0.));
    }
}

/// Use a completed high/low cycle for both measurements. Zero period means
/// invalid or stale, avoiding a separate signal that could drift out of sync.
#[derive(Debug, Clone)]
pub(crate) struct PulseMeasurement {
    rate: u32,
    clock: Edge,
    reset: Edge,
    timeout: u32,
    age: u32,
    seen: bool,
    width: u32,
    measured: [u32; 2],
    duty: bool,
}
impl PulseMeasurement {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            rate,
            clock: Edge::default(),
            reset: Edge::default(),
            timeout: rate * 2,
            age: 0,
            seen: false,
            width: 0,
            measured: [0; 2],
            duty: false,
        }
    }
    fn clear(&mut self) {
        self.age = 0;
        self.seen = false;
        self.width = 0;
        self.measured = [0; 2];
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            519 if (0.01..=10.).contains(&value) => {
                self.timeout = (value * f64::from(self.rate)).round() as u32;
                self.clear();
            }
            520 if value == 0. || value == 1. => self.duty = value == 1.,
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, clock: f64, reset: f64) -> [f64; 2] {
        let was = self.clock.high();
        let rise = self.clock.update(clock);
        let fall = was && !self.clock.high();
        let restart = self.reset.update(reset);
        if self.seen {
            self.age = self.age.saturating_add(1);
        }
        if restart {
            self.clear();
            return [0., 0.];
        }
        if self.seen && (self.age > self.timeout || (self.age == self.timeout && !rise)) {
            self.clear();
        }
        if rise {
            self.measured = if self.seen && self.width > 0 && self.width < self.age {
                [self.width, self.age]
            } else {
                [0; 2]
            };
            self.seen = true;
            self.age = 0;
            self.width = 0;
        } else if self.seen && fall {
            self.width = self.age;
        }
        let [width, period] = self.measured;
        if period == 0 {
            return [0., 0.];
        }
        let rate = f64::from(self.rate);
        [
            f64::from(width) / if self.duty { f64::from(period) } else { rate },
            f64::from(period) / rate,
        ]
    }
}
#[cfg(test)]
mod pulse_measure_tests {
    use super::*;
    #[test]
    fn width_and_period_publish_coherently_timeout_and_reset() {
        let mut p = PulseMeasurement::new(8000);
        assert!(p.control(519, 0.01));
        for i in 0..20 {
            assert_eq!(p.sample(f64::from(i < 7), 0.), [0., 0.]);
        }
        assert_eq!(p.sample(1., 0.), [7. / 8000., 20. / 8000.]);
        for i in 1..10 {
            assert_eq!(p.sample(f64::from(i < 3), 0.), [7. / 8000., 20. / 8000.]);
        }
        assert!(p.control(520, 1.));
        assert_eq!(p.sample(1., 0.), [0.3, 10. / 8000.]);
        for i in 1..80 {
            assert_eq!(p.sample(f64::from(i < 2), 0.), [0.3, 10. / 8000.]);
        }
        assert_eq!(p.sample(0., 0.), [0., 0.]);
        assert_eq!(p.sample(1., 1.), [0., 0.]);
        assert_eq!(p.sample(1., 1.), [0., 0.]);
        assert_eq!(p.sample(0., 0.), [0., 0.]);
        assert_eq!(p.sample(1., 0.), [0., 0.]);
        assert!(!p.control(519, 0.));
        assert!(!p.control(519, 10.1));
        assert!(!p.control(520, 0.5));
        assert!(!p.control(999, 0.));
        assert!(!p.control(519, f64::NAN));
    }
}

/// Shared bounded transition between three signal lanes; retarget from the
/// current weight vector rather than jumping to the prior destination.
#[derive(Debug, Clone)]
struct ThreeWayBlend {
    selected: usize,
    weights: [f64; 3],
    start: [f64; 3],
    remaining: u32,
    total: u32,
}
impl ThreeWayBlend {
    fn new(rate: u32) -> Self {
        Self {
            selected: 0,
            weights: [1., 0., 0.],
            start: [1., 0., 0.],
            remaining: 0,
            total: (0.005 * f64::from(rate)).round().max(1.) as u32,
        }
    }
    fn select(&mut self, selected: usize, smooth: bool) {
        if selected == self.selected && smooth {
            return;
        }
        self.selected = selected;
        if smooth {
            self.start = self.weights;
            self.remaining = self.total;
        } else {
            self.remaining = 0;
            self.weights = std::array::from_fn(|i| f64::from(i == selected));
        }
    }
    fn sample(&mut self, signals: [f64; 3]) -> [f64; 2] {
        // One interpolation fraction for all lanes keeps their weights
        // complementary even when retargeted before the prior move ends.
        if self.remaining > 0 {
            self.remaining -= 1;
            let t = f64::from(self.total - self.remaining) / f64::from(self.total);
            self.weights = std::array::from_fn(|i| {
                self.start[i] * (1. - t) + f64::from(i == self.selected) * t
            });
        }
        let signal = self
            .weights
            .into_iter()
            .zip(signals)
            .map(|(gain, x)| gain * x)
            .sum::<f64>();
        [signal.clamp(-16., 16.), self.selected as f64 * 0.5]
    }
}
/// Address input normalized to 0..1. Hysteresis on each boundary protects
/// against CV noise; large jumps can cross both boundaries in one frame.
#[derive(Debug, Clone)]
pub(crate) struct VoltageSelector {
    blend: ThreeWayBlend,
    hysteresis: f64,
    smooth: bool,
}
impl VoltageSelector {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            blend: ThreeWayBlend::new(rate),
            hysteresis: 0.025,
            smooth: true,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            521 if (0. ..=0.1).contains(&value) => self.hysteresis = value,
            522 if !live && (value == 0. || value == 1.) => {
                self.smooth = value == 1.;
                if !self.smooth {
                    self.blend.select(self.blend.selected, false);
                }
            }
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, [a, b, c, address]: [f64; 4]) -> [f64; 2] {
        let mut index = self.blend.selected;
        if address.is_finite() {
            let x = address.clamp(0., 1.);
            while index < 2 && x >= (index + 1) as f64 / 3. + self.hysteresis {
                index += 1;
            }
            while index > 0 && x < index as f64 / 3. - self.hysteresis {
                index -= 1;
            }
        }
        if index != self.blend.selected {
            self.blend.select(index, self.smooth);
        }
        self.blend.sample([a, b, c])
    }
}
#[cfg(test)]
mod voltage_selector_tests {
    use super::*;
    #[test]
    fn hysteresis_multiband_jumps_and_smoothing_retarget() {
        let mut s = VoltageSelector::new(8000);
        assert!(s.control(521, 0.05, true));
        assert!(s.control(522, 0., false));
        for (x, want) in [
            (0.35, [1., 0.]),
            (0.4, [2., 0.5]),
            (0.35, [2., 0.5]),
            (0.27, [1., 0.]),
            (1., [3., 1.]),
            (0.65, [3., 1.]),
            (0.5, [2., 0.5]),
            (-1., [1., 0.]),
        ] {
            assert_eq!(s.sample([1., 2., 3., x]), want);
        }
        assert!(s.control(522, 1., false));
        let mut prior = 1.;
        for i in 1..=40 {
            let [y, idx] = s.sample([1., 2., 3., 1.]);
            assert!((y - (1. + 2. * f64::from(i) / 40.)).abs() < 1e-12);
            assert_eq!(idx, 1.);
            assert!(y >= prior);
            prior = y;
        }
        assert_eq!(s.sample([1., 2., 3., 1.]), [3., 1.]);
        for i in 0..40 {
            let address = if i % 2 == 0 { 0. } else { 0.5 };
            assert!((s.sample([0.5, 0.5, 0.5, address])[0] - 0.5).abs() < 1e-12);
        }
        assert!(!s.control(521, -0.1, false));
        assert!(!s.control(521, 0.11, false));
        assert!(!s.control(522, 0.5, false));
        assert!(!s.control(522, 0., true));
        assert!(!s.control(999, 0., false));
        assert!(!s.control(521, f64::NAN, true));
    }
}

/// Independent three-lane switch with edge-clocked forward or reverse wrap.
/// Preparation can choose a deterministic initial lane.
#[derive(Debug, Clone)]
pub(crate) struct SequentialSwitch {
    blend: ThreeWayBlend,
    clock: Edge,
    reverse: bool,
    smooth: bool,
}
impl SequentialSwitch {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            blend: ThreeWayBlend::new(rate),
            clock: Edge::default(),
            reverse: false,
            smooth: true,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            523 if value == 0. || value == 1. => self.reverse = value == 1.,
            524 if value == 0. || value == 1. => {
                self.smooth = value == 1.;
                if !self.smooth {
                    self.blend.select(self.blend.selected, false);
                }
            }
            525 if (0. ..=2.).contains(&value) && value.fract() == 0. => {
                self.blend.select(value as usize, false)
            }
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, [a, b, c, clock]: [f64; 4]) -> [f64; 2] {
        if self.clock.update(clock) {
            let next = (self.blend.selected + if self.reverse { 2 } else { 1 }) % 3;
            self.blend.select(next, self.smooth);
        }
        self.blend.sample([a, b, c])
    }
}
#[cfg(test)]
mod sequential_switch_tests {
    use super::*;
    #[test]
    fn separate_directions_initial_lane_held_gate_and_bounded_gain_transition() {
        for reverse in [false, true] {
            let mut s = SequentialSwitch::new(8000);
            assert!(s.control(523, f64::from(reverse)));
            assert!(s.control(524, 0.));
            assert!(s.control(525, 1.));
            let mut index = 1;
            assert_eq!(s.sample([1., 2., 3., 0.]), [2., 0.5]);
            for _ in 0..8 {
                index = (index + if reverse { 2 } else { 1 }) % 3;
                let want = [f64::from(index + 1), f64::from(index) * 0.5];
                assert_eq!(s.sample([1., 2., 3., 0.6]), want);
                assert_eq!(s.sample([1., 2., 3., 0.5]), want);
                assert_eq!(s.sample([1., 2., 3., 0.4]), want);
            }
            assert!(s.control(525, 0.));
            assert!(s.control(524, 1.));
            assert!(s.control(523, 0.));
            for i in 1..=40 {
                let [y, idx] = s.sample([1., 2., 3., 1.]);
                assert!((y - (1. + f64::from(i) / 40.)).abs() < 1e-12);
                assert_eq!(idx, 0.5);
            }
            assert_eq!(s.sample([1., 2., 3., 1.]), [2., 0.5]);
            for (id, v) in [(523, 0.5), (524, -1.), (525, 1.5), (525, 3.), (999, 0.)] {
                assert!(!s.control(id, v));
                assert!(!s.control(id, f64::NAN));
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AhrPhase {
    Idle,
    Attack,
    Hold,
    Release,
}
/// Sample-count attack, minimum hold, and release. A held gate can extend the
/// hold, while the second input supplies an independent retrigger edge.
#[derive(Debug, Clone)]
pub(crate) struct AhrEnvelope {
    rate: u32,
    gate: Edge,
    trigger: Edge,
    times: [u32; 3],
    curve: f64,
    gate_hold: bool,
    policy: u8,
    phase: AhrPhase,
    elapsed: u32,
    start: f64,
    value: f64,
}
impl AhrEnvelope {
    pub(crate) fn new(rate: u32) -> Self {
        let frames = |s: f64| (s * f64::from(rate)).round() as u32;
        Self {
            rate,
            gate: Edge::default(),
            trigger: Edge::default(),
            times: [frames(0.01), frames(0.1), frames(0.2)],
            curve: 1.,
            gate_hold: true,
            policy: 0,
            phase: AhrPhase::Idle,
            elapsed: 0,
            start: 0.,
            value: 0.,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            526..=528 if (0. ..=30.).contains(&value) => {
                self.times[(id - 526) as usize] = (value * f64::from(self.rate)).round() as u32
            }
            529 if (0.25..=4.).contains(&value) => self.curve = value,
            530 if value == 0. || value == 1. => self.gate_hold = value == 1.,
            531 if (0. ..=2.).contains(&value) && value.fract() == 0. => self.policy = value as u8,
            _ => return false,
        }
        true
    }
    fn start_attack(&mut self) {
        if self.policy == 2 && self.phase != AhrPhase::Idle {
            return;
        }
        self.start = if self.policy == 1 { self.value } else { 0. };
        self.elapsed = 0;
        if self.times[0] == 0 {
            self.phase = AhrPhase::Hold;
            self.value = 1.;
        } else {
            self.phase = AhrPhase::Attack;
            self.value = self.start;
        }
    }
    fn release_tick(&mut self) {
        self.elapsed = self.elapsed.saturating_add(1);
        if self.elapsed >= self.times[2] {
            self.phase = AhrPhase::Idle;
            self.value = 0.;
        } else {
            let progress = f64::from(self.elapsed) / f64::from(self.times[2]);
            self.value = self.start * (1. - progress).powf(self.curve);
        }
    }
    pub(crate) fn sample(&mut self, gate: f64, trigger: f64) -> [f64; 2] {
        let gate_rise = self.gate.update(gate);
        let trigger_rise = self.trigger.update(trigger);
        if gate_rise || trigger_rise {
            self.start_attack();
        }
        match self.phase {
            AhrPhase::Idle => {}
            AhrPhase::Attack => {
                self.elapsed = self.elapsed.saturating_add(1);
                if self.elapsed >= self.times[0] {
                    self.value = 1.;
                    self.phase = AhrPhase::Hold;
                    self.elapsed = 0;
                } else {
                    let p = f64::from(self.elapsed) / f64::from(self.times[0]);
                    self.value = self.start + (1. - self.start) * p.powf(self.curve);
                }
            }
            AhrPhase::Hold => {
                if self.elapsed < self.times[1] {
                    self.elapsed += 1;
                } else if !(self.gate_hold && self.gate.high()) {
                    self.phase = AhrPhase::Release;
                    self.elapsed = 0;
                    self.start = self.value;
                    self.release_tick();
                }
            }
            AhrPhase::Release => self.release_tick(),
        }
        [self.value, f64::from(self.phase != AhrPhase::Idle)]
    }
}
#[cfg(test)]
mod ahr_tests {
    use super::*;
    #[test]
    fn exact_curved_one_shot_minimum_hold_and_zero_times() {
        let mut a = AhrEnvelope::new(8000);
        for (id, v) in [
            (526, 0.0005),
            (527, 0.00025),
            (528, 0.0005),
            (529, 2.),
            (530, 0.),
        ] {
            assert!(a.control(id, v));
        }
        for (i, want) in [
            0.0625, 0.25, 0.5625, 1., 1., 1., 0.5625, 0.25, 0.0625, 0., 0.,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                a.sample(f64::from(i == 0), 0.),
                [want, f64::from(want > 0.)]
            );
        }
        assert!(a.control(526, 0.));
        assert!(a.control(527, 0.));
        assert!(a.control(528, 0.));
        assert_eq!(a.sample(1., 0.), [0., 0.]);
        assert!(a.control(530, 1.));
        assert_eq!(a.sample(0., 0.), [0., 0.]);
        assert_eq!(a.sample(1., 0.), [1., 1.]);
        for _ in 0..20 {
            assert_eq!(a.sample(1., 0.), [1., 1.]);
        }
        assert_eq!(a.sample(0., 0.), [0., 0.]);
    }
    #[test]
    fn retrigger_modes_preserve_or_reset_attack_and_validate_ranges() {
        for (policy, expected) in [(0, 0.25), (1, 0.625), (2, 0.75)] {
            let mut a = AhrEnvelope::new(8000);
            for (id, v) in [
                (526, 0.0005),
                (527, 0.),
                (528, 0.001),
                (529, 1.),
                (531, f64::from(policy)),
            ] {
                assert!(a.control(id, v));
            }
            assert_eq!(a.sample(1., 0.)[0], 0.25);
            assert_eq!(a.sample(0., 0.)[0], 0.5);
            assert_eq!(a.sample(0., 1.)[0], expected);
            for (id, v) in [
                (526, -1.),
                (528, 31.),
                (529, 0.1),
                (530, 0.5),
                (531, 1.5),
                (999, 0.),
            ] {
                assert!(!a.control(id, v));
                assert!(!a.control(id, f64::NAN));
            }
        }
    }
}
