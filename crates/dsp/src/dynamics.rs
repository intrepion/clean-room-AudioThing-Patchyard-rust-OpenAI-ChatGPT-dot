//! Bounded time-domain dynamics with explicit sidechain routing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressorSettings {
    pub threshold: f64,
    pub ratio: f64,
    pub attack: f64,
    pub release: f64,
    pub makeup: f64,
}
impl Default for CompressorSettings {
    fn default() -> Self {
        Self {
            threshold: 0.5,
            ratio: 4.0,
            attack: 0.01,
            release: 0.1,
            makeup: 1.0,
        }
    }
}
fn coefficient(seconds: f64, rate: f64) -> f64 {
    if seconds == 0.0 {
        1.0
    } else {
        -(-1.0 / (seconds * rate)).exp_m1()
    }
}
#[derive(Debug, Clone)]
pub(crate) struct Compressor {
    settings: CompressorSettings,
    attack: f64,
    release: f64,
    envelope: f64,
    rate: f64,
}
impl Compressor {
    pub(crate) fn new(rate: u32) -> Self {
        let mut s = Self {
            settings: CompressorSettings::default(),
            attack: 0.0,
            release: 0.0,
            envelope: 0.0,
            rate: f64::from(rate),
        };
        s.configure(s.settings);
        s
    }
    pub(crate) fn configure(&mut self, s: CompressorSettings) -> bool {
        if !s.threshold.is_finite()
            || !(0.001..=1.0).contains(&s.threshold)
            || !s.ratio.is_finite()
            || !(1.0..=20.0).contains(&s.ratio)
            || ![s.attack, s.release]
                .into_iter()
                .all(|v| v.is_finite() && (0.0..=2.0).contains(&v))
            || !s.makeup.is_finite()
            || !(0.0..=4.0).contains(&s.makeup)
        {
            return false;
        }
        self.settings = s;
        self.attack = coefficient(s.attack, self.rate);
        self.release = coefficient(s.release, self.rate);
        true
    }
    fn gain(&mut self, sidechain: f64) -> f64 {
        let detector = sidechain.abs().min(16.0);
        let alpha = if detector > self.envelope {
            self.attack
        } else {
            self.release
        };
        self.envelope += (detector - self.envelope) * alpha;
        if self.envelope > self.settings.threshold {
            (self.envelope / self.settings.threshold).powf(1.0 / self.settings.ratio - 1.0)
        } else {
            1.0
        }
    }
    pub(crate) fn sample(&mut self, input: f64, sidechain: f64) -> f64 {
        let gain = self.gain(sidechain);
        (input.clamp(-16.0, 16.0) * gain * self.settings.makeup).clamp(-16.0, 16.0)
    }
}
/// Linked stereo dynamics; one detector and gain calculation per stereo frame.
#[derive(Debug, Clone)]
pub(crate) struct StereoCompressor {
    compressor: Compressor,
    external: bool,
}
impl StereoCompressor {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            compressor: Compressor::new(rate),
            external: false,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        if live {
            return false;
        }
        let mut settings = self.compressor.settings;
        match id {
            171 => settings.threshold = value,
            172 => settings.ratio = value,
            173 => settings.attack = value,
            174 => settings.release = value,
            175 => settings.makeup = value,
            176 if value == 0.0 || value == 1.0 => {
                self.external = value == 1.0;
                return true;
            }
            _ => return false,
        }
        self.compressor.configure(settings)
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], sidechain: f64) -> [f64; 2] {
        let peak = if self.external {
            sidechain.abs()
        } else {
            input[0].abs().max(input[1].abs())
        };
        let gain = self.compressor.gain(peak) * self.compressor.settings.makeup;
        input.map(|x| (x.clamp(-16., 16.) * gain).clamp(-16., 16.))
    }
}
/// Downward expansion using a linked peak detector, soft-knee gain in dB,
/// and one gain envelope for both stereo channels. No lookahead or allocation.
#[derive(Debug, Clone)]
pub(crate) struct StereoExpander {
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
    range_db: f64,
    open: f64,
    close: f64,
    gain_db: f64,
    rate: f64,
    external: bool,
}
impl StereoExpander {
    pub(crate) fn new(rate: u32) -> Self {
        let rate = f64::from(rate);
        Self {
            threshold_db: -30.,
            ratio: 2.,
            knee_db: 6.,
            range_db: 60.,
            open: coefficient(0.01, rate),
            close: coefficient(0.1, rate),
            gain_db: 0.,
            rate,
            external: false,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            354 if (-80. ..=0.).contains(&value) => self.threshold_db = value,
            355 if (1. ..=20.).contains(&value) => self.ratio = value,
            356 if (0. ..=24.).contains(&value) => self.knee_db = value,
            357 if (0. ..=2.).contains(&value) => self.open = coefficient(value, self.rate),
            358 if (0. ..=2.).contains(&value) => self.close = coefficient(value, self.rate),
            359 if (0. ..=80.).contains(&value) => self.range_db = value,
            360 if value == 0. || value == 1. => self.external = value == 1.,
            _ => return false,
        }
        true
    }
    fn target_db(&self, peak: f64) -> f64 {
        // Finite floor far below the lowest allowed knee and attenuation limit.
        let x = 20. * peak.clamp(1e-12, 16.).log10() - self.threshold_db;
        let half = self.knee_db * 0.5;
        let below = if x >= half {
            0.
        } else if x <= -half {
            x
        } else {
            // Quadratic interpolation matches both endpoint values and slopes.
            -(x - half).powi(2) / (2. * self.knee_db)
        };
        ((self.ratio - 1.) * below).clamp(-self.range_db, 0.)
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], sidechain: f64) -> [f64; 2] {
        let detector = if self.external {
            sidechain.abs()
        } else {
            input[0].abs().max(input[1].abs())
        };
        let target = self.target_db(detector);
        let alpha = if target > self.gain_db {
            self.open
        } else {
            self.close
        };
        self.gain_db = (self.gain_db + (target - self.gain_db) * alpha).clamp(-self.range_db, 0.);
        let gain = 10_f64.powf(self.gain_db / 20.);
        input.map(|v| v.clamp(-16., 16.) * gain)
    }
}

/// Envelope-controlled, constant-peak normalized stereo resonator band.
#[derive(Debug, Clone)]
pub(crate) struct DynamicEq {
    band: [crate::filter::Filter; 2],
    rate: f64,
    threshold_db: f64,
    span_db: f64,
    maximum_db: f64,
    attack: f64,
    release: f64,
    activation: f64,
}
impl DynamicEq {
    pub(crate) fn new(rate: u32) -> Self {
        let rate = f64::from(rate);
        let mut band = std::array::from_fn(|_| {
            crate::filter::Filter::new(rate, crate::filter::FilterMode::Resonator)
        });
        for f in &mut band {
            let _ = f.set_resonance(2.);
        }
        Self {
            band,
            rate,
            threshold_db: -24.,
            span_db: 12.,
            maximum_db: -6.,
            attack: coefficient(0.01, rate),
            release: coefficient(0.1, rate),
            activation: 0.,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            367 if (20. ..=16000.).contains(&value) => {
                for f in &mut self.band {
                    let _ = f.set_cutoff(value.min(0.45 * self.rate));
                }
            }
            368 if (0.5..=12.).contains(&value) => {
                for f in &mut self.band {
                    let _ = f.set_resonance(value);
                }
            }
            369 if (-80. ..=0.).contains(&value) => self.threshold_db = value,
            370 if (1. ..=48.).contains(&value) => self.span_db = value,
            371 if (-18. ..=18.).contains(&value) => self.maximum_db = value,
            372 if (0. ..=2.).contains(&value) => self.attack = coefficient(value, self.rate),
            373 if (0. ..=2.).contains(&value) => self.release = coefficient(value, self.rate),
            _ => return false,
        }
        true
    }
    fn modulation(&mut self, peak: f64) -> f64 {
        let level = 20. * peak.max(1e-12).log10();
        let target = ((level - self.threshold_db) / self.span_db).clamp(0., 1.);
        let coefficient = if target > self.activation {
            self.attack
        } else {
            self.release
        };
        self.activation =
            (self.activation + (target - self.activation) * coefficient).clamp(0., 1.);
        10_f64.powf(self.maximum_db * self.activation / 20.) - 1.
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let dry = input.map(|v| v.clamp(-16., 16.));
        let band = [
            self.band[0].sample(dry[0], 0.),
            self.band[1].sample(dry[1], 0.),
        ];
        let change = self.modulation(band[0].abs().max(band[1].abs()));
        std::array::from_fn(|i| (dry[i] + band[i] * change).clamp(-16., 16.))
    }
}

