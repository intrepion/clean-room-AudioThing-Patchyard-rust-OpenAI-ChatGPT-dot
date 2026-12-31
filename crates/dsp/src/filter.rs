//! Topology-preserving digital state-variable filter, derived from trapezoidal integration.
use crate::ramp::Ramp;
use std::f64::consts::{FRAC_1_SQRT_2, PI};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FilterMode {
    Low,
    High,
    Band,
    Notch,
    AllPass,
    Resonator,
}

#[derive(Debug, Clone)]
pub(crate) struct Filter {
    rate: f64,
    mode: FilterMode,
    cutoff: Ramp,
    effective_cutoff: f64,
    q: Ramp,
    a1: f64,
    a2: f64,
    a3: f64,
    s1: f64,
    s2: f64,
}

impl Filter {
    pub(crate) fn new(rate: f64, mode: FilterMode) -> Self {
        let mut s = Self {
            rate,
            mode,
            cutoff: Ramp::new(1000.0),
            effective_cutoff: 1000.0,
            q: Ramp::new(FRAC_1_SQRT_2),
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            s1: 0.0,
            s2: 0.0,
        };
        s.coefficients();
        s
    }
    fn coefficients(&mut self) {
        let g = (PI * self.effective_cutoff / self.rate).tan();
        let k = 1.0 / self.q.current();
        self.a1 = 1.0 / (1.0 + g * (g + k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }
    pub(crate) fn set_cutoff(&mut self, hz: f64) -> bool {
        if !hz.is_finite() || !(5.0..=0.45 * self.rate).contains(&hz) {
            return false;
        }
        self.cutoff.set_now(hz);
        self.effective_cutoff = hz;
        self.coefficients();
        true
    }
    pub(crate) fn set_resonance(&mut self, q: f64) -> bool {
        if !q.is_finite() || !(0.5..=12.0).contains(&q) {
            return false;
        }
        self.q.set_now(q);
        self.coefficients();
        true
    }

    pub(crate) fn smooth_cutoff(&mut self, hz: f64) -> bool {
        if !hz.is_finite() || !(5.0..=0.45 * self.rate).contains(&hz) {
            return false;
        }
        self.cutoff.target(hz, self.rate);
        true
    }
    pub(crate) fn smooth_resonance(&mut self, q: f64) -> bool {
        if !q.is_finite() || !(0.5..=12.0).contains(&q) {
            return false;
        }
        self.q.target(q, self.rate);
        true
    }
    pub(crate) fn sample(&mut self, input: f64, cv: f64) -> f64 {
        let previous_q = self.q.current();
        let q = self.q.tick();
        let cutoff = self.cutoff.tick();
        let effective = if cv == 0.0 {
            cutoff
        } else {
            (cutoff * cv.clamp(-10.0, 10.0).exp2()).clamp(5.0, self.rate * 0.45)
        };
        if effective != self.effective_cutoff || previous_q != q {
            self.effective_cutoff = effective;
            self.coefficients();
        }
        let input = input.clamp(-16.0, 16.0);
        let v3 = input - self.s2;
        let v1 = self.a1 * self.s1 + self.a2 * v3;
        let v2 = self.s2 + self.a2 * self.s1 + self.a3 * v3;
        self.s1 = (2.0 * v1 - self.s1).clamp(-64.0, 64.0);
        self.s2 = (2.0 * v2 - self.s2).clamp(-64.0, 64.0);
        match self.mode {
            FilterMode::Low => v2,
            FilterMode::High => input - v1 / q - v2,
            FilterMode::Band => v1,
            FilterMode::Notch => input - v1 / q,
            FilterMode::AllPass => input - 2.0 * v1 / q,
            FilterMode::Resonator => v1 / q,
        }
        .clamp(-16.0, 16.0)
    }
}

/// Complementary one-pole shelves. A common normalization gives unity
/// magnitude at the pivot; the signed control is the shelf gain difference.
#[derive(Debug, Clone)]
pub(crate) struct StereoTiltEq {
    state: [f64; 2],
    rate: f64,
    pivot: Ramp,
    tilt: Ramp,
    mix: Ramp,
    effective_hz: f64,
    effective_tilt: f64,
    pole: f64,
    gains: [f64; 2],
}
impl StereoTiltEq {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            state: [0.; 2],
            rate: f64::from(rate),
            pivot: Ramp::new(1000.),
            tilt: Ramp::new(0.),
            mix: Ramp::new(1.),
            effective_hz: 0.,
            effective_tilt: 0.,
            pole: 0.,
            gains: [1.; 2],
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            474 if (20. ..=12000.).contains(&value) => &mut self.pivot,
            475 if (-24. ..=24.).contains(&value) => &mut self.tilt,
            476 if (0. ..=1.).contains(&value) => &mut self.mix,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], cv: f64) -> [f64; 2] {
        let base = self.pivot.tick();
        let hz = (if cv == 0. {
            base
        } else {
            base * cv.clamp(-10., 10.).exp2()
        })
        .clamp(5., self.rate * 0.45);
        let tilt = self.tilt.tick();
        let mix = self.mix.tick();
        if hz != self.effective_hz {
            self.effective_hz = hz;
            let g = (PI * hz / self.rate).tan();
            self.pole = g / (1. + g);
        }
        if tilt != self.effective_tilt {
            self.effective_tilt = tilt;
            let high = 10_f64.powf(tilt / 40.);
            let low = 1. / high;
            let norm = ((low * low + high * high) * 0.5).sqrt();
            self.gains = [low / norm, high / norm];
        }
        std::array::from_fn(|i| {
            let dry = input[i].clamp(-16., 16.);
            let v = (dry - self.state[i]) * self.pole;
            let low = v + self.state[i];
            self.state[i] = (low + v).clamp(-32., 32.);
            // Exact neutral and dry endpoints; filter history is still advanced.
            if tilt == 0. || mix == 0. {
                return dry;
            }
            let wet = self.gains[0] * low + self.gains[1] * (dry - low);
            (dry * (1. - mix) + wet * mix).clamp(-16., 16.)
        })
    }
}
#[cfg(test)]
mod stereo_tilt_tests {
    use super::*;
    #[test]
    fn pivot_magnitude_is_unity_and_shelf_difference_matches_authored_db() {
        for tilt in [-24., -12., 12., 24.] {
            let mut e = StereoTiltEq::new(48000);
            assert!(e.control(474, 1000., false));
            assert!(e.control(475, tilt, false));
            let mut input_energy = 0.;
            let mut output_energy = 0.;
            for i in 0..9600 {
                let x = 0.2 * (std::f64::consts::TAU * 1000. * f64::from(i) / 48000.).sin();
                let y = e.sample([x, 0.], 0.);
                assert_eq!(y[1], 0.);
                if i >= 4800 {
                    input_energy += x * x;
                    output_energy += y[0] * y[0];
                }
            }
            assert!((output_energy / input_energy - 1.).abs() < 1e-10);
            assert!((20. * (e.gains[1] / e.gains[0]).log10() - tilt).abs() < 1e-12);
            for _ in 0..4800 {
                e.sample([0.25, -0.125], 0.);
            }
            let y = e.sample([0.25, -0.125], 0.);
            assert!(
                (y[0] - 0.25 * e.gains[0]).abs() < 1e-10
                    && (y[1] + 0.125 * e.gains[0]).abs() < 1e-10
            );
            for i in 0..4800 {
                e.sample([if i % 2 == 0 { 0.25 } else { -0.25 }, 0.], 0.);
            }
            let y = e.sample([0.25, 0.], 0.);
            assert!((y[0] - 0.25 * e.gains[1]).abs() < 1e-10);
        }
    }
    #[test]
    fn neutral_and_dry_endpoints_are_exact_even_after_live_tilt() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut e = StereoTiltEq::new(rate);
            assert_eq!(e.sample([0.3, -0.1], 0.), [0.3, -0.1]);
            assert!(e.control(475, 24., true));
            assert!(e.control(474, 12000., true));
            for _ in 0..rate / 200 {
                assert!(
                    e.sample([100., -100.], 10.)
                        .iter()
                        .all(|x| x.is_finite() && x.abs() <= 16.)
                );
            }
            assert_eq!(e.tilt.current(), 24.);
            assert_eq!(e.effective_hz, f64::from(rate) * 0.45);
            assert!(e.control(476, 0., false));
            assert_eq!(e.sample([0.3, -0.1], 0.), [0.3, -0.1]);
            assert!(e.control(475, 0., false));
            assert!(e.control(476, 1., false));
            assert_eq!(e.sample([0.2, -0.4], 0.), [0.2, -0.4]);
            for (id, v) in [(474, 19.), (475, 24.1), (476, 1.1), (999, 0.)] {
                assert!(!e.control(id, v, true));
                assert!(!e.control(id, f64::NAN, false));
            }
        }
    }
}
/// Shared TPT coefficients; each stereo path retains independent state for
/// one dual-output stage and two second-stage branches.
#[derive(Debug, Clone, Copy, Default)]
struct MorphStage {
    s1: f64,
    s2: f64,
}
impl MorphStage {
    fn normalized_band(&mut self, x: f64, [a1, a2, a3, k]: [f64; 4]) -> f64 {
        let v3 = x - self.s2;
        let v1 = a1 * self.s1 + a2 * v3;
        let v2 = self.s2 + a2 * self.s1 + a3 * v3;
        self.s1 = (2. * v1 - self.s1).clamp(-64., 64.);
        self.s2 = (2. * v2 - self.s2).clamp(-64., 64.);
        k * v1
    }
    fn sample(&mut self, input: f64, [a1, a2, a3, k]: [f64; 4]) -> [f64; 2] {
        let x = input.clamp(-16., 16.);
        let v3 = x - self.s2;
        let v1 = a1 * self.s1 + a2 * v3;
        let v2 = self.s2 + a2 * self.s1 + a3 * v3;
        self.s1 = (2. * v1 - self.s1).clamp(-64., 64.);
        self.s2 = (2. * v2 - self.s2).clamp(-64., 64.);
        [v2.clamp(-16., 16.), (x - k * v1 - v2).clamp(-16., 16.)]
    }
}
#[derive(Debug, Clone)]
pub(crate) struct StereoFilterMorph {
    stages: [[MorphStage; 3]; 2],
    rate: f64,
    cutoff: Ramp,
    q: Ramp,
    response: Ramp,
    slope: Ramp,
    mix: Ramp,
    effective_hz: f64,
    effective_q: f64,
    coefficients: [f64; 4],
}
impl StereoFilterMorph {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            stages: [[MorphStage::default(); 3]; 2],
            rate: f64::from(rate),
            cutoff: Ramp::new(1000.),
            q: Ramp::new(FRAC_1_SQRT_2),
            response: Ramp::new(0.),
            slope: Ramp::new(0.),
            mix: Ramp::new(1.),
            effective_hz: 0.,
            effective_q: 0.,
            coefficients: [0.; 4],
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            469 if (20. ..=16000.).contains(&value) => &mut self.cutoff,
            470 if (0.5..=4.).contains(&value) => &mut self.q,
            471 if (0. ..=1.).contains(&value) => &mut self.response,
            472 if (0. ..=1.).contains(&value) => &mut self.slope,
            473 if (0. ..=1.).contains(&value) => &mut self.mix,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], cv: f64) -> [f64; 2] {
        let base = self.cutoff.tick();
        let hz = (if cv == 0. {
            base
        } else {
            base * cv.clamp(-10., 10.).exp2()
        })
        .clamp(5., self.rate * 0.45);
        let q = self.q.tick();
        if hz != self.effective_hz || q != self.effective_q {
            self.effective_hz = hz;
            self.effective_q = q;
            let g = (PI * hz / self.rate).tan();
            let k = 1. / q;
            let a1 = 1. / (1. + g * (g + k));
            let a2 = g * a1;
            self.coefficients = [a1, a2, g * a2, k];
        }
        let response = self.response.tick();
        let slope = self.slope.tick();
        let mix = self.mix.tick();
        std::array::from_fn(|i| {
            let dry = input[i].clamp(-16., 16.);
            let [l, h] = self.stages[i][0].sample(dry, self.coefficients);
            let low2 = self.stages[i][1].sample(l, self.coefficients)[0];
            let high2 = self.stages[i][2].sample(h, self.coefficients)[1];
            let low = l + (low2 - l) * slope;
            let high = h + (high2 - h) * slope;
            let wet = low + (high - low) * response;
            (dry * (1. - mix) + wet * mix).clamp(-16., 16.)
        })
    }
}

