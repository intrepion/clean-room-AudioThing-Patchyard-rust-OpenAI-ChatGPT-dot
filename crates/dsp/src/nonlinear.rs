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
    levels: f64,
    period: u16,
    remaining: u16,
    held: f64,
    mix: f64,
}
impl Default for Crusher {
    fn default() -> Self {
        Self {
            levels: 127.0,
            period: 4,
            remaining: 0,
            held: 0.0,
            mix: 1.0,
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
        self.levels = f64::from((1u32 << (bits - 1)) - 1);
        self.period = period;
        self.remaining = 0;
        self.mix = mix;
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let dry = input.clamp(-16.0, 16.0);
        if self.remaining == 0 {
            self.held = (dry.clamp(-1.0, 1.0) * self.levels).round() / self.levels;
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