#[cfg(test)]
mod dynamic_eq_tests {
    use super::*;
    #[test]
    fn envelope_has_rate_scaled_independent_attack_release_and_signed_depth() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut e = DynamicEq::new(rate);
            for (id, v) in [
                (369, -40.),
                (370, 20.),
                (371, 12.),
                (372, 0.01),
                (373, 0.02),
            ] {
                assert!(e.control(id, v));
            }
            assert_eq!(e.modulation(0.), 0.);
            for _ in 0..rate / 100 {
                e.modulation(1.);
            }
            let rise = 1. - (-1_f64).exp();
            assert!((e.activation - rise).abs() < 1e-10);
            for _ in 0..rate / 50 {
                e.modulation(0.);
            }
            assert!((e.activation - rise * (-1_f64).exp()).abs() < 1e-10);
            assert!(e.control(372, 0.));
            assert!(e.control(373, 0.));
            let half = e.modulation(10_f64.powf(-30. / 20.));
            assert!((half - (10_f64.powf(6. / 20.) - 1.)).abs() < 1e-12);
            assert!(e.control(371, -12.));
            assert!((e.modulation(1.) - (10_f64.powf(-12. / 20.) - 1.)).abs() < 1e-12);
            for (id, v) in [
                (367, 19.),
                (368, 13.),
                (369, 1.),
                (370, 0.),
                (371, 19.),
                (372, -1.),
                (373, 3.),
                (999, 0.),
            ] {
                assert!(!e.control(id, v));
                assert!(!e.control(id, f64::NAN));
            }
        }
    }
    #[test]
    fn centered_tone_boost_and_cut_off_band_unity_and_stereo_linkage() {
        let rate = 48000;
        for depth in [-12., 12.] {
            let mut e = DynamicEq::new(rate);
            for (id, v) in [
                (367, 1000.),
                (368, 4.),
                (369, -60.),
                (370, 6.),
                (371, depth),
                (372, 0.),
                (373, 0.),
            ] {
                assert!(e.control(id, v));
            }
            let mut sum_in = 0.;
            let mut sum_out = 0.;
            // Quadrature inputs keep the detector well above the transition.
            for i in 0..4800 {
                let phase = std::f64::consts::TAU * 1000. * f64::from(i) / f64::from(rate);
                let x = [0.2 * phase.sin(), 0.2 * phase.cos()];
                let y = e.sample(x);
                if i > 2400 {
                    sum_in += x[0] * x[0] + x[1] * x[1];
                    sum_out += y[0] * y[0] + y[1] * y[1];
                }
            }
            assert!((10. * (sum_out / sum_in).log10() - depth).abs() < 1e-6);
            let mut e = DynamicEq::new(rate);
            for (id, v) in [
                (367, 1000.),
                (368, 4.),
                (369, -60.),
                (370, 6.),
                (371, depth),
                (372, 0.),
                (373, 0.),
            ] {
                assert!(e.control(id, v));
            }
            let mut sum_in = 0.;
            let mut sum_out = 0.;
            for i in 0..48000 {
                let x = 0.2 * (std::f64::consts::TAU * 20. * f64::from(i) / f64::from(rate)).sin();
                let y = e.sample([x, -0.5 * x]);
                assert!((y[1] + 0.5 * y[0]).abs() < 1e-12);
                if i > 24000 {
                    sum_in += x * x;
                    sum_out += y[0] * y[0];
                }
            }
            assert!((10. * (sum_out / sum_in).log10()).abs() < 0.1);
            assert!(e.control(367, 16000.));
            assert!(e.control(371, 0.));
            assert_eq!(e.sample([0.1, -0.3]), [0.1, -0.3]);
        }
    }
}

/// Split-band stereo de-esser: high-pass extraction, common peak detector,
/// and subtraction of the attenuated band from each independent dry channel.
#[derive(Debug, Clone)]
pub(crate) struct StereoDeEsser {
    high: [crate::filter::Filter; 2],
    rate: f64,
    threshold_db: f64,
    ratio: f64,
    cap_db: f64,
    attack: f64,
    release: f64,
    attenuation_db: f64,
}
impl StereoDeEsser {
    pub(crate) fn new(rate: u32) -> Self {
        let rate = f64::from(rate);
        let mut high = std::array::from_fn(|_| {
            crate::filter::Filter::new(rate, crate::filter::FilterMode::High)
        });
        for filter in &mut high {
            let _ = filter.set_cutoff(6000_f64.min(0.45 * rate));
        }
        Self {
            high,
            rate,
            threshold_db: -24.,
            ratio: 4.,
            cap_db: 12.,
            attack: coefficient(0.002, rate),
            release: coefficient(0.05, rate),
            attenuation_db: 0.,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            361 if (500. ..=12000.).contains(&value) => {
                for filter in &mut self.high {
                    let _ = filter.set_cutoff(value.min(0.45 * self.rate));
                }
            }
            362 if (-80. ..=0.).contains(&value) => self.threshold_db = value,
            363 if (1. ..=20.).contains(&value) => self.ratio = value,
            364 if (0. ..=2.).contains(&value) => self.attack = coefficient(value, self.rate),
            365 if (0. ..=2.).contains(&value) => self.release = coefficient(value, self.rate),
            366 if (0. ..=36.).contains(&value) => self.cap_db = value,
            _ => return false,
        }
        true
    }
    pub(crate) fn reduction_db(&self) -> f64 {
        self.attenuation_db
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let input = input.map(|v| v.clamp(-16., 16.));
        let band = [
            self.high[0].sample(input[0], 0.),
            self.high[1].sample(input[1], 0.),
        ];
        let level = 20. * band[0].abs().max(band[1].abs()).max(1e-12).log10();
        let target = ((level - self.threshold_db) * (1. - 1. / self.ratio)).clamp(0., self.cap_db);
        let alpha = if target > self.attenuation_db {
            self.attack
        } else {
            self.release
        };
        self.attenuation_db =
            (self.attenuation_db + (target - self.attenuation_db) * alpha).clamp(0., self.cap_db);
        let removal = 1. - 10_f64.powf(-self.attenuation_db / 20.);
        std::array::from_fn(|i| (input[i] - band[i] * removal).clamp(-16., 16.))
    }
}
#[cfg(test)]
mod deesser_tests {
    use super::*;
    #[test]
    fn deesser_keeps_low_band_and_independent_stereo_with_linked_attenuation() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut e = StereoDeEsser::new(rate);
            for (id, v) in [
                (361, 1000.),
                (362, -30.),
                (363, 4.),
                (364, 0.),
                (365, 0.),
                (366, 12.),
            ] {
                assert!(e.control(id, v));
            }
            let mut reference = e.clone();
            let mut low_in = 0.;
            let mut low_out = 0.;
            let mut high_in = 0.;
            let mut high_out = 0.;
            for i in 0..rate / 5 {
                let t = f64::from(i) / f64::from(rate);
                let low = 0.5 * (std::f64::consts::TAU * 40. * t).sin();
                let high = 0.5 * (std::f64::consts::TAU * 3000. * t).sin();
                let y = e.sample([low, -low * 0.5]);
                let z = reference.sample([high, -high * 0.5]);
                assert!((y[0] * 0.5 + y[1]).abs() < 1e-12 && (z[0] * 0.5 + z[1]).abs() < 1e-12);
                if i > rate / 10 {
                    low_in += low * low;
                    low_out += y[0] * y[0];
                    high_in += high * high;
                    high_out += z[0] * z[0];
                }
                assert!((0. ..=12.).contains(&reference.reduction_db()));
            }
            assert!(low_out / low_in > 0.98);
            assert!(high_out / high_in < 0.6);
            assert!(e.reduction_db() < 0.1);
            assert!(e.control(363, 1.));
            assert_eq!(e.sample([0.4, -0.1]), [0.4, -0.1]);
            assert_eq!(e.reduction_db(), 0.);
            for (id, v) in [
                (361, 12001.),
                (362, -81.),
                (363, 0.),
                (364, -1.),
                (365, 3.),
                (366, 37.),
                (999, 1.),
            ] {
                assert!(!e.control(id, v));
                assert!(!e.control(id, f64::NAN));
            }
            assert!(e.control(361, 12000.));
            assert!(e.sample([16., -16.]).iter().all(|x| x.is_finite()));
        }
    }
}