#[cfg(test)]
mod morph_filter_tests {
    use super::*;
    #[test]
    fn endpoints_and_intermediate_response_match_independent_filter_cascades() {
        let rate = 48000;
        for response in [0., 0.4, 1.] {
            for slope in [0., 0.7, 1.] {
                let mut a = StereoFilterMorph::new(rate);
                for (id, v) in [
                    (469, 1000.),
                    (470, FRAC_1_SQRT_2),
                    (471, response),
                    (472, slope),
                ] {
                    assert!(a.control(id, v, false));
                }
                let mut low = Filter::new(f64::from(rate), FilterMode::Low);
                let mut high = Filter::new(f64::from(rate), FilterMode::High);
                let mut low2 = low.clone();
                let mut high2 = high.clone();
                for i in 0..4096 {
                    let x = (f64::from(i) * 0.31).sin() * 0.3;
                    let l = low.sample(x, 0.);
                    let h = high.sample(x, 0.);
                    let ll = l + (low2.sample(l, 0.) - l) * slope;
                    let hh = h + (high2.sample(h, 0.) - h) * slope;
                    let expected = ll + (hh - ll) * response;
                    let y = a.sample([x, 0.], 0.);
                    assert!((y[0] - expected).abs() < 1e-12);
                    assert_eq!(y[1], 0.);
                }
            }
        }
    }
    #[test]
    fn dc_slope_rejection_and_cv_clamp_are_bounded() {
        let mut a = StereoFilterMorph::new(48000);
        let mut b = a.clone();
        assert!(b.control(471, 1., false));
        assert!(b.control(472, 1., false));
        for _ in 0..8192 {
            a.sample([0.3, -0.2], 0.);
            b.sample([0.3, -0.2], 0.);
        }
        let low = a.sample([0.3, -0.2], 0.);
        let high = b.sample([0.3, -0.2], 0.);
        assert!((low[0] - 0.3).abs() < 1e-10 && (low[1] + 0.2).abs() < 1e-10);
        assert!(high.iter().all(|x| x.abs() < 1e-10));
        let mut a = StereoFilterMorph::new(48000);
        let mut b = a.clone();
        assert!(b.control(472, 1., false));
        let (mut e1, mut e2) = (0., 0.);
        for i in 0..4096 {
            let x = (std::f64::consts::TAU * 8000. * f64::from(i) / 48000.).sin() * 0.3;
            let y = a.sample([x, 0.], 0.)[0];
            let z = b.sample([x, 0.], 0.)[0];
            if i > 2048 {
                e1 += y * y;
                e2 += z * z;
            }
        }
        assert!(e2 < e1 * 0.05);
        for (id, v) in [
            (469, 19.),
            (470, 4.1),
            (471, 1.1),
            (472, -0.1),
            (473, 2.),
            (999, 0.),
        ] {
            assert!(!a.control(id, v, false));
            assert!(!a.control(id, f64::NAN, true));
        }
        for rate in [8000, 96000, 384000] {
            let mut f = StereoFilterMorph::new(rate);
            assert!(f.control(469, 16000., false));
            assert!(f.control(470, 4., false));
            for _ in 0..1024 {
                assert!(
                    f.sample([100., -100.], 10.)
                        .iter()
                        .all(|x| x.is_finite() && x.abs() <= 16.)
                );
            }
            assert_eq!(f.effective_hz, f64::from(rate) * 0.45);
            assert!(f.control(473, 0., false));
            assert_eq!(f.sample([0.3, -0.2], 0.), [0.3, -0.2]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notch_cancels_at_center_and_allpass_preserves_magnitude() {
        for rate in [8000.0, 48000.0, 96000.0] {
            for hz in [125.0, 1000.0, 2500.0] {
                let mut notch = Filter::new(rate, FilterMode::Notch);
                let mut all = Filter::new(rate, FilterMode::AllPass);
                assert!(notch.set_cutoff(1000.0));
                assert!(all.set_cutoff(1000.0));
                let mut n = 0.0;
                let mut a = 0.0;
                let mut cross = 0.0;
                let length = rate as u32;
                for i in 0..length {
                    let x = (2.0 * PI * hz * f64::from(i) / rate).sin();
                    let yn = notch.sample(x, 0.0);
                    let ya = all.sample(x, 0.0);
                    if i >= length / 2 {
                        n += yn * yn;
                        a += ya * ya;
                        cross += x * ya;
                    }
                }
                let power = a / f64::from(length / 2);
                assert!((power - 0.5).abs() < 1e-9);
                if hz == 1000.0 {
                    assert!(n < 1e-15);
                    assert!((cross / f64::from(length / 2) + 0.5).abs() < 1e-9);
                } else {
                    assert!(n / f64::from(length / 2) > 0.2);
                }
            }
        }
    }

    fn rms_at(hz: f64, mode: FilterMode) -> f64 {
        let mut f = Filter::new(48000.0, mode);
        let mut energy = 0.0;
        for i in 0..48000 {
            let v = f.sample((2.0 * PI * hz * f64::from(i) / 48000.0).sin(), 0.0);
            if i >= 24000 {
                energy += v * v;
            }
        }
        (energy / 24000.0).sqrt()
    }
    #[test]
    fn lowpass_passband_corner_stopband() {
        assert!(rms_at(100.0, FilterMode::Low) > 0.70);
        assert!((rms_at(1000.0, FilterMode::Low) - 0.5).abs() < 0.00001);
        assert!(rms_at(8000.0, FilterMode::Low) < 0.012);
    }
    #[test]
    fn highpass_and_bandpass_frequency_response() {
        assert!(rms_at(100.0, FilterMode::High) < 0.008);
        assert!((rms_at(1000.0, FilterMode::High) - 0.5).abs() < 1e-5);
        assert!(rms_at(8000.0, FilterMode::High) > 0.70);
        assert!(rms_at(100.0, FilterMode::Band) < 0.072);
        assert!((rms_at(1000.0, FilterMode::Band) - 0.5).abs() < 1e-5);
        assert!(rms_at(8000.0, FilterMode::Band) < 0.081);
    }

    #[test]
    fn resonance_measured_at_center_and_bounded_under_extremes() {
        let mut f = Filter::new(48000.0, FilterMode::Low);
        assert!(f.set_resonance(4.0));
        assert!(!f.set_resonance(12.1));
        assert!(!f.set_resonance(f64::NAN));
        let mut energy = 0.0;
        for i in 0..48000 {
            let x = f.sample((2.0 * PI * 1000.0 * f64::from(i) / 48000.0).sin(), 0.0);
            if i >= 24000 {
                energy += x * x;
            }
        }
        assert!(((energy / 24000.0).sqrt() - 4.0 * FRAC_1_SQRT_2).abs() < 1e-6);
        for rate in [8000.0, 44100.0, 48000.0, 192000.0, 384000.0] {
            for mode in [FilterMode::Low, FilterMode::High, FilterMode::Band] {
                let mut f = Filter::new(rate, mode);
                for i in 0..2000 {
                    assert!(f.set_cutoff(if i % 2 == 0 { 5.0 } else { rate * 0.45 }));
                    assert!(f.set_resonance(if i % 3 == 0 { 0.5 } else { 12.0 }));
                    let output = f.sample(if i % 2 == 0 { 100.0 } else { -100.0 }, 0.0);
                    assert!(output.is_finite() && output.abs() <= 16.0);
                }
            }
        }
    }

    #[test]
    fn cutoff_cv_matches_doubled_frequency_and_returns_to_base() {
        let mut dynamic = Filter::new(48000.0, FilterMode::Low);
        let mut static_filter = dynamic.clone();
        assert!(static_filter.set_cutoff(2000.0));
        for i in 0..1024 {
            let x = (i as f64 * 0.31).sin();
            assert_eq!(dynamic.sample(x, 1.0), static_filter.sample(x, 0.0));
        }
        assert!(static_filter.set_cutoff(1000.0));
        for i in 0..1024 {
            let x = (i as f64 * 0.31).sin();
            assert_eq!(dynamic.sample(x, 0.0), static_filter.sample(x, 0.0));
        }
        for i in 0..1000 {
            assert!(
                dynamic
                    .sample(1.0, if i % 2 == 0 { 100.0 } else { -100.0 })
                    .is_finite()
            );
        }
    }

    #[test]
    fn cutoff_validation_and_dc_settling() {
        let mut f = Filter::new(48000.0, FilterMode::Low);
        assert!(f.set_cutoff(200.0));
        assert!(!f.set_cutoff(f64::NAN));
        assert!(!f.set_cutoff(24000.0));
        for _ in 0..10000 {
            f.sample(0.5, 0.0);
        }
        assert!((f.sample(0.5, 0.0) - 0.5).abs() < 1e-12);
        for _ in 0..10000 {
            f.sample(0.0, 0.0);
        }
        assert!(f.sample(0.0, 0.0).abs() < 1e-12);
    }
}

/// Complementary three-band tonal equalizer. All-unity sum reconstructs input.
#[derive(Debug, Clone)]
pub(crate) struct Eq3 {
    rate: f64,
    low: f64,
    high_low: f64,
    low_alpha: f64,
    high_alpha: f64,
    gains: [f64; 3],
}
impl Eq3 {
    pub(crate) fn new(rate: u32) -> Self {
        let mut s = Self {
            rate: f64::from(rate),
            low: 0.0,
            high_low: 0.0,
            low_alpha: 0.0,
            high_alpha: 0.0,
            gains: [1.0; 3],
        };
        s.configure(250.0, 3000.0, [1.0; 3]);
        s
    }
    pub(crate) fn configure(&mut self, low_hz: f64, high_hz: f64, gains: [f64; 3]) -> bool {
        if !low_hz.is_finite()
            || !high_hz.is_finite()
            || !(20.0..high_hz).contains(&low_hz)
            || high_hz > self.rate * 0.45
            || !gains
                .into_iter()
                .all(|g| g.is_finite() && (0.0..=4.0).contains(&g))
        {
            return false;
        }
        self.low_alpha = -(-2.0 * PI * low_hz / self.rate).exp_m1();
        self.high_alpha = -(-2.0 * PI * high_hz / self.rate).exp_m1();
        self.gains = gains;
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let x = input.clamp(-16.0, 16.0);
        self.low += (x - self.low) * self.low_alpha;
        self.high_low += (x - self.high_low) * self.high_alpha;
        let high = x - self.high_low;
        let mid = self.high_low - self.low;
        (self.low * self.gains[0] + mid * self.gains[1] + high * self.gains[2]).clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod eq_tests {
    use super::*;
    fn rms(freq: f64, gains: [f64; 3]) -> f64 {
        let mut e = Eq3::new(48000);
        e.configure(250.0, 3000.0, gains);
        let mut energy = 0.0;
        for i in 0..48000 {
            let y = e.sample((f64::from(i) * 2.0 * PI * freq / 48000.0).sin());
            if i >= 24000 {
                energy += y * y;
            }
        }
        (energy / 24000.0).sqrt()
    }
    #[test]
    fn equalizer_unity_and_band_selectivity() {
        let mut e = Eq3::new(48000);
        assert!(!e.configure(4000.0, 3000.0, [1.0; 3]));
        assert!(!e.configure(250.0, 3000.0, [1.0, f64::NAN, 1.0]));
        for i in 0..2048 {
            let x = (f64::from(i) * 0.37).sin();
            assert!((e.sample(x) - x).abs() < 1e-12);
        }
        assert!(rms(50.0, [1.0, 0.0, 0.0]) > 0.68);
        assert!(rms(6000.0, [1.0, 0.0, 0.0]) < 0.04);
        assert!(rms(50.0, [0.0, 0.0, 1.0]) < 0.02);
        assert!(rms(6000.0, [0.0, 0.0, 1.0]) > 0.5);
        assert!(rms(1000.0, [0.0, 1.0, 0.0]) > 0.5);
    }
}

#[cfg(test)]
mod live_control_tests {
    use super::*;
    #[test]
    fn smoothed_cutoff_and_resonance_are_bounded_and_reach_exact_targets() {
        let mut filter = Filter::new(8000.0, FilterMode::Low);
        for bad in [f64::NAN, f64::INFINITY, 4.0, 3601.0] {
            assert!(!filter.smooth_cutoff(bad));
        }
        for bad in [f64::NAN, f64::INFINITY, 0.49, 12.01] {
            assert!(!filter.smooth_resonance(bad));
        }
        assert!(filter.smooth_cutoff(2000.0) && filter.smooth_resonance(2.0));
        for _ in 0..40 {
            assert!(filter.sample(0.25, 0.0).is_finite());
        }
        assert_eq!(filter.cutoff.current(), 2000.0);
        assert_eq!(filter.q.current(), 2.0);
        assert!(filter.sample(0.0, 10.0).is_finite());
        assert_eq!(filter.effective_cutoff, 3600.0);
        assert!(filter.sample(0.0, -10.0).is_finite());
        assert_eq!(filter.effective_cutoff, 5.0);
    }
}

/// Independently derived four-trapezoidal-one-pole ladder. Linear feedback
/// is solved analytically per sample, not with an extra delayed feedback loop.
#[derive(Debug, Clone)]
pub(crate) struct Ladder {
    rate: f64,
    cutoff: Ramp,
    feedback: Ramp,
    effective: f64,
    g: f64,
    states: [f64; 4],
    mode: u8,
}
impl Ladder {
    pub(crate) fn new(rate: f64) -> Self {
        let t = (PI * 1000.0 / rate).tan();
        Self {
            rate,
            cutoff: Ramp::new(1000.0),
            feedback: Ramp::new(0.0),
            effective: 1000.0,
            g: t / (1.0 + t),
            states: [0.0; 4],
            mode: 0,
        }
    }
    pub(crate) fn control(&mut self, parameter: u32, value: f64, live: bool) -> bool {
        let ramp = match parameter {
            67 if (5.0..=self.rate * 0.4).contains(&value) => &mut self.cutoff,
            68 if (0.0..=3.5).contains(&value) => &mut self.feedback,
            69 if !live && (0.0..=2.0).contains(&value) && value.fract() == 0.0 => {
                self.mode = value as u8;
                return true;
            }
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: f64, cv: f64) -> f64 {
        let cutoff = self.cutoff.tick();
        let pitch = if cv.is_finite() {
            cv.clamp(-10.0, 10.0)
        } else {
            0.0
        };
        let effective =
            (cutoff * if pitch == 0.0 { 1.0 } else { pitch.exp2() }).clamp(5.0, self.rate * 0.4);
        if effective != self.effective {
            self.effective = effective;
            let t = (PI * effective / self.rate).tan();
            self.g = t / (1.0 + t);
        }
        let g = self.g;
        let k = self.feedback.tick();
        let x = if input.is_finite() {
            input.clamp(-16.0, 16.0)
        } else {
            0.0
        };
        // The cascade output is g^4 * u + offset, where u = x - k*y4.
        let offset = self.states.iter().fold(0.0, |y, z| g * y + (1.0 - g) * z);
        let g2 = g * g;
        let u = (x - k * offset) / (1.0 + k * g2 * g2);
        let mut y = u;
        let mut stages = [0.0; 4];
        for (z, out) in self.states.iter_mut().zip(&mut stages) {
            let v = (y - *z) * g;
            y = v + *z;
            *z = (y + v).clamp(-64.0, 64.0);
            *out = y;
        }
        let [a, b, c, d] = stages;
        match self.mode {
            1 => 4.0 * (b - 2.0 * c + d),
            2 => u - 4.0 * a + 6.0 * b - 4.0 * c + d,
            _ => d,
        }
        .clamp(-16.0, 16.0)
    }
}

#[cfg(test)]
mod ladder_tests {
    use super::*;
    #[test]
    fn ladder_modes_match_independent_bilinear_response_without_feedback() {
        let rate = 48000.0;
        let cutoff = 1200.0;
        for mode in 0..3 {
            for tone in [120.0, 1200.0, 6000.0] {
                let mut f = Ladder::new(rate);
                assert!(f.control(67, cutoff, false));
                assert!(f.control(69, f64::from(mode), false));
                let r = (PI * tone / rate).tan() / (PI * cutoff / rate).tan();
                let low = 1.0 / (1.0 + r * r).sqrt();
                let high = r * low;
                let expected = match mode {
                    0 => low.powi(4),
                    1 => 4.0 * low * low * high * high,
                    _ => high.powi(4),
                } / std::f64::consts::SQRT_2;
                let mut energy = 0.0;
                for i in 0..48000 {
                    let y = f.sample((2.0 * PI * tone * f64::from(i) / rate).sin(), 0.0);
                    if i >= 24000 {
                        energy += y * y;
                    }
                }
                assert!(((energy / 24000.0).sqrt() - expected).abs() < 1e-9);
            }
        }
    }
    #[test]
    fn ladder_feedback_dc_gain_and_extreme_modulation_are_bounded() {
        for rate in [8000.0, 48000.0, 384000.0] {
            let mut f = Ladder::new(rate);
            assert!(f.control(68, 3.5, false));
            for _ in 0..(rate * 0.1) as usize {
                f.sample(0.5, 0.0);
            }
            assert!((f.sample(0.5, 0.0) - 0.5 / 4.5).abs() < 1e-9);
            assert!(f.control(67, 5.0, true));
            assert!(f.control(68, 0.0, true));
            for i in 0..1000 {
                let v = f.sample(
                    if i % 2 == 0 { 16.0 } else { -16.0 },
                    if i % 3 == 0 { 10.0 } else { -10.0 },
                );
                assert!(v.is_finite() && v.abs() <= 16.0);
            }
            for _ in 0..(rate * 0.005).round() as usize {
                f.sample(0.0, 0.0);
            }
            assert_eq!(f.cutoff.current(), 5.0);
            assert_eq!(f.feedback.current(), 0.0);
            for (id, bad) in [
                (67, 0.0),
                (67, rate),
                (68, -0.1),
                (68, 4.0),
                (69, 1.5),
                (70, 0.0),
                (68, f64::NAN),
            ] {
                assert!(!f.control(id, bad, false));
            }
            assert!(!f.control(69, 1.0, true));
            assert!(f.sample(f64::NAN, f64::NAN).is_finite());
        }
    }
}

/// Parallel unity-peak bandpass resonators with independent tuning and Q.
#[derive(Debug, Clone)]
pub(crate) struct ResonatorPair([Filter; 2]);
impl ResonatorPair {
    pub(crate) fn new(rate: f64) -> Self {
        let mut filters = std::array::from_fn(|_| Filter::new(rate, FilterMode::Resonator));
        for (filter, hz) in filters.iter_mut().zip([440.0, 880.0]) {
            filter.set_cutoff(hz);
            filter.set_resonance(4.0);
        }
        Self(filters)
    }
    pub(crate) fn control(&mut self, parameter: u32, value: f64, live: bool) -> bool {
        if !(70..=73).contains(&parameter) {
            return false;
        }
        let filter = &mut self.0[((parameter - 70) / 2) as usize];
        match (parameter.is_multiple_of(2), live) {
            (true, false) => filter.set_cutoff(value),
            (true, true) => filter.smooth_cutoff(value),
            (false, false) => filter.set_resonance(value),
            (false, true) => filter.smooth_resonance(value),
        }
    }
    pub(crate) fn sample(&mut self, input: f64, cv: f64) -> [f64; 2] {
        self.0.each_mut().map(|f| f.sample(input, cv))
    }
}

#[cfg(test)]
mod resonator_tests {
    use super::*;
    #[test]
    fn parallel_resonators_are_independent_and_unity_peak_at_center() {
        let rate = 48000.0;
        for (tone, selected) in [(440.0, 0), (880.0, 1)] {
            let mut pair = ResonatorPair::new(rate);
            let mut energy = [0.0; 2];
            for i in 0..48000 {
                let y = pair.sample((2.0 * PI * tone * f64::from(i) / rate).sin(), 0.0);
                if i >= 24000 {
                    for c in 0..2 {
                        energy[c] += y[c] * y[c];
                    }
                }
            }
            assert!((energy[selected] / 24000.0 - 0.5).abs() < 1e-9);
            assert!(energy[1 - selected] < energy[selected] * 0.1);
        }
        let mut pair = ResonatorPair::new(rate);
        let mut reference = pair.clone();
        assert!(pair.control(70, 1100.0, true) && pair.control(71, 8.0, true));
        for i in 0..1200 {
            let x = (2.0 * PI * 880.0 * f64::from(i) / rate).sin();
            let a = pair.sample(x, 0.5);
            let b = reference.sample(x, 0.5);
            assert_eq!(a[1], b[1]);
        }
        assert!(pair.control(72, 2000.0, false) && pair.control(73, 12.0, false));
        for (id, bad) in [
            (69, 1.0),
            (74, 1.0),
            (70, 0.0),
            (71, 13.0),
            (72, f64::NAN),
            (73, 0.4),
        ] {
            assert!(!pair.control(id, bad, false));
        }
    }
}

/// Four bounded parallel resonators. Damping maps to Q with increased
/// resolution near the broad/short-decay end of the control.
#[derive(Debug, Clone)]
pub(crate) struct ResonatorBank {
    filters: [Filter; 4],
    mix: Ramp,
    rate: f64,
}
impl ResonatorBank {
    pub(crate) fn new(rate: f64) -> Self {
        let mut filters = std::array::from_fn(|_| Filter::new(rate, FilterMode::Resonator));
        for (f, hz) in filters.iter_mut().zip([440.0, 660.0, 880.0, 1320.0]) {
            f.set_cutoff(hz);
            f.set_resonance(Self::q(0.5));
        }
        Self {
            filters,
            mix: Ramp::new(1.0),
            rate,
        }
    }
    fn q(damping: f64) -> f64 {
        0.5 + 11.5 * (1.0 - damping).powi(2)
    }
    pub(crate) fn control(&mut self, parameter: u32, value: f64, live: bool) -> bool {
        match parameter {
            74..=77 => {
                let filter = &mut self.filters[(parameter - 74) as usize];
                if live {
                    filter.smooth_cutoff(value)
                } else {
                    filter.set_cutoff(value)
                }
            }
            78 if (0.0..=1.0).contains(&value) => {
                let q = Self::q(value);
                for f in &mut self.filters {
                    if live {
                        f.smooth_resonance(q);
                    } else {
                        f.set_resonance(q);
                    }
                }
                true
            }
            79 if (0.0..=1.0).contains(&value) => {
                if live {
                    self.mix.target(value, self.rate);
                } else {
                    self.mix.set_now(value);
                }
                true
            }
            _ => false,
        }
    }
    pub(crate) fn sample(&mut self, input: f64, cv: f64) -> f64 {
        let wet = self
            .filters
            .iter_mut()
            .map(|f| f.sample(input, cv))
            .sum::<f64>()
            * 0.25;
        let mix = self.mix.tick();
        (input.clamp(-16.0, 16.0) * (1.0 - mix) + wet * mix).clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod bank_tests {
    use super::*;
    #[test]
    fn bank_matches_four_independent_resonators_and_dry_mix() {
        let rate = 48000.0;
        let mut bank = ResonatorBank::new(rate);
        let mut reference =
            std::array::from_fn::<_, 4, _>(|_| Filter::new(rate, FilterMode::Resonator));
        for (i, (f, hz)) in reference
            .iter_mut()
            .zip([220.0, 440.0, 660.0, 880.0])
            .enumerate()
        {
            assert!(bank.control(74 + i as u32, hz, false));
            assert!(f.set_cutoff(hz));
            assert!(f.set_resonance(ResonatorBank::q(0.2)));
        }
        assert!(bank.control(78, 0.2, false));
        assert!(bank.control(79, 0.65, false));
        for i in 0..4096 {
            let input = (2.0 * PI * 660.0 * f64::from(i) / rate).sin();
            let expected = 0.35 * input
                + 0.65
                    * reference
                        .iter_mut()
                        .map(|f| f.sample(input, 0.0))
                        .sum::<f64>()
                    * 0.25;
            assert!((bank.sample(input, 0.0) - expected).abs() < 1e-12);
        }
        assert!(bank.control(79, 0.0, true));
        for _ in 0..240 {
            bank.sample(0.2, 0.0);
        }
        assert_eq!(bank.sample(0.125, 0.0), 0.125);
        for (id, bad) in [
            (73, 0.0),
            (80, 0.0),
            (74, 0.0),
            (75, f64::NAN),
            (78, -0.1),
            (78, 1.1),
            (79, 1.1),
        ] {
            assert!(!bank.control(id, bad, false));
        }
    }
    #[test]
    fn increased_damping_shortens_the_impulse_tail() {
        let mut high = ResonatorBank::new(48000.0);
        let mut low = high.clone();
        assert!(high.control(78, 1.0, false));
        assert!(low.control(78, 0.0, false));
        high.sample(1.0, 0.0);
        low.sample(1.0, 0.0);
        let mut energies = [0.0; 2];
        for i in 0..4800 {
            let y = [high.sample(0.0, 0.0), low.sample(0.0, 0.0)];
            if i >= 480 {
                for c in 0..2 {
                    energies[c] += y[c] * y[c];
                }
            }
        }
        assert!(energies[1] > energies[0] * 100.0, "{energies:?}");
        assert!(low.control(78, 1.0, true));
        for _ in 0..240 {
            low.sample(0.0, 0.0);
        }
        assert!(low.filters.iter().all(|f| f.q.current() == 0.5));
    }
}

/// Original vowel-like spectral profiles, not sampled speech or a third-party
/// preset. Three weighted unity-peak bandpasses preserve independent tuning.
const FORMANTS: [[f64; 3]; 5] = [
    [800.0, 1200.0, 2600.0], // open
    [450.0, 2000.0, 2800.0], // bright
    [320.0, 2350.0, 3200.0], // narrow
    [500.0, 900.0, 2450.0],  // round
    [280.0, 700.0, 2200.0],  // deep
];
const FORMANT_WEIGHTS: [f64; 3] = [1.0, 0.65, 0.4];
#[derive(Debug, Clone)]
pub(crate) struct Formant {
    filters: [Filter; 3],
    rate: f64,
    shift: Ramp,
    mix: Ramp,
}
impl Formant {
    pub(crate) fn new(rate: f64) -> Self {
        let mut filters = std::array::from_fn(|_| Filter::new(rate, FilterMode::Resonator));
        for (f, q) in filters.iter_mut().zip([5.0, 8.0, 10.0]) {
            f.set_resonance(q);
        }
        let mut f = Self {
            filters,
            rate,
            shift: Ramp::new(0.0),
            mix: Ramp::new(1.0),
        };
        f.control(80, 0.0, false);
        f
    }
    pub(crate) fn control(&mut self, parameter: u32, value: f64, live: bool) -> bool {
        let ramp = match parameter {
            80 if !live && (0.0..=4.0).contains(&value) && value.fract() == 0.0 => {
                for (f, hz) in self.filters.iter_mut().zip(FORMANTS[value as usize]) {
                    f.set_cutoff(hz);
                }
                return true;
            }
            81 if (-1.0..=1.0).contains(&value) => &mut self.shift,
            82 if (0.0..=1.0).contains(&value) => &mut self.mix,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: f64, cv: f64) -> f64 {
        let pitch = (if cv.is_finite() { cv } else { 0.0 } + self.shift.tick()).clamp(-10.0, 10.0);
        let wet = self
            .filters
            .iter_mut()
            .zip(FORMANT_WEIGHTS)
            .map(|(f, w)| f.sample(input, pitch) * w)
            .sum::<f64>()
            / 2.05;
        let mix = self.mix.tick();
        (input.clamp(-16.0, 16.0) * (1.0 - mix) + wet * mix).clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod formant_tests {
    use super::*;
    #[test]
    fn formant_profiles_match_independent_weighted_filters_and_distinct_centers() {
        for rate in [8000.0, 48000.0, 384000.0] {
            let mut f = Formant::new(rate);
            for (preset, frequencies) in FORMANTS.iter().enumerate() {
                assert!(f.control(80, preset as f64, false));
                let mut reference = f.clone();
                // The independent copies are driven through explicit settings
                // and weighted independently, rather than another Formant sample.
                for (filter, hz) in reference.filters.iter_mut().zip(frequencies) {
                    assert!(filter.set_cutoff(*hz));
                }
                assert!(f.control(81, 0.25, false));
                assert!(f.control(82, 0.8, false));
                for i in 0..257 {
                    let x = (2.0 * PI * 300.0 * f64::from(i) / rate).sin();
                    let want = 0.2 * x
                        + 0.8
                            * reference
                                .filters
                                .iter_mut()
                                .zip(FORMANT_WEIGHTS)
                                .map(|(b, w)| b.sample(x, 0.75) * w)
                                .sum::<f64>()
                            / 2.05;
                    assert!((f.sample(x, 0.5) - want).abs() < 1e-12);
                }
            }
            assert!(f.control(82, 0.0, true));
            for _ in 0..(rate * 0.005).round() as usize {
                f.sample(0.0, 0.0);
            }
            assert_eq!(f.sample(0.25, 0.0), 0.25);
            for (id, bad) in [(80, 1.5), (80, 5.0), (81, -1.1), (82, 1.1), (83, 0.0)] {
                assert!(!f.control(id, bad, false));
            }
            assert!(!f.control(80, 1.0, true));
        }
    }
    #[test]
    fn narrow_and_open_profiles_favor_different_frequencies() {
        fn power(preset: f64, hz: f64) -> f64 {
            let rate = 48000.0;
            let mut f = Formant::new(rate);
            assert!(f.control(80, preset, false));
            (0..48000)
                .map(|i| {
                    let y = f.sample((2.0 * PI * hz * f64::from(i) / rate).sin(), 0.0);
                    if i >= 24000 { y * y } else { 0.0 }
                })
                .sum::<f64>()
                / 24000.0
        }
        assert!(power(0.0, 800.0) > power(2.0, 800.0) * 5.0);
        assert!(power(2.0, 320.0) > power(0.0, 320.0) * 5.0);
    }
}

/// First-order matched complementary crossover. Low is a trapezoidal
/// integrator lowpass; high is input minus low, so their sum reconstructs.
#[derive(Debug, Clone)]
pub(crate) struct Crossover {
    rate: f64,
    cutoff: Ramp,
    effective: f64,
    g: f64,
    state: f64,
}
impl Crossover {
    pub(crate) fn new(rate: f64, cutoff: f64) -> Self {
        let t = (PI * cutoff / rate).tan();
        Self {
            rate,
            cutoff: Ramp::new(cutoff),
            effective: cutoff,
            g: t / (1.0 + t),
            state: 0.0,
        }
    }
    pub(crate) fn control(&mut self, value: f64, live: bool) -> bool {
        if !(5.0..=self.rate * 0.4).contains(&value) {
            return false;
        }
        if live {
            self.cutoff.target(value, self.rate);
        } else {
            self.cutoff.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: f64, cv: f64) -> [f64; 2] {
        let base = self.cutoff.tick();
        let pitch = if cv.is_finite() {
            cv.clamp(-10.0, 10.0)
        } else {
            0.0
        };
        let effective =
            (base * if pitch == 0.0 { 1.0 } else { pitch.exp2() }).clamp(5.0, self.rate * 0.4);
        if self.effective != effective {
            let t = (PI * effective / self.rate).tan();
            self.g = t / (1.0 + t);
            self.effective = effective;
        }
        let x = if input.is_finite() {
            input.clamp(-16.0, 16.0)
        } else {
            0.0
        };
        let v = (x - self.state) * self.g;
        let low = v + self.state;
        self.state = (low + v).clamp(-64.0, 64.0);
        [low, x - low]
    }
}
#[cfg(test)]
mod crossover_tests {
    use super::*;
    #[test]
    fn crossover_recombines_under_modulation_and_matches_bilinear_band_response() {
        let rate = 48000.0;
        for hz in [100.0, 1000.0, 6000.0] {
            let mut c = Crossover::new(rate, 1000.0);
            let mut power = [0.0; 2];
            for i in 0..48000 {
                let x = (2.0 * PI * hz * f64::from(i) / rate).sin();
                let y = c.sample(x, 0.0);
                assert!((y[0] + y[1] - x).abs() < 1e-12);
                if i >= 24000 {
                    for j in 0..2 {
                        power[j] += y[j] * y[j];
                    }
                }
            }
            let r = (PI * hz / rate).tan() / (PI * 1000.0 / rate).tan();
            assert!((power[0] / 24000.0 - 0.5 / (1.0 + r * r)).abs() < 1e-9);
            assert!((power[1] / 24000.0 - 0.5 * r * r / (1.0 + r * r)).abs() < 1e-9);
        }
        let mut c = Crossover::new(8000.0, 1000.0);
        assert!(c.control(3200.0, true));
        for i in 0..1024 {
            let input = if i % 2 == 0 { 16.0 } else { -16.0 };
            let [l, h] = c.sample(input, if i % 3 == 0 { 10.0 } else { -10.0 });
            assert!((l + h - input).abs() < 1e-12);
        }
        assert_eq!(c.cutoff.current(), 3200.0);
        assert!(!c.control(3201.0, false));
        assert!(!c.control(0.0, false));
        assert!(!c.control(f64::NAN, false));
        assert!(c.sample(f64::NAN, f64::NAN).iter().all(|v| v.is_finite()));
    }
}

/// Original cabinet-like stereo coloration: cascaded complementary high/low
/// splits plus a normalized body resonator, without a sampled or copied IR.
#[derive(Debug, Clone)]
struct CabinetChannel {
    low: [Crossover; 2],
    high: [Crossover; 2],
    body: Filter,
}
impl CabinetChannel {
    fn new(rate: f64) -> Self {
        let mut body = Filter::new(rate, FilterMode::Resonator);
        body.set_cutoff(180.0);
        body.set_resonance(2.0);
        Self {
            low: std::array::from_fn(|_| Crossover::new(rate, 80.0)),
            high: std::array::from_fn(|_| Crossover::new(rate, 2800.0)),
            body,
        }
    }
    fn sample(&mut self, mut x: f64, amount: f64) -> f64 {
        for filter in &mut self.low {
            x = filter.sample(x, 0.0)[1];
        }
        for filter in &mut self.high {
            x = filter.sample(x, 0.0)[0];
        }
        let body = self.body.sample(x, 0.0);
        (x + amount * body) / (1.0 + amount)
    }
}
#[derive(Debug, Clone)]
pub(crate) struct Cabinet {
    rate: f64,
    channels: [CabinetChannel; 2],
    amount: Ramp,
    mix: Ramp,
}
impl Cabinet {
    pub(crate) fn new(rate: f64) -> Self {
        Self {
            rate,
            channels: std::array::from_fn(|_| CabinetChannel::new(rate)),
            amount: Ramp::new(0.25),
            mix: Ramp::new(1.0),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            112 if (20.0..=300.0).contains(&value) => {
                for channel in &mut self.channels {
                    for f in &mut channel.low {
                        f.control(value, live);
                    }
                }
                true
            }
            113 if (1000.0..=3200.0).contains(&value) => {
                for channel in &mut self.channels {
                    for f in &mut channel.high {
                        f.control(value, live);
                    }
                }
                true
            }
            114 if (100.0..=800.0).contains(&value) => {
                for channel in &mut self.channels {
                    if live {
                        channel.body.smooth_cutoff(value);
                    } else {
                        channel.body.set_cutoff(value);
                    }
                }
                true
            }
            115..=116 if (0.0..=1.0).contains(&value) => {
                let ramp = if id == 115 {
                    &mut self.amount
                } else {
                    &mut self.mix
                };
                if live {
                    ramp.target(value, self.rate);
                } else {
                    ramp.set_now(value);
                }
                true
            }
            _ => false,
        }
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let dry = input.map(|x| {
            if x.is_finite() {
                x.clamp(-16.0, 16.0)
            } else {
                0.0
            }
        });
        let amount = self.amount.tick();
        let mix = self.mix.tick();
        [0, 1].map(|c| {
            (dry[c] * (1.0 - mix) + self.channels[c].sample(dry[c], amount) * mix)
                .clamp(-16.0, 16.0)
        })
    }
}
#[cfg(test)]
mod cabinet_tests {
    use super::*;
    #[test]
    fn cabinet_stereo_isolation_frequency_coloration_and_dry_mix() {
        let rate = 48000.0;
        let power = |hz: f64| {
            let mut c = Cabinet::new(rate);
            let mut p = 0.0;
            for i in 0..48000 {
                let x = (2.0 * PI * hz * f64::from(i) / rate).sin();
                let [l, r] = c.sample([x, 0.0]);
                assert_eq!(r, 0.0);
                if i >= 24000 {
                    p += l * l;
                }
            }
            p / 24000.0
        };
        assert!(power(500.0) > power(20.0) * 20.0);
        assert!(power(500.0) > power(10000.0) * 20.0);
        let mut c = Cabinet::new(rate);
        for (id, bad) in [
            (112, 19.0),
            (112, 301.0),
            (113, 999.0),
            (114, 801.0),
            (115, 1.1),
            (116, f64::NAN),
            (117, 0.0),
        ] {
            assert!(!c.control(id, bad, false));
        }
        assert!(c.control(112, 120.0, true));
        assert!(c.control(113, 1600.0, true));
        assert!(c.control(114, 400.0, true));
        assert!(c.control(115, 1.0, true));
        assert!(c.control(116, 0.0, true));
        for _ in 0..240 {
            c.sample([0.8, -0.3]);
        }
        assert_eq!(c.sample([0.25, -0.5]), [0.25, -0.5]);
    }
}

/// One shared coefficient set, independent channel state, complementary
/// normalized band and notch outputs from the same TPT state.
#[derive(Debug, Clone)]
pub(crate) struct StereoBandNotch {
    states: [MorphStage; 2],
    rate: f64,
    frequency: Ramp,
    q: Ramp,
    response: Ramp,
    mix: Ramp,
    effective_hz: f64,
    effective_q: f64,
    coefficients: [f64; 4],
}
impl StereoBandNotch {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            states: [MorphStage::default(); 2],
            rate: f64::from(rate),
            frequency: Ramp::new(1000.),
            q: Ramp::new(1.),
            response: Ramp::new(0.),
            mix: Ramp::new(1.),
            effective_hz: 0.,
            effective_q: 0.,
            coefficients: [0.; 4],
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            546 if (20. ..=16000.).contains(&value) => &mut self.frequency,
            547 if (0.5..=8.).contains(&value) => &mut self.q,
            548 if (0. ..=1.).contains(&value) => &mut self.response,
            549 if (0. ..=1.).contains(&value) => &mut self.mix,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], cv: f64) -> [f64; 2] {
        let base = self.frequency.tick();
        let hz = (if cv == 0. {
            base
        } else {
            base * cv.clamp(-10., 10.).exp2()
        })
        .clamp(5., self.rate * 0.45);
        let q = self.q.tick();
        if hz != self.effective_hz || q != self.effective_q {
            self.effective_hz = hz;
            self.effective_q = q;
            let g = (PI * hz / self.rate).tan();
            let k = 1. / q;
            let a1 = 1. / (1. + g * (g + k));
            let a2 = g * a1;
            self.coefficients = [a1, a2, g * a2, k];
        }
        let [a1, a2, a3, k] = self.coefficients;
        let response = self.response.tick();
        let mix = self.mix.tick();
        std::array::from_fn(|i| {
            let x = input[i].clamp(-16., 16.);
            let band = self.states[i].normalized_band(x, [a1, a2, a3, k]);
            let wet = band * (1. - response) + (x - band) * response;
            if mix == 0. {
                x
            } else {
                (x * (1. - mix) + wet * mix).clamp(-16., 16.)
            }
        })
    }
}
#[cfg(test)]
mod stereo_band_notch_tests {
    use super::*;
    #[test]
    fn normalized_band_and_notch_match_independent_filters_and_complement() {
        for rate in [8000, 48000, 96000, 384000] {
            for response in [0., 0.3, 0.5, 1.] {
                let mut s = StereoBandNotch::new(rate);
                for (id, v) in [(546, 1000.), (547, 2.), (548, response)] {
                    assert!(s.control(id, v, false));
                }
                let mut band = Filter::new(f64::from(rate), FilterMode::Resonator);
                let mut notch = Filter::new(f64::from(rate), FilterMode::Notch);
                for f in [&mut band, &mut notch] {
                    assert!(f.set_cutoff(1000.));
                    assert!(f.set_resonance(2.));
                }
                for i in 0..4096 {
                    let x = if i == 0 {
                        0.25
                    } else {
                        (f64::from(i) * 0.017).sin() * 0.1
                    };
                    let b = band.sample(x, 0.);
                    let n = notch.sample(x, 0.);
                    let y = s.sample([x, 0.], 0.);
                    assert!((y[0] - (b * (1. - response) + n * response)).abs() < 1e-12);
                    assert_eq!(y[1], 0.);
                    if response == 0.5 {
                        assert!((y[0] - x * 0.5).abs() < 1e-12);
                    }
                }
            }
            let mut s = StereoBandNotch::new(rate);
            assert!(s.control(546, 16000., false));
            s.sample([0.1, -0.1], 10.);
            assert_eq!(s.effective_hz, f64::from(rate) * 0.45);
            assert!(s.control(549, 0., true));
            for _ in 0..rate / 200 {
                s.sample([0.25, -0.125], 0.);
            }
            assert_eq!(s.sample([0.25, -0.125], 0.), [0.25, -0.125]);
            for (id, v) in [(546, 19.), (547, 8.1), (548, -0.1), (549, 1.1), (999, 0.)] {
                assert!(!s.control(id, v, false));
                assert!(!s.control(id, f64::NAN, true));
            }
        }
    }
}

/// Parallel unity-normalized band response adds a signed peak delta to the
/// original signal. Gain is precisely the requested dB value at center.
#[derive(Debug, Clone)]
pub(crate) struct StereoPeakingEq {
    states: [MorphStage; 2],
    rate: f64,
    frequency: Ramp,
    q: Ramp,
    gain: Ramp,
    mix: Ramp,
    effective_hz: f64,
    effective_q: f64,
    effective_gain: f64,
    delta: f64,
    coefficients: [f64; 4],
}
impl StereoPeakingEq {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            states: [MorphStage::default(); 2],
            rate: f64::from(rate),
            frequency: Ramp::new(1000.),
            q: Ramp::new(1.),
            gain: Ramp::new(0.),
            mix: Ramp::new(1.),
            effective_hz: 0.,
            effective_q: 0.,
            effective_gain: 0.,
            delta: 0.,
            coefficients: [0.; 4],
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            550 if (20. ..=16000.).contains(&value) => &mut self.frequency,
            551 if (0.5..=8.).contains(&value) => &mut self.q,
            552 if (-18. ..=18.).contains(&value) => &mut self.gain,
            553 if (0. ..=1.).contains(&value) => &mut self.mix,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], cv: f64) -> [f64; 2] {
        let base = self.frequency.tick();
        let hz = (if cv == 0. {
            base
        } else {
            base * cv.clamp(-10., 10.).exp2()
        })
        .clamp(5., self.rate * 0.45);
        let q = self.q.tick();
        let gain = self.gain.tick();
        let mix = self.mix.tick();
        if hz != self.effective_hz || q != self.effective_q {
            self.effective_hz = hz;
            self.effective_q = q;
            let g = (PI * hz / self.rate).tan();
            let k = 1. / q;
            let a1 = 1. / (1. + g * (g + k));
            let a2 = g * a1;
            self.coefficients = [a1, a2, g * a2, k];
        }
        if gain != self.effective_gain {
            self.effective_gain = gain;
            self.delta = 10_f64.powf(gain / 20.) - 1.;
        }
        std::array::from_fn(|i| {
            let x = input[i].clamp(-16., 16.);
            let band = self.states[i].normalized_band(x, self.coefficients);
            if mix == 0. || self.delta == 0. {
                x
            } else {
                (x + band * self.delta * mix).clamp(-16., 16.)
            }
        })
    }
}
#[cfg(test)]
mod stereo_peaking_tests {
    use super::*;
    #[test]
    fn signed_peak_matches_normalized_band_reference_and_neutral() {
        for rate in [8000, 48000, 96000, 384000] {
            for gain in [-18., -6., 0., 6., 18.] {
                let mut s = StereoPeakingEq::new(rate);
                for (id, v) in [(550, 1000.), (551, 2.), (552, gain), (553, 0.75)] {
                    assert!(s.control(id, v, false));
                }
                let mut band = Filter::new(f64::from(rate), FilterMode::Resonator);
                assert!(band.set_cutoff(1000.));
                assert!(band.set_resonance(2.));
                let delta = 10_f64.powf(gain / 20.) - 1.;
                for i in 0..2048 {
                    let x = if i == 0 {
                        0.125
                    } else {
                        (f64::from(i) * 0.04).sin() * 0.05
                    };
                    let b = band.sample(x, 0.);
                    let y = s.sample([x, 0.], 0.);
                    assert!((y[0] - (x + 0.75 * delta * b)).abs() < 1e-12);
                    assert_eq!(y[1], 0.);
                }
                assert!(s.control(552, 0., true));
                for _ in 0..rate / 200 {
                    s.sample([0.25, -0.125], 0.);
                }
                assert_eq!(s.sample([0.25, -0.125], 0.), [0.25, -0.125]);
                for (id, v) in [(550, 19.), (551, 8.1), (552, -18.1), (553, 1.1), (999, 0.)] {
                    assert!(!s.control(id, v, false));
                    assert!(!s.control(id, f64::NAN, true));
                }
            }
        }
    }
}

/// Cascaded complementary one-pole low and high shelves with independent
/// corners. Corners may overlap or cross; cascade order is always low then high.
#[derive(Debug, Clone)]
pub(crate) struct StereoDualShelf {
    states: [[f64; 2]; 2],
    rate: f64,
    frequencies: [Ramp; 2],
    gains: [Ramp; 2],
    mix: Ramp,
    hz: [f64; 2],
    gain_db: [f64; 2],
    poles: [f64; 2],
    deltas: [f64; 2],
}
impl StereoDualShelf {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            states: [[0.; 2]; 2],
            rate: f64::from(rate),
            frequencies: [Ramp::new(250.), Ramp::new(4000.)],
            gains: [Ramp::new(0.); 2],
            mix: Ramp::new(1.),
            hz: [0.; 2],
            gain_db: [0.; 2],
            poles: [0.; 2],
            deltas: [0.; 2],
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            554..=555 if (20. ..=16000.).contains(&value) => {
                &mut self.frequencies[(id - 554) as usize]
            }
            556..=557 if (-18. ..=18.).contains(&value) => &mut self.gains[(id - 556) as usize],
            558 if (0. ..=1.).contains(&value) => &mut self.mix,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    fn low(input: f64, state: &mut f64, pole: f64) -> f64 {
        let v = (input - *state) * pole;
        let y = *state + v;
        *state = (y + v).clamp(-256., 256.);
        y
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], cv: f64) -> [f64; 2] {
        let ratio = if cv == 0. {
            1.
        } else {
            cv.clamp(-10., 10.).exp2()
        };
        let mix = self.mix.tick();
        for j in 0..2 {
            let hz = (self.frequencies[j].tick() * ratio).clamp(5., self.rate * 0.45);
            let gain = self.gains[j].tick();
            if hz != self.hz[j] {
                self.hz[j] = hz;
                let g = (PI * hz / self.rate).tan();
                self.poles[j] = g / (1. + g);
            }
            if gain != self.gain_db[j] {
                self.gain_db[j] = gain;
                self.deltas[j] = 10_f64.powf(gain / 20.) - 1.;
            }
        }
        std::array::from_fn(|i| {
            let x = input[i].clamp(-16., 16.);
            let low = Self::low(x, &mut self.states[i][0], self.poles[0]);
            let first = x + low * self.deltas[0];
            let high = first - Self::low(first, &mut self.states[i][1], self.poles[1]);
            let wet = first + high * self.deltas[1];
            if mix == 0. || self.deltas == [0.; 2] {
                x
            } else {
                (x + (wet - x) * mix).clamp(-16., 16.)
            }
        })
    }
}
#[cfg(test)]
mod stereo_dual_shelf_tests {
    use super::*;
    #[test]
    fn independent_dc_nyquist_shelves_and_exact_neutral() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut s = StereoDualShelf::new(rate);
            for (id, v) in [(554, 250.), (555, 2000.), (556, 12.), (557, -6.)] {
                assert!(s.control(id, v, false));
            }
            let g_low = 10_f64.powf(12. / 20.);
            let g_high = 10_f64.powf(-6. / 20.);
            for _ in 0..rate / 4 {
                s.sample([0.05, 0.], 0.);
            }
            let dc = s.sample([0.05, 0.], 0.);
            assert!((dc[0] - 0.05 * g_low).abs() < 1e-10);
            assert_eq!(dc[1], 0.);
            for i in 0..rate / 4 {
                s.sample([0., if i % 2 == 0 { 0.05 } else { -0.05 }], 0.);
            }
            let ny = s.sample([0., 0.05], 0.);
            assert!((ny[1] - 0.05 * g_high).abs() < 1e-10);
            assert!(ny[0].abs() < 1e-10);
            assert!(s.control(556, 0., true));
            assert!(s.control(557, 0., true));
            for _ in 0..rate / 200 {
                s.sample([0.25, -0.125], 0.);
            }
            assert_eq!(s.sample([0.25, -0.125], 0.), [0.25, -0.125]);
            assert!(s.control(554, 16000., false));
            s.sample([0., 0.], 10.);
            assert_eq!(s.hz[0], f64::from(rate) * 0.45);
            for (id, v) in [
                (554, 19.),
                (555, 16001.),
                (556, -18.1),
                (557, 18.1),
                (558, 1.1),
                (999, 0.),
            ] {
                assert!(!s.control(id, v, false));
                assert!(!s.control(id, f64::NAN, true));
            }
        }
    }
}

/// Complementary one-pole side crossover, preserving the original mid.
/// Independent low and high side gains permit e.g. centered bass and wider highs.
#[derive(Debug, Clone)]
pub(crate) struct FrequencyWidth {
    rate: f64,
    state: f64,
    cutoff: Ramp,
    low: Ramp,
    high: Ramp,
    mix: Ramp,
    hz: f64,
    pole: f64,
}
impl FrequencyWidth {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            rate: f64::from(rate),
            state: 0.,
            cutoff: Ramp::new(250.),
            low: Ramp::new(1.),
            high: Ramp::new(1.),
            mix: Ramp::new(1.),
            hz: 0.,
            pole: 0.,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            568 if (20. ..=16000.).contains(&value) => &mut self.cutoff,
            569 if (0. ..=2.).contains(&value) => &mut self.low,
            570 if (0. ..=2.).contains(&value) => &mut self.high,
            571 if (0. ..=1.).contains(&value) => &mut self.mix,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], cv: f64) -> [f64; 2] {
        let dry = input.map(|v| v.clamp(-16., 16.));
        let base = self.cutoff.tick();
        let hz = (if cv == 0. {
            base
        } else {
            base * cv.clamp(-10., 10.).exp2()
        })
        .clamp(5., self.rate * 0.45);
        if hz != self.hz {
            self.hz = hz;
            let g = (PI * hz / self.rate).tan();
            self.pole = g / (1. + g);
        }
        let low_gain = self.low.tick();
        let high_gain = self.high.tick();
        let mix = self.mix.tick();
        let mid = (dry[0] + dry[1]) * 0.5;
        let side = (dry[0] - dry[1]) * 0.5;
        let v = (side - self.state) * self.pole;
        let low = self.state + v;
        self.state = (low + v).clamp(-64., 64.);
        let high = side - low;
        let width = side + (low * (low_gain - 1.) + high * (high_gain - 1.)) * mix;
        if mix == 0. || (low_gain == 1. && high_gain == 1.) {
            dry
        } else {
            [
                (mid + width).clamp(-16., 16.),
                (mid - width).clamp(-16., 16.),
            ]
        }
    }
}
#[cfg(test)]
mod frequency_width_tests {
    use super::*;
    #[test]
    fn low_side_center_high_side_expansion_and_mid_neutral() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut w = FrequencyWidth::new(rate);
            assert!(w.control(569, 0., false));
            assert!(w.control(570, 1.5, false));
            for _ in 0..rate / 4 {
                w.sample([0.2, -0.2], 0.);
            }
            let dc = w.sample([0.2, -0.2], 0.);
            assert!(dc[0].abs() < 1e-10);
            assert_eq!(dc[1], -dc[0]);
            for i in 0..rate / 4 {
                let x = if i % 2 == 0 { 0.2 } else { -0.2 };
                w.sample([x, -x], 0.);
            }
            let ny = w.sample([0.2, -0.2], 0.);
            assert!((ny[0] - 0.3).abs() < 1e-10);
            assert_eq!(ny[1], -ny[0]);
            assert!(w.control(569, 1., true));
            assert!(w.control(570, 1., true));
            for _ in 0..rate / 200 {
                w.sample([0.25, -0.125], 0.);
            }
            assert_eq!(w.sample([0.25, -0.125], 0.), [0.25, -0.125]);
            let mut common = FrequencyWidth::new(rate);
            assert!(common.control(569, 0., false));
            assert!(common.control(570, 2., false));
            for _ in 0..128 {
                assert_eq!(common.sample([0.3, 0.3], 0.), [0.3, 0.3]);
            }
            assert!(w.control(568, 16000., false));
            w.sample([0., 0.], 10.);
            assert_eq!(w.hz, f64::from(rate) * 0.45);
            for (id, v) in [(568, 19.), (569, -0.1), (570, 2.1), (571, 1.1), (999, 0.)] {
                assert!(!w.control(id, v, false));
                assert!(!w.control(id, f64::NAN, true));
            }
        }
    }
}
