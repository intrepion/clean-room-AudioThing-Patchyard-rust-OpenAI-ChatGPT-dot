//! Original mathematical transfer curves and sample quantization.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ShapeMode {
    Soft,
    Rational,
    Cubic,
    Arctan,
    Diode(f64),
    Fold,
}
#[derive(Debug, Clone)]
pub(crate) struct Shaper {
    mode: ShapeMode,
    drive: f64,
    mix: f64,
    oversampling: Option<Box<Oversampling>>,
}
impl Shaper {
    pub(crate) fn new(mode: ShapeMode) -> Self {
        Self {
            mode,
            drive: 1.0,
            mix: 1.0,
            oversampling: None,
        }
    }
    pub(crate) fn configure(&mut self, drive: f64, mix: f64) -> bool {
        if !drive.is_finite()
            || !(0.1..=20.0).contains(&drive)
            || !mix.is_finite()
            || !(0.0..=1.0).contains(&mix)
        {
            return false;
        }
        self.drive = drive;
        self.mix = mix;
        true
    }
    pub(crate) fn control(&mut self, parameter: u32, value: f64, rate: f64) -> bool {
        match parameter {
            17 if value == 0.0 || value == 1.0 => {
                self.oversampling = if value == 1.0 {
                    Oversampling::new(rate).map(Box::new)
                } else {
                    None
                };
                true
            }
            18 => self.configure(value, self.mix),
            19 => self.configure(self.drive, value),
            98 if matches!(
                self.mode,
                ShapeMode::Soft | ShapeMode::Rational | ShapeMode::Cubic | ShapeMode::Arctan
            ) && (0.0..=3.0).contains(&value)
                && value.fract() == 0.0 =>
            {
                self.mode = match value as u8 {
                    1 => ShapeMode::Rational,
                    2 => ShapeMode::Cubic,
                    3 => ShapeMode::Arctan,
                    _ => ShapeMode::Soft,
                };
                true
            }
            99 if matches!(self.mode, ShapeMode::Diode(_)) && (-1.0..=1.0).contains(&value) => {
                self.mode = ShapeMode::Diode(value);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let dry = input.clamp(-16.0, 16.0);
        let mode = self.mode;
        let drive = self.drive;
        let mix = self.mix;
        let curve = |dry| shape(mode, drive, mix, dry);
        if let Some(upsampler) = &mut self.oversampling {
            upsampler.sample(dry, curve)
        } else {
            curve(dry)
        }
    }
}

fn shape(mode: ShapeMode, drive: f64, mix: f64, dry: f64) -> f64 {
    let x = dry * drive;
    let wet = match mode {
        ShapeMode::Soft => x.tanh(),
        ShapeMode::Rational => x / (1.0 + x.abs()),
        ShapeMode::Cubic => {
            let clipped = x.clamp(-1.5, 1.5);
            clipped * (1.0 - 4.0 * clipped * clipped / 27.0)
        }
        ShapeMode::Diode(asymmetry) => {
            let headroom = 1.0 - 0.75 * (if x >= 0.0 { asymmetry } else { -asymmetry }).max(0.0);
            -headroom * (-x.abs() / headroom).exp_m1() * x.signum()
        }
        ShapeMode::Arctan => std::f64::consts::FRAC_2_PI * (std::f64::consts::FRAC_PI_2 * x).atan(),
        // Reflect a linear signal at alternating +/-1 limits, including negative input.
        ShapeMode::Fold => 1.0 - ((x + 1.0).rem_euclid(4.0) - 2.0).abs(),
    };
    dry * (1.0 - mix) + wet * mix
}
// Linear interpolation on the input, four/two nonlinear evaluations, and
// symmetric windowed-sinc decimation. Fixed-size storage, no render allocation.
// 8 base frames of FIR group delay; input interpolation adds a fractional delay.
#[derive(Debug, Clone)]
struct Oversampling {
    factor: usize,
    length: usize,
    coefficients: [f64; 65],
    history: [f64; 65],
    next: usize,
    previous: f64,
}

impl Oversampling {
    fn new(rate: f64) -> Option<Self> {
        let factor = if rate <= 48000.0 {
            4
        } else if rate <= 96000.0 {
            2
        } else {
            return None;
        };
        let length = 16 * factor + 1;
        let middle = (length - 1) as f64 / 2.0;
        let cutoff = 0.43 / factor as f64;
        let mut coefficients = [0.0; 65];
        for (i, coefficient) in coefficients[..length].iter_mut().enumerate() {
            let distance = i as f64 - middle;
            let sinc = if distance == 0.0 {
                2.0 * cutoff
            } else {
                (std::f64::consts::TAU * cutoff * distance).sin()
                    / (std::f64::consts::PI * distance)
            };
            let window = 0.5 + 0.5 * (std::f64::consts::PI * distance / middle).cos();
            *coefficient = sinc * window;
        }
        let total: f64 = coefficients.iter().sum();
        for coefficient in &mut coefficients[..length] {
            *coefficient /= total;
        }
        Some(Self {
            factor,
            length,
            coefficients,
            history: [0.0; 65],
            next: 0,
            previous: 0.0,
        })
    }

    fn sample(&mut self, input: f64, curve: impl Fn(f64) -> f64) -> f64 {
        for i in 1..=self.factor {
            let x = self.previous + (input - self.previous) * i as f64 / self.factor as f64;
            self.history[self.next] = curve(x);
            self.next = (self.next + 1) % self.length;
        }
        self.previous = input;
        let mut index = self.next;
        let mut y = 0.0;
        for &coefficient in &self.coefficients[..self.length] {
            index = if index == 0 {
                self.length - 1
            } else {
                index - 1
            };
            y += coefficient * self.history[index];
        }
        y.clamp(-16.0, 16.0)
    }
}

/// Independent harmonic extraction with linked, bounded RMS matching.
/// The nonlinear branch uses the existing fixed-storage decimator at
/// ordinary rates, while the original dry path remains immediate.
#[derive(Debug, Clone)]
pub(crate) struct StereoExciter {
    source: [crate::filter::Filter; 2],
    residual: [crate::filter::Filter; 2],
    oversampling: [Option<Oversampling>; 2],
    rate: f64,
    drive: f64,
    amount: f64,
    even: f64,
    mix: f64,
    match_level: bool,
    dry_power: f64,
    wet_power: f64,
    match_gain: f64,
    alpha: f64,
}
impl StereoExciter {
    pub(crate) fn new(rate: u32) -> Self {
        let rate = f64::from(rate);
        let filter = || {
            let mut f = crate::filter::Filter::new(rate, crate::filter::FilterMode::High);
            let _ = f.set_cutoff(1200_f64.min(rate * 0.45));
            f
        };
        Self {
            source: std::array::from_fn(|_| filter()),
            residual: std::array::from_fn(|_| filter()),
            oversampling: std::array::from_fn(|_| Oversampling::new(rate)),
            rate,
            drive: 3.,
            amount: 0.4,
            even: 0.25,
            mix: 1.,
            match_level: true,
            dry_power: 0.,
            wet_power: 0.,
            match_gain: 1.,
            alpha: -(-1. / (0.05 * rate)).exp_m1(),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            403 if (80. ..=10000.).contains(&value) => {
                for filter in self.source.iter_mut().chain(self.residual.iter_mut()) {
                    let _ = filter.set_cutoff(value.min(self.rate * 0.45));
                }
            }
            404 if (0.1..=8.).contains(&value) => self.drive = value,
            405 if (0. ..=1.).contains(&value) => self.amount = value,
            406 if (0. ..=1.).contains(&value) => self.even = value,
            407 if value == 0. || value == 1. => self.match_level = value == 1.,
            408 if (0. ..=1.).contains(&value) => self.mix = value,
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let dry = input.map(|v| v.clamp(-16., 16.));
        let drive = self.drive;
        let even = self.even;
        let normalizer = 1. / drive.tanh();
        let curve = |x: f64| {
            let x = x.clamp(-1., 1.);
            let saturated = (drive * x).tanh() * normalizer;
            (saturated - x) * (1. - even) + saturated * saturated * even
        };
        let wet: [f64; 2] = std::array::from_fn(|i| {
            let band = self.source[i].sample(dry[i], 0.);
            let shaped = if let Some(over) = self.oversampling[i].as_mut() {
                over.sample(band, curve)
            } else {
                curve(band)
            };
            (dry[i] + self.residual[i].sample(shaped, 0.) * self.amount).clamp(-16., 16.)
        });
        let dp = dry.iter().map(|x| x * x).sum::<f64>() * 0.5;
        let wp = wet.iter().map(|x| x * x).sum::<f64>() * 0.5;
        self.dry_power += (dp - self.dry_power) * self.alpha;
        self.wet_power += (wp - self.wet_power) * self.alpha;
        let target = if self.match_level && self.dry_power > 1e-10 && self.wet_power > 1e-10 {
            (self.dry_power / self.wet_power).sqrt().clamp(0.5, 2.)
        } else {
            1.
        };
        self.match_gain += (target - self.match_gain) * self.alpha;
        let gain = if self.match_level && self.amount > 0. {
            self.match_gain
        } else {
            1.
        };
        std::array::from_fn(|i| {
            (dry[i] * (1. - self.mix) + wet[i] * self.mix * gain).clamp(-16., 16.)
        })
    }
}
#[cfg(test)]
mod exciter_tests {
    use super::*;
    #[test]
    fn band_selection_creates_odd_or_even_harmonics_and_preserves_low_band() {
        let rate = 48000;
        for even in [0., 1.] {
            let mut e = StereoExciter::new(rate);
            for (id, v) in [
                (403, 800.),
                (404, 4.),
                (405, 1.),
                (406, even),
                (407, 0.),
                (408, 1.),
            ] {
                assert!(e.control(id, v));
            }
            let mut projection = [0.; 2];
            let harmonic = if even == 0. { 3. } else { 2. };
            for i in 0..12000 {
                let phi = std::f64::consts::TAU * 2000. * f64::from(i) / f64::from(rate);
                let y = e.sample([0.3 * phi.sin(), 0.]);
                assert_eq!(y[1], 0.);
                if i >= 6000 {
                    projection[0] += y[0] * (phi * harmonic).sin();
                    projection[1] += y[0] * (phi * harmonic).cos();
                }
            }
            assert!(projection[0].hypot(projection[1]) / 3000. > 0.02);
            let mut low = StereoExciter::new(rate);
            assert!(low.control(403, 1000.));
            assert!(low.control(407, 0.));
            let mut error = 0.;
            for i in 0..24000 {
                let x = 0.3 * (std::f64::consts::TAU * 20. * f64::from(i) / f64::from(rate)).sin();
                let y = low.sample([x, 0.])[0];
                if i >= 12000 {
                    error += (x - y).powi(2);
                }
            }
            assert!((error / 12000.).sqrt() < 0.001);
        }
    }
    #[test]
    fn bounded_level_match_reduces_power_difference_and_dry_mix_is_exact() {
        let mut a = StereoExciter::new(48000);
        let mut b = a.clone();
        assert!(a.control(407, 0.));
        for e in [&mut a, &mut b] {
            assert!(e.control(403, 800.));
            assert!(e.control(405, 1.));
            assert!(e.control(406, 0.));
        }
        let (mut dry, mut unmatched, mut matched) = (0., 0., 0.);
        for i in 0..36000 {
            let x = 0.3 * (std::f64::consts::TAU * 2000. * f64::from(i) / 48000.).sin();
            let l = a.sample([x, -x]);
            let r = b.sample([x, -x]);
            if i >= 24000 {
                dry += x * x;
                unmatched += l[0] * l[0];
                matched += r[0] * r[0];
            }
            assert!((0.5..=2.).contains(&b.match_gain));
        }
        assert!((matched / dry - 1.).abs() < (unmatched / dry - 1.).abs() * 0.15);
        assert!(b.control(408, 0.));
        assert_eq!(b.sample([0.2, -0.1]), [0.2, -0.1]);
        assert!(b.control(408, 1.));
        assert!(b.control(405, 0.));
        assert_eq!(b.sample([0.1, -0.3]), [0.1, -0.3]);
        for (id, v) in [
            (403, 79.),
            (404, 0.),
            (405, 1.1),
            (406, -0.1),
            (407, 0.5),
            (408, 2.),
            (999, 0.),
        ] {
            assert!(!b.control(id, v));
            assert!(!b.control(id, f64::NAN));
        }
        for rate in [8000, 96000, 384000] {
            let mut e = StereoExciter::new(rate);
            assert!(e.control(403, 10000.));
            for _ in 0..1024 {
                assert!(
                    e.sample([100., -100.])
                        .iter()
                        .all(|x| x.is_finite() && x.abs() <= 16.)
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn soft_saturation_modes_match_curves_are_odd_monotonic_and_bounded() {
        let mut shaper = Shaper::new(ShapeMode::Soft);
        for mode in 0..4 {
            assert!(shaper.control(98, f64::from(mode), 48000.0));
            let mut prior = -1.0;
            for i in -320..=320 {
                let x = f64::from(i) * 0.05;
                let y = shaper.sample(x);
                assert!(y >= prior - 1e-12 && y.abs() <= 1.0 + 1e-12);
                assert!((y + shaper.sample(-x)).abs() < 1e-12);
                prior = y;
            }
            let expected = match mode {
                0 => 1.0_f64.tanh(),
                1 => 0.5,
                2 => 23.0 / 27.0,
                _ => 2.0 / std::f64::consts::PI * std::f64::consts::FRAC_PI_2.atan(),
            };
            assert!((shaper.sample(1.0) - expected).abs() < 1e-12);
            assert!((shaper.sample(1e-6) / 1e-6 - 1.0).abs() < 2e-6);
            assert!(shaper.control(17, 1.0, 48000.0));
            for _ in 0..128 {
                shaper.sample(0.25);
            }
            assert!((shaper.sample(0.25) - shape(shaper.mode, 1.0, 1.0, 0.25)).abs() < 1e-12);
            assert!(shaper.control(17, 0.0, 48000.0));
        }
        for value in [-1.0, 0.5, 4.0, f64::NAN] {
            assert!(!shaper.control(98, value, 48000.0));
        }
        assert!(!Shaper::new(ShapeMode::Fold).control(98, 1.0, 48000.0));
    }

    #[test]
    fn diode_mirror_asymmetry_preserves_small_signal_slope_and_distinct_knees() {
        let mut d = Shaper::new(ShapeMode::Diode(0.5));
        assert!(d.control(99, 1.0, 48000.0));
        let positive = d.sample(1.0);
        let negative = d.sample(-1.0);
        assert!((positive - 0.25 * (1.0 - (-4.0_f64).exp())).abs() < 1e-12);
        assert!((negative + (1.0 - (-1.0_f64).exp())).abs() < 1e-12);
        assert!(positive < -negative);
        assert!(d.control(99, -1.0, 48000.0));
        assert_eq!(d.sample(1.0), -negative);
        assert_eq!(d.sample(-1.0), -positive);
        for asym in [-1.0, 0.0, 1.0] {
            assert!(d.control(99, asym, 48000.0));
            assert!((d.sample(1e-7) / 1e-7 - 1.0).abs() < 1e-6);
            for i in -100..=100 {
                assert!(d.sample(f64::from(i)).abs() <= 1.0);
            }
        }
        assert!(!d.control(99, 1.1, 48000.0));
        assert!(!d.control(98, 1.0, 48000.0));
        assert!(!Shaper::new(ShapeMode::Soft).control(99, 0.5, 48000.0));
        assert!(d.control(17, 1.0, 48000.0));
        for _ in 0..128 {
            d.sample(-0.5);
        }
        assert!((d.sample(-0.5) - shape(ShapeMode::Diode(1.0), 1.0, 1.0, -0.5)).abs() < 1e-12);
    }

    #[test]
    fn oversampling_quality_adapts_rate_and_preserves_dc() {
        for (rate, factor) in [
            (8000.0, 4),
            (48000.0, 4),
            (96000.0, 2),
            (192000.0, 1),
            (384000.0, 1),
        ] {
            let mut s = Shaper::new(ShapeMode::Soft);
            assert!(s.control(17, 1.0, rate));
            assert_eq!(s.oversampling.as_ref().map_or(1, |o| o.factor), factor);
            assert!(s.control(18, 4.0, rate));
            assert!(s.control(19, 0.5, rate));
            for (id, bad) in [
                (17, 0.5),
                (18, 0.0),
                (18, 21.0),
                (19, -0.1),
                (19, f64::NAN),
                (20, 0.0),
            ] {
                assert!(!s.control(id, bad, rate));
            }
            for _ in 0..128 {
                s.sample(0.25);
            }
            assert!((s.sample(0.25) - shape(ShapeMode::Soft, 4.0, 0.5, 0.25)).abs() < 1e-12);
            assert!(s.control(17, 0.0, rate));
            assert!(s.oversampling.is_none());
        }
    }

    #[test]
    fn oversampling_reduces_folded_harmonics_of_bin_centred_saturation() {
        const N: usize = 4096;
        const BIN: usize = 701;
        let residual = |samples: &[f64]| {
            let (re, im) = samples
                .iter()
                .enumerate()
                .fold((0.0, 0.0), |(re, im), (i, x)| {
                    let (sin, cos) =
                        (std::f64::consts::TAU * BIN as f64 * i as f64 / N as f64).sin_cos();
                    (re + x * cos, im + x * sin)
                });
            let fundamental = 2.0 * (re * re + im * im) / (N * N) as f64;
            let total = samples.iter().map(|x| x * x).sum::<f64>() / N as f64;
            (fundamental, total - fundamental)
        };
        for rate in [44100.0, 96000.0] {
            let mut raw = Shaper::new(ShapeMode::Soft);
            raw.configure(4.0, 1.0);
            let mut filtered = raw.clone();
            assert!(filtered.control(17, 1.0, rate));
            let mut x = Vec::new();
            let mut y = Vec::new();
            for i in 0..(N * 2) {
                let signal = (std::f64::consts::TAU * BIN as f64 * i as f64 / N as f64).sin();
                let a = raw.sample(signal);
                let b = filtered.sample(signal);
                if i >= N {
                    x.push(a);
                    y.push(b);
                }
            }
            let (a, alias_a) = residual(&x);
            let (b, alias_b) = residual(&y);
            assert!(alias_b < alias_a * 0.2, "{rate}: {alias_a} -> {alias_b}");
            assert!(b > 0.7 * a, "{rate}: {a} -> {b}");
        }
    }

    #[test]
    fn saturator_and_folder_are_bounded_odd_curves() {
        let mut fold = Shaper::new(ShapeMode::Fold);
        for (x, y) in [
            (0.0, 0.0),
            (0.5, 0.5),
            (1.0, 1.0),
            (1.5, 0.5),
            (2.0, 0.0),
            (3.0, -1.0),
            (-1.5, -0.5),
        ] {
            assert_eq!(fold.sample(x), y);
        }
        assert!(fold.configure(2.0, 0.5));
        assert_eq!(fold.sample(0.75), 0.625);
        assert!(!fold.configure(f64::NAN, 0.5));
        let mut soft = Shaper::new(ShapeMode::Soft);
        soft.configure(4.0, 1.0);
        for i in -160..=160 {
            let x = f64::from(i) / 10.0;
            let y = soft.sample(x);
            assert!(y.abs() <= 1.0);
            assert!((y + soft.sample(-x)).abs() < 1e-12);
        }
        assert!((soft.sample(1.0) - 4.0_f64.tanh()).abs() < 1e-12);
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Crusher {
    bits: u8,
    levels: f64,
    period: u16,
    remaining: u16,
    held: f64,
    mix: f64,
    dither: bool,
    noise: crate::noise::Noise,
    feedback: f64,
    error: f64,
}
impl Default for Crusher {
    fn default() -> Self {
        Self {
            bits: 8,
            levels: 127.0,
            period: 4,
            remaining: 0,
            held: 0.0,
            mix: 1.0,
            dither: false,
            noise: crate::noise::Noise::new(1),
            feedback: 0.,
            error: 0.,
        }
    }
}
impl Crusher {
    pub(crate) fn configure(&mut self, bits: u8, period: u16, mix: f64) -> bool {
        if !(2..=24).contains(&bits)
            || !(1..=1024).contains(&period)
            || !mix.is_finite()
            || !(0.0..=1.0).contains(&mix)
        {
            return false;
        }
        self.bits = bits;
        self.levels = f64::from((1u32 << (bits - 1)) - 1);
        self.error = 0.;
        self.period = period;
        self.remaining = 0;
        self.mix = mix;
        true
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            409 if (2. ..=24.).contains(&value) && value.fract() == 0. => {
                self.configure(value as u8, self.period, self.mix)
            }
            410 if (1. ..=1024.).contains(&value) && value.fract() == 0. => {
                self.configure(self.bits, value as u16, self.mix)
            }
            411 if (0. ..=1.).contains(&value) => self.configure(self.bits, self.period, value),
            412 if value == 0. || value == 1. => {
                self.dither = value == 1.;
                self.error = 0.;
                self.remaining = 0;
                true
            }
            413 if (0. ..=65535.).contains(&value) && value.fract() == 0. => {
                self.noise = crate::noise::Noise::new(value as u64);
                self.error = 0.;
                self.remaining = 0;
                true
            }
            414 if (0. ..=1.).contains(&value) => {
                self.feedback = value;
                self.error = 0.;
                self.remaining = 0;
                true
            }
            _ => false,
        }
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let dry = input.clamp(-16.0, 16.0);
        if self.remaining == 0 {
            // TPDF dither in units of one quantization step. The optional
            // previous residual cannot exceed half a step, even on overload.
            if !self.dither && self.feedback == 0. {
                self.held = (dry.clamp(-1.0, 1.0) * self.levels).round() / self.levels;
                self.error = 0.;
            } else {
                let noise = if self.dither {
                    (self.noise.sample() + self.noise.sample()) * 0.5
                } else {
                    0.
                };
                let quantizer =
                    (dry.clamp(-1., 1.) * self.levels + self.feedback * self.error + noise)
                        .clamp(-self.levels, self.levels);
                let code = quantizer.round();
                self.error = (quantizer - code).clamp(-0.5, 0.5);
                self.held = code / self.levels;
            }
            self.remaining = self.period;
        }
        self.remaining -= 1;
        dry * (1.0 - self.mix) + self.held * self.mix
    }
}
#[cfg(test)]
mod crusher_tests {
    use super::*;
    #[test]
    fn disabled_dither_feedback_retains_legacy_bit_pattern_including_signed_zero() {
        let mut c = Crusher::default();
        assert!(c.configure(8, 1, 1.));
        for x in [-0.0_f64, -1e-12, 0., 1e-12, -0.5, 1.0, -2.] {
            let dry = x.clamp(-16., 16.);
            let legacy = dry * 0. + (dry.clamp(-1., 1.) * 127.).round() / 127.;
            assert_eq!(c.sample(x).to_bits(), legacy.to_bits());
        }
    }
    #[test]
    fn optional_tpdf_seed_is_reproducible_and_drawn_only_on_hold_updates() {
        let mut a = Crusher::default();
        assert!(a.configure(4, 3, 1.));
        assert!(a.control(412, 1.));
        assert!(a.control(413, 42.));
        let mut b = a.clone();
        let mut c = a.clone();
        assert!(c.control(413, 43.));
        let mut sum = 0.;
        let mut differences = 0;
        let mut nonzero = 0;
        for _ in 0..16000 {
            let x = a.sample(0.);
            let y = b.sample(0.);
            let z = c.sample(0.);
            assert_eq!(x, y);
            differences += usize::from(x != z);
            nonzero += usize::from(x != 0.);
            sum += x;
            assert!(x.abs() <= 1. / 7.);
            for _ in 0..2 {
                assert_eq!(a.sample(1.), x);
                assert_eq!(b.sample(-1.), y);
                assert_eq!(c.sample(0.), z);
            }
        }
        assert!(differences > 1000 && nonzero > 1000 && sum.abs() / 16000. < 0.002);
        assert!(a.control(412, 0.));
        assert_eq!(a.sample(0.), 0.);
    }
    #[test]
    fn error_feedback_reduces_dc_quantization_bias_and_never_accumulates_overload() {
        let mut c = Crusher::default();
        assert!(c.configure(3, 1, 1.));
        let mut raw = c.clone();
        assert!(c.control(414, 1.));
        let mut sum = 0.;
        let mut raw_sum = 0.;
        for _ in 0..1000 {
            sum += c.sample(0.2);
            raw_sum += raw.sample(0.2);
            assert!(c.error.abs() <= 0.5);
        }
        assert!((sum / 1000. - 0.2).abs() < 1e-6);
        assert!((raw_sum / 1000. - 0.2).abs() > 0.1);
        for _ in 0..1000 {
            assert_eq!(c.sample(100.), 1.);
            assert_eq!(c.sample(-100.), -1.);
        }
        for (id, v) in [
            (409, 2.5),
            (410, 0.),
            (411, 1.1),
            (412, 0.5),
            (413, 65536.),
            (414, 1.1),
            (999, 1.),
        ] {
            assert!(!c.control(id, v));
            assert!(!c.control(id, f64::NAN));
        }
        assert!(c.control(411, 0.));
        assert_eq!(c.sample(0.123), 0.123);
    }
    #[test]
    fn exact_hold_steps_and_signed_quantization() {
        let mut c = Crusher::default();
        assert!(c.configure(3, 3, 1.0));
        assert!(!c.configure(1, 3, 1.0));
        assert!(!c.configure(3, 0, 1.0));
        for (x, want) in [
            (0.2, 1.0 / 3.0),
            (1.0, 1.0 / 3.0),
            (-1.0, 1.0 / 3.0),
            (-0.6, -2.0 / 3.0),
            (0.0, -2.0 / 3.0),
            (0.0, -2.0 / 3.0),
            (10.0, 1.0),
        ] {
            assert_eq!(c.sample(x), want);
        }
        assert!(c.configure(24, 1, 0.0));
        assert_eq!(c.sample(0.123456789), 0.123456789);
    }
}

/// Tape-inspired coloration: finite magnetic memory approximation, biased
/// tanh saturation, and a rate-aware one-pole high-frequency rolloff.
/// This is an original phenomenological model, not an analog circuit emulation.
#[derive(Debug, Clone)]
pub(crate) struct Tape {
    rate: f64,
    drive: crate::ramp::Ramp,
    bias: crate::ramp::Ramp,
    memory_amount: crate::ramp::Ramp,
    tone: crate::ramp::Ramp,
    mix: crate::ramp::Ramp,
    memory: f64,
    memory_alpha: f64,
    filtered: f64,
    tone_alpha: f64,
    last_tone: f64,
}
impl Tape {
    pub(crate) fn new(rate: f64) -> Self {
        use crate::ramp::Ramp;
        Self {
            rate,
            drive: Ramp::new(2.0),
            bias: Ramp::new(0.0),
            memory_amount: Ramp::new(0.2),
            tone: Ramp::new(0.75),
            mix: Ramp::new(1.0),
            memory: 0.0,
            memory_alpha: -(-1.0 / (rate * 0.002)).exp_m1(),
            filtered: 0.0,
            tone_alpha: 0.0,
            last_tone: -1.0,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            100 if (0.1..=20.0).contains(&value) => &mut self.drive,
            101 if (-0.3..=0.3).contains(&value) => &mut self.bias,
            102 if (0.0..=1.0).contains(&value) => &mut self.memory_amount,
            103 if (0.0..=1.0).contains(&value) => &mut self.tone,
            104 if (0.0..=1.0).contains(&value) => &mut self.mix,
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
        let dry = if input.is_finite() {
            input.clamp(-16.0, 16.0)
        } else {
            0.0
        };
        let drive = self.drive.tick();
        let bias = self.bias.tick();
        let memory_amount = self.memory_amount.tick();
        let tone = self.tone.tick();
        let mix = self.mix.tick();
        if tone != self.last_tone {
            let hz = 600.0 * ((self.rate * 0.4).min(16000.0) / 600.0).powf(tone);
            self.tone_alpha = -(-std::f64::consts::TAU * hz / self.rate).exp_m1();
            self.last_tone = tone;
        }
        self.memory += (dry.clamp(-1.0, 1.0) - self.memory) * self.memory_alpha;
        let offset = (drive * bias).tanh();
        let wet = ((drive * (dry + bias + 0.25 * memory_amount * self.memory)).tanh() - offset)
            / (1.0 + offset.abs());
        self.filtered += (wet - self.filtered) * self.tone_alpha;
        (dry * (1.0 - mix) + self.filtered * mix).clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod tape_tests {
    use super::*;
    #[test]
    fn tape_matches_independent_nonlinearity_memory_and_tone_reference() {
        for rate in [8000.0, 48000.0, 384000.0] {
            let mut tape = Tape::new(rate);
            for (id, v) in [
                (100, 3.0),
                (101, 0.15),
                (102, 0.8),
                (103, 0.25),
                (104, 0.75),
            ] {
                assert!(tape.control(id, v, false));
            }
            let alpha = 1.0 - (-1.0 / (rate * 0.002)).exp();
            let hz = 600.0 * ((rate * 0.4).min(16000.0) / 600.0).powf(0.25);
            let beta = 1.0 - (-std::f64::consts::TAU * hz / rate).exp();
            let mut memory = 0.0;
            let mut filtered = 0.0;
            for i in 0..4096 {
                let x = 0.8 * (f64::from(i) * 0.1).sin();
                memory += (x - memory) * alpha;
                let offset = 0.45_f64.tanh();
                let wet =
                    ((3.0 * (x + 0.15 + 0.2 * memory)).tanh() - offset) / (1.0 + offset.abs());
                filtered += (wet - filtered) * beta;
                assert!((tape.sample(x) - (0.25 * x + 0.75 * filtered)).abs() < 1e-11);
            }
        }
    }
    #[test]
    fn tape_memory_creates_tail_and_dry_mix_remains_exact() {
        let mut a = Tape::new(48000.0);
        let mut b = a.clone();
        assert!(a.control(102, 1.0, false));
        assert!(b.control(102, 0.0, false));
        for _ in 0..240 {
            a.sample(0.7);
            b.sample(0.7);
        }
        for _ in 0..48 {
            a.sample(0.0);
            b.sample(0.0);
        }
        assert!(a.sample(0.0) > b.sample(0.0) + 0.01);
        for (id, bad) in [
            (100, 0.0),
            (101, 0.31),
            (102, -0.1),
            (103, 1.1),
            (104, f64::NAN),
            (105, 0.0),
        ] {
            assert!(!a.control(id, bad, false));
        }
        assert!(a.control(104, 0.0, true));
        for _ in 0..240 {
            assert!(a.sample(16.0).abs() <= 16.0);
        }
        assert_eq!(a.sample(-0.125), -0.125);
        assert_eq!(a.sample(f64::NAN), 0.0);
    }
}

/// Independently designed amplifier-style circuit abstraction, not a model
/// of a named amplifier: input highpass, nonlinear drive, three-band tone
/// recombination, level, and parallel mix.
#[derive(Debug, Clone)]
pub(crate) struct Amp {
    rate: f64,
    pre: crate::filter::Crossover,
    low: crate::filter::Crossover,
    high: crate::filter::Crossover,
    controls: [crate::ramp::Ramp; 6],
}
impl Amp {
    pub(crate) fn new(rate: f64) -> Self {
        use crate::{filter::Crossover, ramp::Ramp};
        Self {
            rate,
            pre: Crossover::new(rate, 45.0),
            low: Crossover::new(rate, 300.0),
            high: Crossover::new(rate, 2400.0),
            controls: [
                Ramp::new(2.0),
                Ramp::new(1.0),
                Ramp::new(1.0),
                Ramp::new(1.0),
                Ramp::new(1.0),
                Ramp::new(1.0),
            ],
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let valid = match id {
            105 => (0.1..=20.0).contains(&value),
            106..=109 => (0.0..=2.0).contains(&value),
            110 => (0.0..=1.0).contains(&value),
            _ => false,
        };
        if !valid {
            return false;
        }
        let ramp = &mut self.controls[(id - 105) as usize];
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let dry = if input.is_finite() {
            input.clamp(-16.0, 16.0)
        } else {
            0.0
        };
        let [drive, bass, mid, treble, level, mix] = self.controls.each_mut().map(|r| r.tick());
        let [_, pre] = self.pre.sample(dry, 0.0);
        let wet = (pre * drive).tanh();
        let [l, remainder] = self.low.sample(wet, 0.0);
        let [m, h] = self.high.sample(remainder, 0.0);
        let shaped = (l * bass + m * mid + h * treble) * level;
        (dry * (1.0 - mix) + shaped * mix).clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod amp_tests {
    use super::*;
    #[test]
    fn amp_neutral_tone_reconstructs_driven_highpass_and_tone_weights_match_reference() {
        let rate = 48000.0;
        let mut amp = Amp::new(rate);
        let mut pre = crate::filter::Crossover::new(rate, 45.0);
        for i in 0..4800 {
            let x = 0.7 * (f64::from(i) * 0.07).sin();
            let [_, h] = pre.sample(x, 0.0);
            assert!((amp.sample(x) - (2.0 * h).tanh()).abs() < 1e-12);
        }
        let mut amp = Amp::new(rate);
        let mut pre = crate::filter::Crossover::new(rate, 45.0);
        let mut low = crate::filter::Crossover::new(rate, 300.0);
        let mut high = crate::filter::Crossover::new(rate, 2400.0);
        for (id, v) in [
            (105, 4.0),
            (106, 0.5),
            (107, 1.3),
            (108, 0.2),
            (109, 0.7),
            (110, 0.6),
        ] {
            assert!(amp.control(id, v, false));
        }
        for i in 0..4800 {
            let x = 0.7 * (f64::from(i) * 0.07).sin();
            let [_, p] = pre.sample(x, 0.0);
            let [l, rest] = low.sample((4.0 * p).tanh(), 0.0);
            let [m, h] = high.sample(rest, 0.0);
            assert!(
                (amp.sample(x) - (0.4 * x + 0.6 * 0.7 * (0.5 * l + 1.3 * m + 0.2 * h))).abs()
                    < 1e-12
            );
        }
        for (id, bad) in [
            (105, 0.0),
            (106, 2.1),
            (107, -0.1),
            (109, f64::NAN),
            (110, 1.1),
            (111, 0.0),
        ] {
            assert!(!amp.control(id, bad, false));
        }
        assert!(amp.control(110, 0.0, true));
        for _ in 0..240 {
            amp.sample(0.25);
        }
        assert_eq!(amp.sample(0.125), 0.125);
    }
}

/// Linked controls, independent fixed oversampling histories, and a
/// zero-input bias correction. Dry and wet enter the same decimator to
/// preserve their relative timing in oversampled mode.
#[derive(Debug, Clone)]
pub(crate) struct StereoWaveshaper {
    rate: f64,
    drive: crate::ramp::Ramp,
    mix: crate::ramp::Ramp,
    bias: crate::ramp::Ramp,
    mode: ShapeMode,
    oversampling: [Option<Oversampling>; 2],
}
impl StereoWaveshaper {
    pub(crate) fn new(rate: u32) -> Self {
        let rate = f64::from(rate);
        use crate::ramp::Ramp;
        Self {
            rate,
            drive: Ramp::new(1.),
            mix: Ramp::new(1.),
            bias: Ramp::new(0.),
            mode: ShapeMode::Soft,
            oversampling: std::array::from_fn(|_| Oversampling::new(rate)),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            559 if (0.1..=20.).contains(&value) => &mut self.drive,
            560 if (0. ..=1.).contains(&value) => &mut self.mix,
            561 if (-1. ..=1.).contains(&value) => &mut self.bias,
            562 if !live && (0. ..=4.).contains(&value) && value.fract() == 0. => {
                self.mode = match value as u8 {
                    1 => ShapeMode::Rational,
                    2 => ShapeMode::Cubic,
                    3 => ShapeMode::Arctan,
                    4 => ShapeMode::Fold,
                    _ => ShapeMode::Soft,
                };
                return true;
            }
            563 if !live && (value == 0. || value == 1.) => {
                self.oversampling = std::array::from_fn(|_| {
                    if value == 1. {
                        Oversampling::new(self.rate)
                    } else {
                        None
                    }
                });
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
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let drive = self.drive.tick();
        let mix = self.mix.tick();
        let bias = self.bias.tick();
        let mode = self.mode;
        let zero = shape(mode, drive, 1., bias);
        let curve = |x: f64| {
            let wet = shape(mode, drive, 1., x + bias) - zero;
            x * (1. - mix) + wet * mix
        };
        std::array::from_fn(|i| {
            let x = input[i].clamp(-16., 16.);
            let y = if let Some(o) = self.oversampling[i].as_mut() {
                o.sample(x, curve)
            } else {
                curve(x)
            };
            y.clamp(-16., 16.)
        })
    }
}
#[cfg(test)]
mod stereo_waveshaper_tests {
    use super::*;
    #[test]
    fn independent_channels_bias_correction_rate_policy_and_direct_endpoints() {
        for rate in [8000, 48000, 96000, 192000, 384000] {
            let mut s = StereoWaveshaper::new(rate);
            let factor = if rate <= 48000 {
                4
            } else if rate <= 96000 {
                2
            } else {
                1
            };
            assert_eq!(s.oversampling[0].as_ref().map_or(1, |o| o.factor), factor);
            for (id, v) in [(559, 4.), (560, 0.75), (561, 0.2), (562, 0.)] {
                assert!(s.control(id, v, false));
            }
            for _ in 0..128 {
                s.sample([0.25, 0.]);
            }
            let want = 0.25 * 0.25 + 0.75 * ((4_f64 * 0.45).tanh() - (4_f64 * 0.2).tanh());
            let y = s.sample([0.25, 0.]);
            assert!((y[0] - want).abs() < 1e-12);
            assert_eq!(y[1], 0.);
            assert!(s.control(563, 0., false));
            assert!(s.control(560, 1., false));
            for mode in 0..=4 {
                assert!(s.control(562, f64::from(mode), false));
                assert_eq!(s.sample([0., 0.]), [0., 0.]);
                let expected = |x: f64| {
                    let a = 4. * x;
                    match mode {
                        0 => a.tanh(),
                        1 => a / (1. + a.abs()),
                        2 => {
                            let c = a.clamp(-1.5, 1.5);
                            c * (1. - 4. * c * c / 27.)
                        }
                        3 => std::f64::consts::FRAC_2_PI * (std::f64::consts::FRAC_PI_2 * a).atan(),
                        _ => 1. - ((a + 1.).rem_euclid(4.) - 2.).abs(),
                    }
                };
                let y = s.sample([0.25, -0.1]);
                assert!((y[0] - (expected(0.45) - expected(0.2))).abs() < 1e-12);
                assert!((y[1] - (expected(0.1) - expected(0.2))).abs() < 1e-12);
            }
            assert!(s.control(560, 0., true));
            for _ in 0..rate / 200 {
                s.sample([0.25, -0.125]);
            }
            assert_eq!(s.sample([0.25, -0.125]), [0.25, -0.125]);
            for (id, v) in [
                (559, 0.),
                (560, 1.1),
                (561, 1.1),
                (562, 1.5),
                (563, 0.5),
                (999, 0.),
            ] {
                assert!(!s.control(id, v, false));
                assert!(!s.control(id, f64::NAN, true));
            }
            assert!(!s.control(562, 1., true));
            assert!(!s.control(563, 1., true));
        }
    }
}