#[cfg(test)]
mod expander_tests {
    use super::*;
    #[test]
    fn static_soft_knee_and_linked_sidechain() {
        let mut e = StereoExpander::new(48000);
        for (id, v) in [
            (354, -20.),
            (355, 2.),
            (356, 0.),
            (357, 0.),
            (358, 0.),
            (359, 40.),
        ] {
            assert!(e.control(id, v));
        }
        let y = e.sample([0.01, -0.005], 1.);
        assert!((y[0] - 0.001).abs() < 1e-12);
        assert!((y[1] + 0.0005).abs() < 1e-12);
        assert_eq!(e.sample([0.2, -0.1], 0.), [0.2, -0.1]);
        assert!(e.control(360, 1.));
        assert_eq!(e.sample([0.01, -0.005], 1.), [0.01, -0.005]);
        let y = e.sample([0.2, -0.1], 0.);
        assert!((y[0] - 0.002).abs() < 1e-12);
        assert!((y[1] + 0.001).abs() < 1e-12);
        assert!(e.control(356, 12.));
        for (offset, expected) in [(-6., -6.), (0., -1.5), (6., 0.)] {
            let detector = 10_f64.powf((-20. + offset) / 20.);
            assert!((e.target_db(detector) - expected).abs() < 1e-12);
        }
        let mut previous = -40.;
        for db in -100..=20 {
            let v = e.target_db(10_f64.powf(f64::from(db) / 20.));
            assert!(v >= previous - 1e-12 && v <= 0.);
            previous = v;
        }
        for (id, v) in [
            (354, -81.),
            (355, 0.),
            (356, 25.),
            (357, -1.),
            (358, 3.),
            (359, 81.),
            (360, 0.5),
            (999, 1.),
        ] {
            assert!(!e.control(id, v));
            assert!(!e.control(id, f64::NAN));
        }
        assert!(e.control(355, 1.));
        assert_eq!(e.sample([0.3, -0.1], 0.), [0.3, -0.1]);
    }
    #[test]
    fn gain_envelope_has_distinct_rate_scaled_open_and_close() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut e = StereoExpander::new(rate);
            for (id, v) in [
                (354, -20.),
                (355, 2.),
                (356, 0.),
                (357, 0.01),
                (358, 0.02),
                (359, 40.),
                (360, 1.),
            ] {
                assert!(e.control(id, v));
            }
            for _ in 0..rate / 50 {
                e.sample([1., -0.5], 0.);
            }
            let closed = -40. * (1. - (-1_f64).exp());
            assert!((e.gain_db - closed).abs() < 1e-10);
            for _ in 0..rate / 100 {
                let [l, r] = e.sample([1., -0.5], 1.);
                assert_eq!(r, -l * 0.5);
                assert!((0. ..=1.).contains(&l));
            }
            assert!((e.gain_db - closed * (-1_f64).exp()).abs() < 1e-10);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn static_ratio_and_sidechain_curve() {
        let mut c = Compressor::new(48000);
        assert!(c.configure(CompressorSettings {
            threshold: 0.25,
            ratio: 2.0,
            attack: 0.0,
            release: 0.0,
            makeup: 1.0
        }));
        assert_eq!(c.sample(0.2, 0.2), 0.2);
        assert_eq!(c.sample(1.0, 1.0), 0.5);
        assert_eq!(c.sample(-0.4, 1.0), -0.2);
        assert!(!c.configure(CompressorSettings {
            ratio: 0.0,
            ..CompressorSettings::default()
        }));
        assert_eq!(c.sample(1.0, 1.0), 0.5);
    }
    #[test]
    fn linked_stereo_gain_preserves_pan_and_sidechain_is_opt_in() {
        let mut c = StereoCompressor::new(48000);
        for (id, value) in [(171, 0.25), (172, 2.), (173, 0.), (174, 0.), (175, 1.)] {
            assert!(c.control(id, value, false));
        }
        assert_eq!(c.sample([1., -0.25], 0.), [0.5, -0.125]);
        assert_eq!(c.sample([0.125, -0.25], 16.), [0.125, -0.25]);
        assert!(c.control(176, 1., false));
        assert_eq!(c.sample([0.125, -0.25], 1.), [0.0625, -0.125]);
        assert_eq!(c.sample([1., -0.25], 0.), [1., -0.25]);
        assert!(!c.control(176, 0.5, false));
        assert!(!c.control(172, 0., false));
        assert!(!c.control(175, 2., true));
        assert_eq!(c.sample([0.125, -0.25], 1.), [0.0625, -0.125]);
    }

    #[test]
    fn time_constants_and_recovery() {
        let mut c = Compressor::new(8000);
        c.configure(CompressorSettings {
            threshold: 0.25,
            ratio: 4.0,
            attack: 0.01,
            release: 0.02,
            makeup: 1.0,
        });
        for _ in 0..80 {
            c.sample(1.0, 1.0);
        }
        let peak = 1.0 - (-1.0_f64).exp();
        assert!((c.envelope - peak).abs() < 1e-12);
        for _ in 0..160 {
            c.sample(1.0, 0.0);
        }
        assert!((c.envelope - peak * (-1.0_f64).exp()).abs() < 1e-12);
        assert_eq!(c.sample(0.2, 0.0), 0.2);
    }
}

use crate::delay::DelayLine;
use std::collections::VecDeque;
pub(crate) const LOOKAHEAD_SECONDS: f64 = 0.005;
pub(crate) fn lookahead_frames(rate: u32) -> u64 {
    (f64::from(rate) * LOOKAHEAD_SECONDS).round() as u64
}
#[derive(Debug, Clone)]
pub(crate) struct Limiter {
    line: DelayLine,
    window: VecDeque<(u64, f64)>,
    ahead: u64,
    cursor: u64,
    rate: f64,
    ceiling: f64,
    release: f64,
    gain: f64,
}
impl Limiter {
    pub(crate) fn storage_bytes(rate: u32) -> usize {
        DelayLine::capacity(rate, LOOKAHEAD_SECONDS) * std::mem::size_of::<f32>()
            + (lookahead_frames(rate) as usize + 1) * std::mem::size_of::<(u64, f64)>()
    }
    pub(crate) fn new(rate: u32) -> Self {
        let ahead = lookahead_frames(rate);
        Self {
            line: DelayLine::new(rate, LOOKAHEAD_SECONDS),
            window: VecDeque::with_capacity(ahead as usize + 1),
            ahead,
            cursor: 0,
            rate: f64::from(rate),
            ceiling: 0.95,
            release: coefficient(0.08, f64::from(rate)),
            gain: 1.0,
        }
    }
    pub(crate) fn configure(&mut self, ceiling: f64, release: f64) -> bool {
        if !ceiling.is_finite()
            || !(0.01..=1.0).contains(&ceiling)
            || !release.is_finite()
            || !(0.0..=2.0).contains(&release)
        {
            return false;
        }
        self.ceiling = ceiling;
        self.release = coefficient(release, self.rate);
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        self.sample_peak(input, input.clamp(-16.0, 16.0).abs())
    }
    fn sample_peak(&mut self, input: f64, estimate: f64) -> f64 {
        let input = input.clamp(-16.0, 16.0);
        let peak = input.abs().max(estimate.min(32.0));
        while self
            .window
            .front()
            .is_some_and(|&(index, _)| self.cursor.wrapping_sub(index) > self.ahead)
        {
            self.window.pop_front();
        }
        while self.window.back().is_some_and(|&(_, v)| v <= peak) {
            self.window.pop_back();
        }
        self.window.push_back((self.cursor, peak));
        self.cursor = self.cursor.wrapping_add(1);
        let max = self.window.front().map_or(0.0, |&(_, v)| v);
        let desired = if max > self.ceiling {
            self.ceiling / max
        } else {
            1.0
        };
        if desired < self.gain {
            self.gain = desired;
        } else {
            self.gain += (desired - self.gain) * self.release;
        }
        let delayed = self.line.read(self.ahead as f64);
        self.line.write(input);
        (delayed * self.gain).clamp(-self.ceiling, self.ceiling)
    }
}
#[cfg(test)]
mod limiter_tests {
    use super::*;
    #[test]
    fn lookahead_latency_and_window_ceiling() {
        let mut l = Limiter::new(8000);
        assert!(l.configure(0.5, 0.0));
        assert!(!l.configure(1.1, 0.0));
        let capacity = l.window.capacity();
        for i in 0..96 {
            let y = l.sample(if i == 0 {
                2.0
            } else if i == 45 {
                -4.0
            } else {
                0.0
            });
            assert_eq!(
                y,
                if i == 40 {
                    0.5
                } else if i == 85 {
                    -0.5
                } else {
                    0.0
                }
            );
        }
        for i in 0..10000 {
            assert!(l.sample(f64::from(i % 17) / 2.0).abs() <= 0.5);
        }
        assert_eq!(l.window.capacity(), capacity);
    }
}

/// Four-point cubic interpolant, sampled at quarter frames. This is an
/// intersample estimate, not a standards-compliant true-peak meter.
#[derive(Debug, Clone, Default)]
struct PeakEstimate {
    history: [f64; 4],
}
impl PeakEstimate {
    fn sample(&mut self, x: f64) -> f64 {
        self.history.rotate_left(1);
        self.history[3] = x;
        let [a, b, c, d] = self.history;
        let slope = (c - a) * 0.5;
        let quad = a - 2.5 * b + 2.0 * c - 0.5 * d;
        let cube = -0.5 * a + 1.5 * b - 1.5 * c + 0.5 * d;
        let mut peak = x.abs().max(b.abs()).max(c.abs());
        for t in [0.25, 0.5, 0.75] {
            peak = peak.max((b + t * (slope + t * (quad + t * cube))).abs());
        }
        peak
    }
}
#[derive(Debug, Clone)]
pub(crate) struct MultibandLimiter {
    low: crate::filter::Crossover,
    high: crate::filter::Crossover,
    limiters: [Limiter; 4],
    estimators: [PeakEstimate; 4],
    ceilings: [f64; 4],
    release: f64,
    estimate: bool,
}
impl MultibandLimiter {
    pub(crate) fn storage_bytes(rate: u32) -> usize {
        4 * Limiter::storage_bytes(rate)
    }
    pub(crate) fn new(rate: u32) -> Self {
        let mut s = Self {
            low: crate::filter::Crossover::new(f64::from(rate), 250.),
            high: crate::filter::Crossover::new(f64::from(rate), 2000.),
            limiters: std::array::from_fn(|_| Limiter::new(rate)),
            estimators: std::array::from_fn(|_| PeakEstimate::default()),
            ceilings: [1., 1., 1., 0.95],
            release: 0.08,
            estimate: true,
        };
        for (l, ceiling) in s.limiters.iter_mut().zip(s.ceilings) {
            l.configure(ceiling, s.release);
        }
        s
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            177 if (20.0..=800.0).contains(&value) => self.low.control(value, live),
            178 if (1200.0..=3200.0).contains(&value) => self.high.control(value, live),
            179..=182 if !live && (0.01..=1.0).contains(&value) => {
                let i = (id - 179) as usize;
                self.ceilings[i] = value;
                self.limiters[i].configure(value, self.release)
            }
            183 if !live && (0.0..=2.0).contains(&value) => {
                self.release = value;
                for (l, c) in self.limiters.iter_mut().zip(self.ceilings) {
                    l.configure(c, value);
                }
                true
            }
            184 if !live && (value == 0.0 || value == 1.0) => {
                self.estimate = value == 1.;
                true
            }
            _ => false,
        }
    }
    fn limited(&mut self, i: usize, x: f64) -> f64 {
        if self.estimate {
            let estimate = self.estimators[i].sample(x);
            self.limiters[i].sample_peak(x, estimate)
        } else {
            self.limiters[i].sample(x)
        }
    }
    pub(crate) fn sample(&mut self, x: f64) -> f64 {
        let [low, rest] = self.low.sample(x, 0.);
        let [mid, high] = self.high.sample(rest, 0.);
        let mixed = self.limited(0, low) + self.limited(1, mid) + self.limited(2, high);
        self.limited(3, mixed)
    }
}
#[cfg(test)]
mod multiband_limiter_tests {
    use super::*;
    #[test]
    fn cubic_estimate_detects_between_sample_overshoot() {
        let mut e = PeakEstimate::default();
        for x in [-1., 1., 1.] {
            e.sample(x);
        }
        assert_eq!(e.sample(-1.), 1.25);
        let mut l = Limiter::new(8000);
        assert!(l.configure(0.9, 0.));
        let mut e = PeakEstimate::default();
        let mut y = Vec::new();
        for i in 0..100 {
            let x = if i < 4 { [-1., 1., 1., -1.][i] } else { 0. };
            y.push(l.sample_peak(x, e.sample(x)));
        }
        assert!((y[41] - 0.72).abs() < 1e-12);
        assert!((y[42] - 0.72).abs() < 1e-12);
    }
    #[test]
    fn multiband_recombines_at_unity_after_ten_ms_and_limits_hot_signals() {
        let mut m = MultibandLimiter::new(8000);
        assert!(m.control(182, 1., false));
        assert!(m.control(183, 0., false));
        for i in 0..400 {
            let x = if i == 0 { 0.25 } else { 0. };
            let expected = if i == 80 { 0.25 } else { 0. };
            assert!((m.sample(x) - expected).abs() < 1e-7);
        }
        assert!(m.control(179, 0.25, false));
        assert!(m.control(182, 0.4, false));
        assert!(m.control(184, 0., false));
        for i in 0..3000 {
            let y = m.sample(if i % 7 == 0 { 16. } else { -2. });
            assert!(y.is_finite() && y.abs() <= 0.4);
        }
        assert!(!m.control(184, 0.5, false));
        assert!(!m.control(182, 0.4, true));
    }
}

/// Sample-clock Schmitt detector, retriggerable hold, and a bounded gain envelope.
#[derive(Debug, Clone)]
pub(crate) struct NoiseGate {
    rate: f64,
    threshold: f64,
    hysteresis: f64,
    hold: u32,
    remaining: u32,
    attack: f64,
    release: f64,
    opened: bool,
    gain: f64,
    floor: crate::ramp::Ramp,
}
impl NoiseGate {
    pub(crate) fn new(rate: u32) -> Self {
        let hz = f64::from(rate);
        Self {
            rate: hz,
            threshold: 0.05,
            hysteresis: 0.2,
            hold: (0.05 * hz).round() as u32,
            remaining: 0,
            attack: 1. / (0.005 * hz),
            release: 1. / (0.1 * hz),
            opened: false,
            gain: 0.,
            floor: crate::ramp::Ramp::new(0.),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            185 if (0.001..=1.0).contains(&value) => self.threshold = value,
            186 if (0.0..=0.95).contains(&value) => self.hysteresis = value,
            187 if !live && (0.0..=1.0).contains(&value) => {
                self.hold = (value * self.rate).round() as u32
            }
            188 if !live && (0.0..=2.0).contains(&value) => {
                self.attack = 1. / (value * self.rate).round().max(1.)
            }
            189 if !live && (0.0..=2.0).contains(&value) => {
                self.release = 1. / (value * self.rate).round().max(1.)
            }
            190 if (0.0..=1.0).contains(&value) => {
                if live {
                    self.floor.target(value, self.rate);
                } else {
                    self.floor.set_now(value);
                }
            }
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, x: f64) -> f64 {
        let x = x.clamp(-16., 16.);
        let level = x.abs();
        if level >= self.threshold {
            self.opened = true;
            self.remaining = self.hold;
        } else if self.opened {
            if level >= self.threshold * (1. - self.hysteresis) {
                self.remaining = self.hold;
            } else if self.remaining > 0 {
                self.remaining -= 1;
            } else {
                self.opened = false;
            }
        }
        self.gain = if self.opened {
            (self.gain + self.attack).min(1.)
        } else {
            (self.gain - self.release).max(0.)
        };
        let floor = self.floor.tick();
        x * (floor + (1. - floor) * self.gain)
    }
}
#[cfg(test)]
mod noise_gate_tests {
    use super::*;
    #[test]
    fn hysteresis_hold_and_retrigger_are_sample_exact() {
        let mut g = NoiseGate::new(8000);
        for (p, v) in [(185, 0.5), (186, 0.2), (187, 0.001), (188, 0.), (189, 0.)] {
            assert!(g.control(p, v, false));
        }
        assert_eq!(g.sample(0.45), 0.);
        assert_eq!(g.sample(-0.5), -0.5);
        assert_eq!(g.sample(0.45), 0.45);
        for _ in 0..4 {
            assert_eq!(g.sample(0.25), 0.25);
        }
        assert_eq!(g.sample(0.45), 0.45);
        for _ in 0..8 {
            assert_eq!(g.sample(0.25), 0.25);
        }
        assert_eq!(g.sample(0.25), 0.);
        assert_eq!(g.sample(0.45), 0.);
        assert_eq!(g.sample(0.5), 0.5);
    }
    #[test]
    fn gain_envelope_and_floor_are_bounded_and_live_floor_ramps() {
        let mut g = NoiseGate::new(8000);
        assert!(g.control(185, 0.5, false));
        assert!(g.control(187, 0., false));
        assert!(g.control(188, 0.001, false));
        assert!(g.control(189, 0.001, false));
        for i in 1..=8 {
            assert_eq!(g.sample(1.), f64::from(i) / 8.);
        }
        for i in 1..=8 {
            assert_eq!(g.sample(0.25), 0.25 * (1. - f64::from(i) / 8.));
        }
        assert!(g.control(190, 1., true));
        for i in 1..=40 {
            assert!((g.sample(0.25) - 0.25 * f64::from(i) / 40.).abs() < 1e-12);
        }
        assert!(!g.control(187, 0.1, true));
        assert!(!g.control(186, 1., false));
        assert_eq!(g.sample(0.25), 0.25);
    }
}

/// Three-band dynamics from two complementary first-order splits. Each
/// compressor follows its own band, so low energy cannot directly drive
/// mid/high gain reduction. Unity-ratio defaults reconstruct the input.
#[derive(Debug, Clone)]
pub(crate) struct Multiband {
    low: crate::filter::Crossover,
    high: crate::filter::Crossover,
    bands: [Compressor; 3],
    mix: crate::ramp::Ramp,
    rate: f64,
}
impl Multiband {
    pub(crate) fn new(rate: u32) -> Self {
        let rate_f = f64::from(rate);
        let mut bands = std::array::from_fn(|_| Compressor::new(rate));
        for c in &mut bands {
            c.configure(CompressorSettings {
                ratio: 1.0,
                ..CompressorSettings::default()
            });
        }
        Self {
            low: crate::filter::Crossover::new(rate_f, 250.0),
            high: crate::filter::Crossover::new(rate_f, 2000.0),
            bands,
            mix: crate::ramp::Ramp::new(1.0),
            rate: rate_f,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            84 if (20.0..=800.0).contains(&value) => self.low.control(value, live),
            85 if (1200.0..=3200.0).contains(&value) => self.high.control(value, live),
            86..=91 if !live => {
                let c = &mut self.bands[((id - 86) / 2) as usize];
                let mut settings = c.settings;
                if id.is_multiple_of(2) {
                    settings.threshold = value;
                } else {
                    settings.ratio = value;
                }
                c.configure(settings)
            }
            92 if (0.0..=1.0).contains(&value) => {
                if live {
                    self.mix.target(value, self.rate);
                } else {
                    self.mix.set_now(value);
                }
                true
            }
            93..=94 if !live && (0.0..=2.0).contains(&value) => {
                for c in &mut self.bands {
                    let mut settings = c.settings;
                    if id == 93 {
                        settings.attack = value;
                    } else {
                        settings.release = value;
                    }
                    c.configure(settings);
                }
                true
            }
            _ => false,
        }
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let dry = if input.is_finite() {
            input.clamp(-16.0, 16.0)
        } else {
            0.0
        };
        let [low, rest] = self.low.sample(dry, 0.0);
        let [mid, high] = self.high.sample(rest, 0.0);
        let wet = self
            .bands
            .iter_mut()
            .zip([low, mid, high])
            .map(|(c, x)| c.sample(x, x))
            .sum::<f64>();
        let mix = self.mix.tick();
        (dry * (1.0 - mix) + wet * mix).clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod multiband_tests {
    use super::*;
    #[test]
    fn multiband_unity_recombines_and_independent_compression_matches_reference() {
        let mut m = Multiband::new(48000);
        for i in 0..4096 {
            let x = 0.6 * (f64::from(i) * 0.19).sin() + 0.3 * (f64::from(i) * 0.6).sin();
            assert!((m.sample(x) - x).abs() < 1e-12);
        }
        let mut m = Multiband::new(48000);
        assert!(m.control(86, 0.25, false));
        assert!(m.control(87, 2.0, false));
        assert!(m.control(93, 0.0, false));
        assert!(m.control(94, 0.0, false));
        let mut low = crate::filter::Crossover::new(48000.0, 250.0);
        let mut high = crate::filter::Crossover::new(48000.0, 2000.0);
        for i in 0..4096 {
            let x = 0.8 * (f64::from(i) * 0.02).sin() + 0.2 * (f64::from(i) * 0.5).sin();
            let [a, rest] = low.sample(x, 0.0);
            let [b, c] = high.sample(rest, 0.0);
            let gain = if a.abs() > 0.25 {
                (a.abs() / 0.25).powf(-0.5)
            } else {
                1.0
            };
            assert!((m.sample(x) - (a * gain + b + c)).abs() < 1e-12);
        }
        for (id, bad) in [
            (84, 1000.0),
            (85, 1000.0),
            (86, 0.0),
            (87, 0.0),
            (92, 1.1),
            (93, 2.1),
            (94, f64::NAN),
            (95, 0.0),
        ] {
            assert!(!m.control(id, bad, false));
        }
        assert!(!m.control(87, 4.0, true));
        assert!(m.control(92, 0.0, true));
        for _ in 0..240 {
            m.sample(0.5);
        }
        assert_eq!(m.sample(0.125), 0.125);
    }
}

/// Linked stereo mean-square detector with Schmitt open/close thresholds
/// and exact sample hold. One linear gain envelope preserves stereo balance.
#[derive(Debug, Clone)]
pub(crate) struct StereoRmsGate {
    rate: f64,
    threshold_db: f64,
    hysteresis_db: f64,
    open_power: f64,
    close_power: f64,
    rms_coefficient: f64,
    power: f64,
    attack_frames: u32,
    release_frames: u32,
    hold: u32,
    remaining: u32,
    opened: bool,
    gain_steps: u64,
    floor: crate::ramp::Ramp,
    external: bool,
}
impl StereoRmsGate {
    pub(crate) fn new(rate: u32) -> Self {
        let rate = f64::from(rate);
        Self {
            rate,
            threshold_db: -30.,
            hysteresis_db: 6.,
            open_power: 10_f64.powf(-3.),
            close_power: 10_f64.powf(-3.6),
            rms_coefficient: coefficient(0.01, rate),
            power: 0.,
            attack_frames: (0.005 * rate).round().max(1.) as u32,
            release_frames: (0.1 * rate).round().max(1.) as u32,
            hold: (0.05 * rate).round() as u32,
            remaining: 0,
            opened: false,
            gain_steps: 0,
            floor: crate::ramp::Ramp::new(0.),
            external: false,
        }
    }
    fn update_thresholds(&mut self) {
        self.open_power = 10_f64.powf(self.threshold_db / 10.);
        self.close_power = 10_f64.powf((self.threshold_db - self.hysteresis_db) / 10.);
    }
    fn gain_scale(&self) -> u64 {
        u64::from(self.attack_frames) * u64::from(self.release_frames)
    }
    fn configure_ramp(&mut self, attack: bool, frames: u32) {
        let gain = self.gain_steps as f64 / self.gain_scale() as f64;
        if attack {
            self.attack_frames = frames;
        } else {
            self.release_frames = frames;
        }
        self.gain_steps = (gain * self.gain_scale() as f64).round() as u64;
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            483 if !live && (-80. ..=0.).contains(&value) => {
                self.threshold_db = value;
                self.update_thresholds();
            }
            484 if !live && (0. ..=24.).contains(&value) => {
                self.hysteresis_db = value;
                self.update_thresholds();
            }
            485 if !live && (1. ..=200.).contains(&value) => {
                self.rms_coefficient = coefficient(value / 1000., self.rate)
            }
            486 if !live && (0. ..=2000.).contains(&value) => {
                self.configure_ramp(true, (value / 1000. * self.rate).round().max(1.) as u32)
            }
            487 if !live && (0. ..=1000.).contains(&value) => {
                self.hold = (value / 1000. * self.rate).round() as u32
            }
            488 if !live && (0. ..=2000.).contains(&value) => {
                self.configure_ramp(false, (value / 1000. * self.rate).round().max(1.) as u32)
            }
            489 if (0. ..=1.).contains(&value) => {
                if live {
                    self.floor.target(value, self.rate);
                } else {
                    self.floor.set_now(value);
                }
            }
            490 if !live && (value == 0. || value == 1.) => self.external = value == 1.,
            _ => return false,
        }
        true
    }
    fn advance_gain(&mut self, power: f64) -> f64 {
        if power >= self.open_power {
            self.opened = true;
            self.remaining = self.hold;
        } else if self.opened {
            if power >= self.close_power {
                self.remaining = self.hold;
            } else if self.remaining > 0 {
                self.remaining -= 1;
            } else {
                self.opened = false;
            }
        }
        // Numerator and denominator are integers below 2^53 at every
        // supported rate. Both directions reach their exact endpoint without
        // accumulating rounding error, including after a partial reversal.
        let scale = self.gain_scale();
        self.gain_steps = if self.opened {
            (self.gain_steps + u64::from(self.release_frames)).min(scale)
        } else {
            self.gain_steps
                .saturating_sub(u64::from(self.attack_frames))
        };
        self.gain_steps as f64 / scale as f64
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], sidechain: f64) -> [f64; 2] {
        let dry = input.map(|v| v.clamp(-16., 16.));
        let instant = if self.external {
            sidechain.clamp(-16., 16.).powi(2)
        } else {
            (dry[0] * dry[0] + dry[1] * dry[1]) * 0.5
        };
        self.power += (instant - self.power) * self.rms_coefficient;
        let gain = self.advance_gain(self.power);
        let floor = self.floor.tick();
        dry.map(|v| v * (floor + (1. - floor) * gain))
    }
}
#[cfg(test)]
mod rms_gate_tests {
    use super::*;
    #[test]
    fn hysteresis_and_hold_have_exact_sample_edges() {
        let mut g = StereoRmsGate::new(8000);
        for (id, v) in [(483, -20.), (484, 6.), (486, 0.), (487, 1.), (488, 0.)] {
            assert!(g.control(id, v, false));
        }
        assert_eq!(g.advance_gain(0.009), 0.);
        assert_eq!(g.advance_gain(0.01), 1.);
        assert_eq!(g.advance_gain(0.004), 1.);
        for _ in 0..8 {
            assert_eq!(g.advance_gain(0.), 1.);
        }
        assert_eq!(g.advance_gain(0.), 0.);
        assert_eq!(g.advance_gain(0.004), 0.);
        assert_eq!(g.advance_gain(0.02), 1.);
    }
    #[test]
    fn linear_ramps_hit_exact_endpoints_and_reverse_without_discontinuity() {
        let mut g = StereoRmsGate::new(8000);
        for (id, v) in [(483, -20.), (486, 0.875), (487, 0.), (488, 1.375)] {
            assert!(g.control(id, v, false));
        }
        for i in 1..=3 {
            assert_eq!(g.advance_gain(1.), f64::from(i) / 7.);
        }
        assert_eq!(g.advance_gain(0.), 26. / 77.);
        for _ in 0..5 {
            g.advance_gain(1.);
        }
        assert_eq!(g.advance_gain(1.), 1.);
        for i in 1..=11 {
            assert_eq!(g.advance_gain(0.), f64::from(11 - i) / 11.);
        }
        assert_eq!(g.advance_gain(0.), 0.);
        assert!(g.control(486, 1.25, false));
        assert_eq!(g.advance_gain(1.), 0.1);
        assert!(g.control(488, 2.5, false));
        assert_eq!(g.advance_gain(0.), 0.05);
    }
    #[test]
    fn detector_power_and_gain_are_rate_scaled_and_sidechain_is_opt_in() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut g = StereoRmsGate::new(rate);
            for (id, v) in [(483, -20.), (485, 10.), (486, 0.), (487, 0.), (488, 0.)] {
                assert!(g.control(id, v, false));
            }
            for _ in 0..rate / 100 {
                let y = g.sample([0.2, -0.1], 0.);
                assert_eq!(y[1], -y[0] * 0.5);
            }
            let expected = 0.025 * (1. - (-1_f64).exp());
            assert!((g.power - expected).abs() < 1e-12);
            assert!(g.opened);
            let mut ext = StereoRmsGate::new(rate);
            assert!(ext.control(490, 1., false));
            for _ in 0..rate / 100 {
                assert_eq!(ext.sample([1., 0.5], 0.), [0., 0.]);
            }
            for _ in 0..rate / 10 {
                ext.sample([0.2, -0.1], 1.);
            }
            assert!(ext.opened);
            for (id, v) in [
                (483, -81.),
                (484, 25.),
                (485, 0.),
                (486, -1.),
                (487, 1001.),
                (488, 2001.),
                (489, 1.1),
                (490, 0.5),
                (999, 1.),
            ] {
                assert!(!g.control(id, v, false));
                assert!(!g.control(id, f64::NAN, true));
            }
            assert!(!g.control(485, 2., true));
            assert!(g.control(489, 1., true));
            for _ in 0..rate / 200 {
                g.sample([0.3, -0.1], 0.);
            }
            assert_eq!(g.sample([0.3, -0.1], 0.), [0.3, -0.1]);
        }
    }
}
/// Shared fast/slow magnitude envelope; one bounded gain for both channels.
/// Separate time controls deliberately keep the fast envelope faster.
#[derive(Debug, Clone)]
pub(crate) struct StereoTransientShaper {
    rate: f64,
    fast: f64,
    slow: f64,
    fast_coefficient: f64,
    slow_coefficient: f64,
    external: bool,
    attack: crate::ramp::Ramp,
    sustain: crate::ramp::Ramp,
    mix: crate::ramp::Ramp,
}
impl StereoTransientShaper {
    pub(crate) fn new(rate: u32) -> Self {
        let rate = f64::from(rate);
        Self {
            rate,
            fast: 0.,
            slow: 0.,
            fast_coefficient: coefficient(0.001, rate),
            slow_coefficient: coefficient(0.03, rate),
            external: false,
            attack: crate::ramp::Ramp::new(0.),
            sustain: crate::ramp::Ramp::new(0.),
            mix: crate::ramp::Ramp::new(1.),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            477 if (-1. ..=1.).contains(&value) => &mut self.attack,
            478 if (-1. ..=1.).contains(&value) => &mut self.sustain,
            479 if (0. ..=1.).contains(&value) => &mut self.mix,
            480 if !live && (0.1..=10.).contains(&value) => {
                self.fast_coefficient = coefficient(value / 1000., self.rate);
                return true;
            }
            481 if !live && (15. ..=200.).contains(&value) => {
                self.slow_coefficient = coefficient(value / 1000., self.rate);
                return true;
            }
            482 if !live && (value == 0. || value == 1.) => {
                self.external = value == 1.;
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
    pub(crate) fn sample(&mut self, input: [f64; 2], sidechain: f64) -> [f64; 2] {
        let dry = input.map(|v| v.clamp(-16., 16.));
        let detector = if self.external {
            sidechain.abs().min(16.)
        } else {
            dry[0].abs().max(dry[1].abs())
        };
        self.fast += (detector - self.fast) * self.fast_coefficient;
        self.slow += (detector - self.slow) * self.slow_coefficient;
        let delta = (self.fast - self.slow) / (self.fast + self.slow + 0.01);
        let change = self.attack.tick() * delta.max(0.) + self.sustain.tick() * (-delta).max(0.);
        let gain = 1. + self.mix.tick() * change;
        dry.map(|v| (v * gain).clamp(-16., 16.))
    }
}
#[cfg(test)]
mod stereo_transient_tests {
    use super::*;
    #[test]
    fn independent_attack_and_sustain_match_linked_detector_reference() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut e = StereoTransientShaper::new(rate);
            for (id, v) in [(477, 0.8), (478, -0.6), (479, 0.75), (480, 2.), (481, 50.)] {
                assert!(e.control(id, v, false));
            }
            let mut fast = 0.;
            let mut slow = 0.;
            let (mut attack, mut release) = (false, false);
            for i in 0..rate / 5 {
                let x = if i < rate / 20 { 0.8 } else { 0.1 };
                fast += (x - fast) * (1. - (-1. / (f64::from(rate) * 0.002)).exp());
                slow += (x - slow) * (1. - (-1. / (f64::from(rate) * 0.050)).exp());
                let d = (fast - slow) / (fast + slow + 0.01);
                let expected = x * (1. + 0.75 * (0.8 * d.max(0.) - 0.6 * (-d).max(0.)));
                let y = e.sample([x, -x * 0.25], 0.);
                assert!((y[0] - expected).abs() < 1e-10);
                assert_eq!(y[1], -y[0] * 0.25);
                attack |= y[0] > x;
                release |= y[0] < x;
            }
            assert!(attack && release);
        }
    }
    #[test]
    fn sidechain_is_explicit_and_live_blend_returns_exact_dry() {
        let mut e = StereoTransientShaper::new(48000);
        assert!(e.control(477, 1., false));
        let mut b = e.clone();
        assert!(b.control(482, 1., false));
        let mut boosted = false;
        for _ in 0..480 {
            let a = e.sample([0.2, -0.1], 0.);
            let y = b.sample([0.2, -0.1], 0.);
            assert_eq!(y, [0.2, -0.1]);
            boosted |= a[0] > 0.2;
        }
        assert!(boosted);
        assert!(b.sample([0.2, -0.1], 1.)[0] > 0.2);
        for (id, v) in [
            (477, 1.1),
            (478, -1.1),
            (479, 1.1),
            (480, 0.),
            (481, 14.),
            (482, 0.5),
            (999, 1.),
        ] {
            assert!(!b.control(id, v, false));
            assert!(!b.control(id, f64::NAN, true));
        }
        assert!(!b.control(480, 3., true));
        assert!(b.control(479, 0., true));
        for _ in 0..240 {
            b.sample([0.3, -0.1], 1.);
        }
        assert_eq!(b.sample([0.3, -0.1], 1.), [0.3, -0.1]);
    }
}
/// Original envelope-difference transient shaper. Positive and negative
/// fast/slow differences adjust attacks and decaying tails independently.
#[derive(Debug, Clone)]
pub(crate) struct TransientShaper {
    rate: f64,
    fast: f64,
    slow: f64,
    fast_coefficient: f64,
    slow_coefficient: f64,
    attack: crate::ramp::Ramp,
    tail: crate::ramp::Ramp,
    mix: crate::ramp::Ramp,
}
impl TransientShaper {
    pub(crate) fn new(rate: f64) -> Self {
        use crate::ramp::Ramp;
        Self {
            rate,
            fast: 0.0,
            slow: 0.0,
            fast_coefficient: coefficient(0.001, rate),
            slow_coefficient: coefficient(0.030, rate),
            attack: Ramp::new(0.0),
            tail: Ramp::new(0.0),
            mix: Ramp::new(1.0),
        }
    }
    pub(crate) fn control(&mut self, parameter: u32, value: f64, live: bool) -> bool {
        let ramp = match parameter {
            95 if (-1.0..=1.0).contains(&value) => &mut self.attack,
            96 if (-1.0..=1.0).contains(&value) => &mut self.tail,
            97 if (0.0..=1.0).contains(&value) => &mut self.mix,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let x = if input.is_finite() {
            input.clamp(-16.0, 16.0)
        } else {
            0.0
        };
        let magnitude = x.abs();
        self.fast += (magnitude - self.fast) * self.fast_coefficient;
        self.slow += (magnitude - self.slow) * self.slow_coefficient;
        let difference = (self.fast - self.slow) / (self.fast + self.slow + 0.01);
        let gain = 1.0
            + self.attack.tick() * difference.max(0.0)
            + self.tail.tick() * (-difference).max(0.0);
        let mix = self.mix.tick();
        (x * (1.0 + mix * (gain - 1.0))).clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod transient_shaper_tests {
    use super::*;
    #[test]
    fn transient_shaper_matches_independent_attack_and_tail_reference() {
        for rate in [8000.0, 48000.0, 384000.0] {
            let mut s = TransientShaper::new(rate);
            let mut opposite = TransientShaper::new(rate);
            for d in [&mut s, &mut opposite] {
                assert!(d.control(95, 0.8, false));
                assert!(d.control(96, -0.6, false));
                assert!(d.control(97, 0.75, false));
            }
            let mut fast = 0.0;
            let mut slow = 0.0;
            let mut boosted = false;
            let mut cut = false;
            for i in 0..(rate * 0.12) as usize {
                let x = if i < (rate * 0.02) as usize { 0.8 } else { 0.1 };
                fast += (x - fast) * (1.0 - (-1.0 / (rate * 0.001)).exp());
                slow += (x - slow) * (1.0 - (-1.0 / (rate * 0.030)).exp());
                let d = (fast - slow) / (fast + slow + 0.01);
                let expected = x * (1.0 + 0.75 * (0.8 * d.max(0.0) - 0.6 * (-d).max(0.0)));
                let y = s.sample(x);
                assert!((y - expected).abs() < 1e-10);
                assert_eq!(y, -opposite.sample(-x));
                boosted |= y > x;
                cut |= y < x;
            }
            assert!(boosted && cut);
        }
    }
    #[test]
    fn transient_shaper_unity_default_live_ramp_and_bounded_output() {
        let mut s = TransientShaper::new(48000.0);
        for (id, bad) in [(95, -1.1), (96, 1.1), (97, -0.1), (97, f64::NAN), (98, 0.0)] {
            assert!(!s.control(id, bad, false));
        }
        assert_eq!(s.sample(0.8), 0.8);
        assert_eq!(s.sample(-1.0), -1.0);
        assert_eq!(s.sample(f64::NAN), 0.0);
        assert!(s.control(95, 1.0, true));
        assert!(s.control(96, 1.0, true));
        assert!(s.control(97, 0.0, true));
        for _ in 0..240 {
            assert!(s.sample(64.0).abs() <= 16.0);
        }
        assert_eq!(s.sample(0.125), 0.125);
        assert_eq!(s.attack.current(), 1.0);
    }
}

/// Mean-square detector, separately bounded gain rise/fall, and a unity
/// silence target. One applied gain preserves the stereo image.
#[derive(Debug, Clone)]
pub(crate) struct StereoAgc {
    rate: f64,
    target: f64,
    min_gain: f64,
    max_gain: f64,
    power: f64,
    gain: f64,
    rms: f64,
    down: f64,
    up: f64,
    mix: crate::ramp::Ramp,
    external: bool,
}
impl StereoAgc {
    pub(crate) fn new(rate: u32) -> Self {
        let rate = f64::from(rate);
        Self {
            rate,
            target: 0.1,
            min_gain: 10_f64.powf(-12. / 20.),
            max_gain: 10_f64.powf(12. / 20.),
            power: 0.,
            gain: 1.,
            rms: coefficient(0.1, rate),
            down: coefficient(0.02, rate),
            up: coefficient(0.5, rate),
            mix: crate::ramp::Ramp::new(1.),
            external: false,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            572 if !live && (-40. ..=-6.).contains(&value) => {
                self.target = 10_f64.powf(value / 20.)
            }
            573 if !live && (0. ..=24.).contains(&value) => {
                self.max_gain = 10_f64.powf(value / 20.);
                self.gain = self.gain.min(self.max_gain);
            }
            574 if !live && (0. ..=24.).contains(&value) => {
                self.min_gain = 10_f64.powf(-value / 20.);
                self.gain = self.gain.max(self.min_gain);
            }
            575 if !live && (1. ..=1000.).contains(&value) => {
                self.rms = coefficient(value / 1000., self.rate)
            }
            576 if !live && (0. ..=2000.).contains(&value) => {
                self.down = coefficient(value / 1000., self.rate)
            }
            577 if !live && (0. ..=2000.).contains(&value) => {
                self.up = coefficient(value / 1000., self.rate)
            }
            578 if (0. ..=1.).contains(&value) => {
                if live {
                    self.mix.target(value, self.rate);
                } else {
                    self.mix.set_now(value);
                }
            }
            579 if !live && (value == 0. || value == 1.) => self.external = value == 1.,
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], sidechain: f64) -> [f64; 2] {
        let dry = input.map(|v| v.clamp(-16., 16.));
        let instant = if self.external {
            sidechain.clamp(-16., 16.).powi(2)
        } else {
            (dry[0] * dry[0] + dry[1] * dry[1]) * 0.5
        };
        self.power += (instant - self.power) * self.rms;
        let desired = if self.power < 1e-8 {
            1.
        } else {
            (self.target / self.power.sqrt()).clamp(self.min_gain, self.max_gain)
        };
        let c = if desired < self.gain {
            self.down
        } else {
            self.up
        };
        self.gain = if c == 1. {
            desired
        } else {
            self.gain + (desired - self.gain) * c
        };
        let mix = self.mix.tick();
        let applied = 1. + (self.gain - 1.) * mix;
        dry.map(|v| (v * applied).clamp(-16., 16.))
    }
}
#[cfg(test)]
mod stereo_agc_tests {
    use super::*;
    #[test]
    fn exact_steady_target_limits_silence_and_external_detector() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut s = StereoAgc::new(rate);
            for (id, v) in [
                (572, -20.),
                (573, 24.),
                (574, 24.),
                (575, 1.),
                (576, 0.),
                (577, 0.),
            ] {
                assert!(s.control(id, v, false));
            }
            for _ in 0..rate / 20 {
                s.sample([0.5, -0.5], 0.);
            }
            let y = s.sample([0.5, -0.5], 0.);
            assert!((y[0] - 0.1).abs() < 1e-12);
            assert_eq!(y[1], -y[0]);
            assert!(s.control(574, 6., false));
            let y = s.sample([0.5, -0.5], 0.);
            assert!((y[0] - 0.5 * 10_f64.powf(-6. / 20.)).abs() < 1e-12);
            assert!(s.control(573, 3., false));
            for _ in 0..rate / 20 {
                s.sample([0.02, -0.02], 0.);
            }
            let y = s.sample([0.02, -0.02], 0.);
            assert!((y[0] - 0.02 * 10_f64.powf(3. / 20.)).abs() < 1e-12);
            for _ in 0..rate / 20 {
                s.sample([0., 0.], 0.);
            }
            assert_eq!(s.gain, 1.);
            assert!(s.control(579, 1., false));
            for _ in 0..rate / 20 {
                s.sample([0.25, -0.125], 0.);
            }
            assert_eq!(s.sample([0.25, -0.125], 0.), [0.25, -0.125]);
            for _ in 0..rate / 20 {
                s.sample([0.25, -0.125], 1.);
            }
            let y = s.sample([0.25, -0.125], 1.);
            assert_eq!(y[1], -y[0] * 0.5);
            assert!(y[0] < 0.25);
            assert!(s.control(578, 0., true));
            for _ in 0..rate / 200 {
                s.sample([0.25, -0.125], 1.);
            }
            assert_eq!(s.sample([0.25, -0.125], 1.), [0.25, -0.125]);
            for (id, v) in [
                (572, -41.),
                (573, 25.),
                (574, -1.),
                (575, 0.),
                (576, -1.),
                (577, 2001.),
                (578, 1.1),
                (579, 0.5),
                (999, 0.),
            ] {
                assert!(!s.control(id, v, false));
                assert!(!s.control(id, f64::NAN, true));
            }
            assert!(!s.control(572, -12., true));
        }
    }
}

#[cfg(test)]
mod declared_lookahead_tests {
    use super::*;
    use crate::rack::ModuleKind;
    #[test]
    fn reported_device_rate_lookahead_matches_real_impulse_buffering() {
        for rate in [8000, 8100, 44100, 48000, 96000, 384000] {
            let frames = lookahead_frames(rate) as usize;
            assert_eq!(
                ModuleKind::Limiter.declared_latency_frames(rate),
                Some(frames as u32)
            );
            assert_eq!(
                ModuleKind::MultibandLimiter.declared_latency_frames(rate),
                Some((2 * frames) as u32)
            );
            let mut a = Limiter::new(rate);
            let mut b = MultibandLimiter::new(rate);
            assert!(b.control(182, 1., false));
            assert!(b.control(183, 0., false));
            for i in 0..=frames * 2 + 2 {
                let x = if i == 0 { 0.125 } else { 0. };
                let l = a.sample(x);
                let m = b.sample(x);
                assert!((l - if i == frames { 0.125 } else { 0. }).abs() < 1e-7);
                assert!((m - if i == 2 * frames { 0.125 } else { 0. }).abs() < 1e-7);
            }
        }
        assert_eq!(lookahead_frames(8100), 41);
        assert_eq!(ModuleKind::Limiter.declared_latency_frames(0), None);
        assert_eq!(
            ModuleKind::StereoSpectralBand.declared_latency_frames(48000),
            Some(1024)
        );
        assert_eq!(
            ModuleKind::PluckedString.declared_latency_frames(48000),
            None
        );
    }
}
