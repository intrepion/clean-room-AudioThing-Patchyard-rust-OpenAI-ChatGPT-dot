//! Bounded real-input overlap-add transform. Periodic square-root Hann
//! windows and a half-frame hop give exact reconstruction after fixed latency.
use crate::convolution::{Complex, ZERO, transform};
pub const STFT_SIZE: usize = 1024;
pub const STFT_HOP: usize = STFT_SIZE / 2;
pub const STFT_LATENCY_FRAMES: usize = STFT_SIZE;
#[derive(Debug, Clone)]
pub struct Stft {
    history: [f64; STFT_SIZE],
    window: [f64; STFT_SIZE],
    twiddles: [Complex; STFT_HOP],
    bins: [Complex; STFT_SIZE],
    overlap: [f64; STFT_HOP],
    output: [f64; STFT_HOP],
    cursor: usize,
    frame: usize,
}
impl Default for Stft {
    fn default() -> Self {
        Self::new()
    }
}
impl Stft {
    pub fn new() -> Self {
        Self {
            history: [0.; STFT_SIZE],
            window: std::array::from_fn(|i| {
                (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / STFT_SIZE as f64).cos()).sqrt()
            }),
            twiddles: std::array::from_fn(|i| {
                let (im, re) = (-std::f64::consts::TAU * i as f64 / STFT_SIZE as f64).sin_cos();
                Complex { re, im }
            }),
            bins: [ZERO; STFT_SIZE],
            overlap: [0.; STFT_HOP],
            output: [0.; STFT_HOP],
            cursor: 0,
            frame: 0,
        }
    }
    pub fn reset(&mut self) {
        self.history.fill(0.);
        self.bins.fill(ZERO);
        self.overlap.fill(0.);
        self.output.fill(0.);
        self.cursor = 0;
        self.frame = 0;
    }
    pub fn sample(&mut self, input: f64) -> f64 {
        self.sample_with(input, |_| {})
    }
    fn advance_analysis(&mut self, input: f64) -> bool {
        let dry = if input.is_finite() {
            input.clamp(-16., 16.)
        } else {
            0.
        };
        self.history[self.cursor] = dry;
        self.cursor = (self.cursor + 1) % STFT_SIZE;
        self.frame += 1;
        if self.frame != STFT_HOP {
            return false;
        }
        self.frame = 0;
        for (i, bin) in self.bins.iter_mut().enumerate() {
            *bin = Complex {
                re: self.history[(self.cursor + i) % STFT_SIZE] * self.window[i],
                im: 0.,
            };
        }
        transform(&mut self.bins, &self.twiddles, false);
        true
    }
    fn analyze_sample(&mut self, input: f64) {
        self.advance_analysis(input);
    }
    pub(crate) fn sample_with(
        &mut self,
        input: f64,
        mut process: impl FnMut(&mut [Complex; STFT_SIZE]),
    ) -> f64 {
        let value = self.output[self.frame];
        if self.advance_analysis(input) {
            process(&mut self.bins);
            transform(&mut self.bins, &self.twiddles, true);
            for i in 0..STFT_HOP {
                self.output[i] = self.bins[i].re * self.window[i] + self.overlap[i];
                self.overlap[i] = self.bins[i + STFT_HOP].re * self.window[i + STFT_HOP];
            }
        }
        value
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stft_reconstructs_fixed_latency_dc_impulse_and_numeric_probes() {
        let input: Vec<_> = (0usize..STFT_SIZE * 5)
            .map(|i| match i {
                0 => 1.,
                1..=1023 => 0.,
                1024..=2047 => 0.25,
                2048..=3071 => {
                    if i.is_multiple_of(2) {
                        0.5
                    } else {
                        -0.5
                    }
                }
                _ => {
                    ((i.wrapping_mul(1664525).wrapping_add(1013904223) >> 8) & 0xffff) as f64
                        / 32768.
                        - 1.
                }
            })
            .collect();
        let mut a = Stft::new();
        let mut b = Stft::default();
        let mut hops = 0;
        for i in 0..input.len() + STFT_SIZE {
            let x = input.get(i).copied().unwrap_or(0.);
            let expected = i
                .checked_sub(STFT_LATENCY_FRAMES)
                .and_then(|j| input.get(j))
                .copied()
                .unwrap_or(0.);
            let y = a.sample(x);
            let z = b.sample_with(x, |bins| {
                hops += 1;
                for bin in bins {
                    bin.re *= 0.5;
                    bin.im *= 0.5;
                }
            });
            assert!((y - expected).abs() < 2e-12, "{i}: {y} vs {expected}");
            assert!((z - 0.5 * expected).abs() < 2e-12);
        }
        assert_eq!(hops, (input.len() + STFT_SIZE) / STFT_HOP);
        a.reset();
        for _ in 0..STFT_SIZE * 2 {
            assert_eq!(a.sample(f64::NAN), 0.);
        }
    }
}

/// Fixed-latency stereo frequency-domain pass/reject filter. Real-signal
/// conjugate bins share the same precomputed scalar weight.
#[derive(Debug, Clone)]
pub(crate) struct StereoSpectralBand {
    rate: f64,
    low: f64,
    high: f64,
    transition: f64,
    reject: bool,
    weights: [f64; STFT_SIZE],
    stft: [Box<Stft>; 2],
    dry: [[f64; 2]; STFT_SIZE],
    cursor: usize,
    mix: crate::ramp::Ramp,
}
impl StereoSpectralBand {
    pub(crate) fn storage_bytes() -> usize {
        std::mem::size_of::<Self>() + 2 * std::mem::size_of::<Stft>()
    }

    pub(crate) fn new(rate: f64) -> Self {
        Self {
            rate,
            low: 0.,
            high: 192000.,
            transition: 0.,
            reject: false,
            weights: [1.; STFT_SIZE],
            stft: std::array::from_fn(|_| Box::new(Stft::new())),
            dry: [[0.; 2]; STFT_SIZE],
            cursor: 0,
            mix: crate::ramp::Ramp::new(1.),
        }
    }
    fn update(&mut self) {
        let low = self.low.min(self.high).min(self.rate / 2.);
        let high = self.low.max(self.high).min(self.rate / 2.);
        for (i, w) in self.weights.iter_mut().enumerate() {
            let hz = i.min(STFT_SIZE - i) as f64 * self.rate / STFT_SIZE as f64;
            let pass = if self.transition == 0. {
                if (low..=high).contains(&hz) { 1. } else { 0. }
            } else {
                ((hz - low + self.transition * 0.5) / self.transition).clamp(0., 1.)
                    * ((high - hz + self.transition * 0.5) / self.transition).clamp(0., 1.)
            };
            *w = if self.reject { 1. - pass } else { pass };
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            604 if !live && (0.0..=192000.).contains(&value) => self.low = value,
            605 if !live && (0.0..=192000.).contains(&value) => self.high = value,
            606 if !live && (0.0..=4000.).contains(&value) => self.transition = value,
            607 if !live && (value == 0. || value == 1.) => self.reject = value == 1.,
            608 if (0.0..=1.).contains(&value) => {
                if live {
                    self.mix.target(value, self.rate);
                } else {
                    self.mix.set_now(value);
                }
                return true;
            }
            _ => return false,
        }
        self.update();
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let input = input.map(|x| {
            if x.is_finite() {
                x.clamp(-16., 16.)
            } else {
                0.
            }
        });
        let dry = self.dry[self.cursor];
        self.dry[self.cursor] = input;
        self.cursor = (self.cursor + 1) % STFT_SIZE;
        let mix = self.mix.tick();
        let weights = &self.weights;
        std::array::from_fn(|c| {
            let wet = self.stft[c].sample_with(input[c], |bins| {
                for (bin, &w) in bins.iter_mut().zip(weights) {
                    bin.re *= w;
                    bin.im *= w;
                }
            });
            (dry[c] * (1. - mix) + wet * mix).clamp(-16., 16.)
        })
    }
}
#[cfg(test)]
mod band_tests {
    use super::*;
    #[test]
    fn stereo_spectral_band_identity_isolation_and_reject_complement() {
        let mut p = StereoSpectralBand::new(48000.);
        for i in 0..STFT_SIZE * 3 {
            let x = if i == 0 { [0.5, -0.25] } else { [0.; 2] };
            let y = p.sample(x);
            let expected = if i == STFT_LATENCY_FRAMES {
                [0.5, -0.25]
            } else {
                [0.; 2]
            };
            assert!((y[0] - expected[0]).abs() < 1e-12);
            assert!((y[1] - expected[1]).abs() < 1e-12);
        }
        let mut pass = StereoSpectralBand::new(48000.);
        let mut reject = StereoSpectralBand::new(48000.);
        for f in [&mut pass, &mut reject] {
            assert!(f.control(604, 500., false));
            assert!(f.control(605, 1100., false));
        }
        assert!(reject.control(607, 1., false));
        let mut power = [0.; 2];
        let mut rejected = [0.; 2];
        for i in 0..STFT_SIZE * 8 {
            let x = [
                (std::f64::consts::TAU * 16. * i as f64 / STFT_SIZE as f64).sin(),
                (std::f64::consts::TAU * 200. * i as f64 / STFT_SIZE as f64).sin(),
            ];
            let a = pass.sample(x);
            let b = reject.sample(x);
            if i >= STFT_SIZE * 4 {
                for c in 0..2 {
                    power[c] += a[c] * a[c];
                    rejected[c] += b[c] * b[c];
                }
            }
        }
        assert!(power[0] > 1900.);
        assert!(power[1] < 0.1);
        assert!(rejected[0] < 0.1);
        assert!(rejected[1] > 1900.);
        assert!(!pass.control(604, 1., true));
        assert!(!pass.control(607, 0.5, false));
        assert!(pass.control(608, 0., false));
        let mut dry = StereoSpectralBand::new(48000.);
        assert!(dry.control(608, 0., false));
        for i in 0..STFT_SIZE * 2 {
            let x = if i == 4 { [0.25, -0.125] } else { [0.; 2] };
            assert_eq!(
                dry.sample(x),
                if i == STFT_SIZE + 4 {
                    [0.25, -0.125]
                } else {
                    [0.; 2]
                }
            );
        }
    }
}

/// Independent per-channel spectral gate using window-coherent amplitude.
#[derive(Debug, Clone)]
pub(crate) struct StereoSpectralGate {
    rate: f64,
    threshold: f64,
    floor: f64,
    opening: f64,
    closing: f64,
    coherent_sum: f64,
    stft: [Box<Stft>; 2],
    gains: [[f64; STFT_HOP + 1]; 2],
    dry: [[f64; 2]; STFT_SIZE],
    cursor: usize,
    mix: crate::ramp::Ramp,
}
impl StereoSpectralGate {
    pub(crate) fn storage_bytes() -> usize {
        std::mem::size_of::<Self>() + 2 * std::mem::size_of::<Stft>()
    }

    pub(crate) fn new(rate: f64) -> Self {
        let stft = std::array::from_fn::<_, 2, _>(|_| Box::new(Stft::new()));
        let coherent_sum = stft[0].window.iter().sum();
        let coeff = |ms: f64| (-1000. * STFT_HOP as f64 / (rate * ms)).exp();
        Self {
            rate,
            threshold: 0.001,
            floor: 0.001,
            opening: coeff(10.),
            closing: coeff(100.),
            coherent_sum,
            stft,
            gains: [[1.; STFT_HOP + 1]; 2],
            dry: [[0.; 2]; STFT_SIZE],
            cursor: 0,
            mix: crate::ramp::Ramp::new(1.),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            609 if !live && (-90.0..=0.).contains(&value) => {
                self.threshold = 10_f64.powf(value / 20.)
            }
            610 if !live && (-90.0..=0.).contains(&value) => self.floor = 10_f64.powf(value / 20.),
            611 | 612 if !live && (0.0..=2000.).contains(&value) => {
                let c = if value == 0. {
                    0.
                } else {
                    (-1000. * STFT_HOP as f64 / (self.rate * value)).exp()
                };
                if id == 611 {
                    self.opening = c;
                } else {
                    self.closing = c;
                }
            }
            613 if (0.0..=1.).contains(&value) => {
                if live {
                    self.mix.target(value, self.rate);
                } else {
                    self.mix.set_now(value);
                }
            }
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let input = input.map(|x| {
            if x.is_finite() {
                x.clamp(-16., 16.)
            } else {
                0.
            }
        });
        let dry = self.dry[self.cursor];
        self.dry[self.cursor] = input;
        self.cursor = (self.cursor + 1) % STFT_SIZE;
        let mix = self.mix.tick();
        let threshold = self.threshold;
        let floor = self.floor;
        let sum = self.coherent_sum;
        let open = self.opening;
        let close = self.closing;
        std::array::from_fn(|c| {
            let gain = &mut self.gains[c];
            let wet = self.stft[c].sample_with(input[c], |bins| {
                for i in 0..=STFT_HOP {
                    let bin = bins[i];
                    let factor = if i == 0 || i == STFT_HOP { 1. } else { 2. };
                    let magnitude = bin.re.hypot(bin.im) * factor / sum;
                    let target = if magnitude >= threshold { 1. } else { floor };
                    let smoothing = if target > gain[i] { open } else { close };
                    gain[i] = target + (gain[i] - target) * smoothing;
                }
                for (i, bin) in bins.iter_mut().enumerate() {
                    let g = gain[i.min(STFT_SIZE - i)];
                    bin.re *= g;
                    bin.im *= g;
                }
            });
            (dry[c] * (1. - mix) + wet * mix).clamp(-16., 16.)
        })
    }
}
#[cfg(test)]
mod gate_tests {
    use super::*;
    #[test]
    fn spectral_gate_floor_is_independent_and_latency_aligned() {
        let mut g = StereoSpectralGate::new(48000.);
        assert!(g.control(609, -20., false));
        assert!(g.control(610, -40., false));
        assert!(g.control(611, 0., false));
        assert!(g.control(612, 0., false));
        let mut sum = [0.; 2];
        for i in 0..STFT_SIZE * 8 {
            let y = g.sample([0.5, 0.001]);
            if i >= STFT_SIZE * 4 {
                for c in 0..2 {
                    sum[c] += y[c] * y[c];
                }
            }
        }
        let rms = sum.map(|x| (x / (STFT_SIZE * 4) as f64).sqrt());
        assert!(rms[0] > 0.4);
        assert!((rms[1] - 0.00001).abs() < 1e-12);
        assert!(g.control(611, 20., false));
        assert!(g.opening > 0. && g.opening < 1.);
        assert!(g.control(612, 50., false));
        assert!(g.closing > g.opening);
        assert!(!g.control(609, 1., false));
        assert!(!g.control(612, -1., false));
        assert!(!g.control(609, -30., true));
        assert!(g.control(613, 0., false));
        let mut d = StereoSpectralGate::new(96000.);
        assert!(d.control(613, 0., false));
        for i in 0..STFT_SIZE * 2 {
            assert_eq!(
                d.sample(if i == 0 { [0.5, -0.25] } else { [0.; 2] }),
                if i == STFT_SIZE {
                    [0.5, -0.25]
                } else {
                    [0.; 2]
                }
            );
        }
    }
}

/// Stereo A/B magnitude morph with explicit phase reference. The B channel
/// performs analysis only, avoiding an unused inverse transform.
#[derive(Debug, Clone)]
pub(crate) struct StereoSpectralMorph {
    rate: f64,
    a: [Box<Stft>; 2],
    b: [Box<Stft>; 2],
    dry: [[f64; 2]; STFT_SIZE],
    cursor: usize,
    blend: crate::ramp::Ramp,
    mix: crate::ramp::Ramp,
    b_phase: bool,
}
impl StereoSpectralMorph {
    pub(crate) fn storage_bytes() -> usize {
        std::mem::size_of::<Self>() + 4 * std::mem::size_of::<Stft>()
    }

    pub(crate) fn new(rate: f64) -> Self {
        Self {
            rate,
            a: std::array::from_fn(|_| Box::new(Stft::new())),
            b: std::array::from_fn(|_| Box::new(Stft::new())),
            dry: [[0.; 2]; STFT_SIZE],
            cursor: 0,
            blend: crate::ramp::Ramp::new(0.),
            mix: crate::ramp::Ramp::new(1.),
            b_phase: false,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            614 | 616 if (0.0..=1.).contains(&value) => {
                let r = if id == 614 {
                    &mut self.blend
                } else {
                    &mut self.mix
                };
                if live {
                    r.target(value, self.rate);
                } else {
                    r.set_now(value);
                }
                true
            }
            615 if !live && (value == 0. || value == 1.) => {
                self.b_phase = value == 1.;
                true
            }
            _ => false,
        }
    }
    pub(crate) fn sample(&mut self, a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
        let a = a.map(|x| {
            if x.is_finite() {
                x.clamp(-16., 16.)
            } else {
                0.
            }
        });
        let dry = self.dry[self.cursor];
        self.dry[self.cursor] = a;
        self.cursor = (self.cursor + 1) % STFT_SIZE;
        let blend = self.blend.tick();
        let mix = self.mix.tick();
        let phase = self.b_phase;
        std::array::from_fn(|c| {
            self.b[c].analyze_sample(b[c]);
            let modulator = &self.b[c].bins;
            let wet = self.a[c].sample_with(a[c], |bins| {
                if blend == 0. && !phase {
                    return;
                }
                for (bin, &other) in bins.iter_mut().zip(modulator) {
                    let ma = bin.re.hypot(bin.im);
                    let mb = other.re.hypot(other.im);
                    let magnitude = ma * (1. - blend) + mb * blend;
                    let (preferred, pm, fallback, fm) = if phase {
                        (other, mb, *bin, ma)
                    } else {
                        (*bin, ma, other, mb)
                    };
                    let (reference, len) = if pm > 1e-12 {
                        (preferred, pm)
                    } else {
                        (fallback, fm)
                    };
                    *bin = if len > 1e-12 {
                        let gain = magnitude / len;
                        Complex {
                            re: reference.re * gain,
                            im: reference.im * gain,
                        }
                    } else {
                        ZERO
                    };
                }
                bins[0].im = 0.;
                bins[STFT_HOP].im = 0.;
            });
            (dry[c] * (1. - mix) + wet * mix).clamp(-16., 16.)
        })
    }
}
#[cfg(test)]
mod morph_tests {
    use super::*;
    #[test]
    fn morph_magnitude_and_phase_reference_are_independent() {
        for (blend, phase, expected) in [
            (0., 0., 0.5),
            (0.5, 0., 0.375),
            (1., 0., 0.25),
            (1., 1., -0.25),
        ] {
            let mut m = StereoSpectralMorph::new(48000.);
            assert!(m.control(614, blend, false));
            assert!(m.control(615, phase, false));
            for i in 0..STFT_SIZE * 5 {
                let y = m.sample([0.5, -0.5], [-0.25, 0.25]);
                if i >= STFT_SIZE * 3 {
                    assert!((y[0] - expected).abs() < 1e-10);
                    assert!((y[1] + expected).abs() < 1e-10);
                }
            }
        }
        let mut m = StereoSpectralMorph::new(48000.);
        assert!(m.control(614, 1., false));
        for i in 0..STFT_SIZE * 5 {
            let y = m.sample([0.; 2], [0.25, -0.25]);
            if i >= STFT_SIZE * 3 {
                assert!((y[0] - 0.25).abs() < 1e-10);
                assert!((y[1] + 0.25).abs() < 1e-10);
            }
        }
        assert!(!m.control(615, 0.5, false));
        assert!(!m.control(615, 1., true));
        assert!(m.control(616, 0., true));
    }
}

const VOCODER_BANDS: usize = 16;
/// A fixed log-spaced resonator bank: mono modulator envelopes multiply
/// independent stereo carrier bands. No external speech or recordings needed.
#[derive(Debug, Clone)]
pub(crate) struct StereoVocoder {
    rate: f64,
    count: usize,
    low: f64,
    high: f64,
    q: f64,
    attack: f64,
    release: f64,
    norm: f64,
    mix: crate::ramp::Ramp,
    modulator: [crate::filter::Filter; VOCODER_BANDS],
    carrier: [[crate::filter::Filter; VOCODER_BANDS]; 2],
    env: [f64; VOCODER_BANDS],
}
impl StereoVocoder {
    pub(crate) fn new(rate: f64) -> Self {
        use crate::filter::{Filter, FilterMode};
        let mut s = Self {
            rate,
            count: 8,
            low: 80.,
            high: 8000.,
            q: 4.,
            attack: (-1000. / (rate * 10.)).exp(),
            release: (-1000. / (rate * 100.)).exp(),
            norm: 1.,
            mix: crate::ramp::Ramp::new(1.),
            modulator: std::array::from_fn(|_| Filter::new(rate, FilterMode::Resonator)),
            carrier: std::array::from_fn(|_| {
                std::array::from_fn(|_| Filter::new(rate, FilterMode::Resonator))
            }),
            env: [0.; VOCODER_BANDS],
        };
        s.update();
        s
    }
    fn update(&mut self) {
        use crate::filter::{Filter, FilterMode};
        let low = self.low.min(self.high).min(0.45 * self.rate);
        let high = self.low.max(self.high).min(0.45 * self.rate);
        self.norm = 1. / (self.count as f64).sqrt();
        self.env.fill(0.);
        for i in 0..self.count {
            let hz = low * (high / low).powf(i as f64 / (self.count - 1) as f64);
            let mut f = Filter::new(self.rate, FilterMode::Resonator);
            f.set_cutoff(hz);
            f.set_resonance(self.q);
            self.modulator[i] = f.clone();
            self.carrier[0][i] = f.clone();
            self.carrier[1][i] = f;
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            617 if !live && (value == 0. || value == 1.) => {
                self.count = if value == 1. { 16 } else { 8 }
            }
            618 if !live && (80.0..=16000.).contains(&value) => self.low = value,
            619 if !live && (80.0..=16000.).contains(&value) => self.high = value,
            620 if !live && (0.5..=12.).contains(&value) => self.q = value,
            621 | 622 if !live && (0.0..=2000.).contains(&value) => {
                let c = if value == 0. {
                    0.
                } else {
                    (-1000. / (self.rate * value)).exp()
                };
                if id == 621 {
                    self.attack = c;
                } else {
                    self.release = c;
                }
                return true;
            }
            623 if (0.0..=1.).contains(&value) => {
                if live {
                    self.mix.target(value, self.rate);
                } else {
                    self.mix.set_now(value);
                }
                return true;
            }
            _ => return false,
        }
        self.update();
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], modulator: f64) -> [f64; 2] {
        let clean = |x: f64| {
            if x.is_finite() {
                x.clamp(-16., 16.)
            } else {
                0.
            }
        };
        let input = input.map(clean);
        let m = clean(modulator);
        let mix = self.mix.tick();
        let mut sum = [0.; 2];
        for i in 0..self.count {
            let x = self.modulator[i].sample(m, 0.).abs().min(1.);
            let e = self.env[i];
            let c = if x > e { self.attack } else { self.release };
            self.env[i] = (x + (e - x) * c).clamp(0., 1.);
            for ch in 0..2 {
                sum[ch] += self.carrier[ch][i].sample(input[ch], 0.) * self.env[i];
            }
        }
        std::array::from_fn(|c| (input[c] * (1. - mix) + sum[c] * self.norm * mix).clamp(-16., 16.))
    }
}
#[cfg(test)]
mod vocoder_tests {
    use super::*;
    #[test]
    fn vocoder_modulator_envelope_controls_stereo_carrier_and_releases() {
        let mut v = StereoVocoder::new(48000.);
        assert!(v.control(617, 1., false));
        assert!(v.control(618, 500., false));
        assert!(v.control(619, 4000., false));
        assert!(v.control(620, 6., false));
        assert!(v.control(621, 0., false));
        assert!(v.control(622, 10., false));
        let tone = |i: usize| (std::f64::consts::TAU * 500. * i as f64 / 48000.).sin();
        for i in 0..2048 {
            let x = tone(i);
            assert_eq!(v.sample([x, -x], 0.), [0.; 2]);
        }
        let mut energy = 0.;
        for i in 2048..8192 {
            let x = tone(i);
            let y = v.sample([x, -x], x);
            assert!((y[0] + y[1]).abs() < 1e-12);
            if i > 4096 {
                energy += y[0] * y[0];
            }
        }
        assert!(energy > 10.);
        let mut last = 0.;
        for i in 8192..24000 {
            let x = tone(i);
            let y = v.sample([x, -x], 0.);
            if i > 23000 {
                last += y[0] * y[0];
            }
        }
        assert!(last < energy * 1e-6);
        assert!(v.control(623, 0., false));
        assert_eq!(v.sample([0.5, -0.25], 1.), [0.5, -0.25]);
        assert!(!v.control(617, 0.5, false));
        assert!(!v.control(620, 13., false));
        assert!(!v.control(618, 100., true));
    }
}

/// Selectively retain one authored spectral range on a shared rising gate.
/// Outside the range, each original channel's live spectrum is untouched.
#[derive(Debug, Clone)]
pub(crate) struct StereoSpectralHold {
    rate: f64,
    low: f64,
    high: f64,
    release_ms: f64,
    mask: [bool; STFT_SIZE],
    mix: crate::ramp::Ramp,
    stft: [Box<Stft>; 2],
    last: [Box<[Complex]>; 2],
    held: [Box<[Complex]>; 2],
    advance: [Box<[Complex]>; 2],
    dry: Box<[[f64; 2]]>,
    cursor: usize,
    high_gate: bool,
    pending: bool,
    weight: f64,
}
impl StereoSpectralHold {
    pub(crate) fn storage_bytes() -> usize {
        std::mem::size_of::<Self>()
            + 2 * std::mem::size_of::<Stft>()
            + 6 * STFT_SIZE * std::mem::size_of::<Complex>()
            + STFT_SIZE * std::mem::size_of::<[f64; 2]>()
    }
    pub(crate) fn new(rate: f64) -> Self {
        let mut s = Self {
            rate,
            low: 500.,
            high: 2000.,
            release_ms: 100.,
            mask: [false; STFT_SIZE],
            mix: crate::ramp::Ramp::new(1.),
            stft: std::array::from_fn(|_| Box::new(Stft::new())),
            last: std::array::from_fn(|_| vec![ZERO; STFT_SIZE].into_boxed_slice()),
            held: std::array::from_fn(|_| vec![ZERO; STFT_SIZE].into_boxed_slice()),
            advance: std::array::from_fn(|_| vec![ZERO; STFT_SIZE].into_boxed_slice()),
            dry: vec![[0.; 2]; STFT_SIZE].into_boxed_slice(),
            cursor: 0,
            high_gate: false,
            pending: false,
            weight: 0.,
        };
        s.update_mask();
        s
    }
    fn update_mask(&mut self) {
        let low = self.low.min(self.high).min(self.rate / 2.);
        let high = self.low.max(self.high).min(self.rate / 2.);
        for (i, m) in self.mask.iter_mut().enumerate() {
            let hz = i.min(STFT_SIZE - i) as f64 * self.rate / STFT_SIZE as f64;
            *m = (low..=high).contains(&hz);
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            624 if !live && (0.0..=192000.).contains(&value) => {
                self.low = value;
                self.update_mask();
                true
            }
            625 if !live && (0.0..=192000.).contains(&value) => {
                self.high = value;
                self.update_mask();
                true
            }
            626 if !live && (10.0..=2000.).contains(&value) => {
                self.release_ms = value;
                true
            }
            627 if (0.0..=1.).contains(&value) => {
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
    pub(crate) fn sample(&mut self, input: [f64; 2], gate: f64) -> [f64; 2] {
        let input = input.map(|x| {
            if x.is_finite() {
                x.clamp(-16., 16.)
            } else {
                0.
            }
        });
        let high = gate.is_finite() && gate >= 0.5;
        if high && !self.high_gate {
            self.pending = true;
        }
        if !high {
            self.pending = false;
        }
        self.high_gate = high;
        let hop = self.stft[0].frame + 1 == STFT_HOP;
        let capture = hop && self.pending && high;
        if capture {
            self.weight = 1.;
        } else if hop && !high {
            self.weight =
                (self.weight - STFT_HOP as f64 * 1000. / (self.rate * self.release_ms)).max(0.);
        }
        let weight = self.weight;
        let mask = &self.mask;
        let mix = self.mix.tick();
        let dry = self.dry[self.cursor];
        self.dry[self.cursor] = input;
        self.cursor = (self.cursor + 1) % STFT_SIZE;
        let wet = std::array::from_fn::<_, 2, _>(|c| {
            let last = &mut self.last[c];
            let held = &mut self.held[c];
            let advance = &mut self.advance[c];
            self.stft[c].sample_with(input[c], |bins| {
                for (i, bin) in bins.iter_mut().enumerate() {
                    let original = *bin;
                    if capture && mask[i] {
                        held[i] = original;
                        let ratio = original.mul(Complex {
                            re: last[i].re,
                            im: -last[i].im,
                        });
                        let len = ratio.re.hypot(ratio.im);
                        advance[i] = if len > 1e-12 {
                            Complex {
                                re: ratio.re / len,
                                im: ratio.im / len,
                            }
                        } else {
                            Complex {
                                re: if i.is_multiple_of(2) { 1. } else { -1. },
                                im: 0.,
                            }
                        };
                    }
                    last[i] = original;
                    if mask[i] && weight > 0. {
                        *bin = Complex {
                            re: original.re * (1. - weight) + held[i].re * weight,
                            im: original.im * (1. - weight) + held[i].im * weight,
                        };
                        held[i] = held[i].mul(advance[i]);
                    }
                }
                bins[0].im = 0.;
                bins[STFT_HOP].im = 0.;
            })
        });
        if capture {
            self.pending = false;
        }
        std::array::from_fn(|c| (dry[c] * (1. - mix) + wet[c] * mix).clamp(-16., 16.))
    }
}
#[cfg(test)]
mod hold_tests {
    use super::*;
    #[test]
    fn hold_preserves_only_selected_band_while_other_bins_follow_live() {
        let mut h = StereoSpectralHold::new(48000.);
        assert!(h.control(624, 500., false));
        assert!(h.control(625, 1000., false));
        assert!(h.control(626, 10., false));
        let wave =
            |k: f64, i: usize| (std::f64::consts::TAU * k * i as f64 / STFT_SIZE as f64).sin();
        for i in 0..STFT_SIZE * 5 {
            let x = 0.4 * wave(16., i) + 0.2 * wave(200., i);
            h.sample([x, -x], if i >= STFT_SIZE * 4 { 1. } else { 0. });
        }
        let mut low = 0.;
        let mut high = 0.;
        for i in STFT_SIZE * 5..STFT_SIZE * 11 {
            let x = 0.2 * wave(200., i);
            let y = h.sample([x, -x], 1.);
            assert!((y[0] + y[1]).abs() < 1e-10);
            if i >= STFT_SIZE * 7 {
                low += y[0] * wave(16., i);
                high += y[0] * wave(200., i);
            }
        }
        assert!(low.abs() > 700.);
        assert!(high.abs() > 350.);
        let mut released = 0.;
        for i in STFT_SIZE * 11..STFT_SIZE * 15 {
            let y = h.sample([0.; 2], 0.);
            if i >= STFT_SIZE * 13 {
                released += y[0] * y[0];
            }
        }
        assert!(released < 1e-8);
        assert!(!h.control(624, 100., true));
        assert!(!h.control(626, 0., false));
        assert!(h.control(627, 0., true));
    }
}

/// Integer-bin frequency displacement. It is not pitch transposition:
/// near-edge, DC, and Nyquist bins are discarded for nonzero displacement.
#[derive(Debug, Clone)]
pub(crate) struct StereoSpectralShift {
    rate: f64,
    shift: i32,
    hop: u64,
    mix: crate::ramp::Ramp,
    stft: [Box<Stft>; 2],
    scratch: [[Complex; STFT_SIZE]; 2],
    dry: [[f64; 2]; STFT_SIZE],
    cursor: usize,
}
impl StereoSpectralShift {
    pub(crate) fn storage_bytes() -> usize {
        std::mem::size_of::<Self>() + 2 * std::mem::size_of::<Stft>()
    }

    pub(crate) fn new(rate: f64) -> Self {
        Self {
            rate,
            shift: 0,
            hop: 0,
            mix: crate::ramp::Ramp::new(1.),
            stft: std::array::from_fn(|_| Box::new(Stft::new())),
            scratch: [[ZERO; STFT_SIZE]; 2],
            dry: [[0.; 2]; STFT_SIZE],
            cursor: 0,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            628 if !live && (-64.0..=64.).contains(&value) && value.fract() == 0. => {
                self.shift = value as i32;
                true
            }
            629 if (0.0..=1.).contains(&value) => {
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
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let input = input.map(|x| {
            if x.is_finite() {
                x.clamp(-16., 16.)
            } else {
                0.
            }
        });
        let dry = self.dry[self.cursor];
        self.dry[self.cursor] = input;
        self.cursor = (self.cursor + 1) % STFT_SIZE;
        let shift = self.shift;
        let mix = self.mix.tick();
        let hop = self.stft[0].frame + 1 == STFT_HOP;
        // A half-frame hop advances a shift of an odd bin by pi.
        let sign = if (shift & 1) == 0 || self.hop.is_multiple_of(2) {
            1.
        } else {
            -1.
        };
        let wet = std::array::from_fn::<_, 2, _>(|c| {
            let scratch = &mut self.scratch[c];
            self.stft[c].sample_with(input[c], |bins| {
                if shift == 0 {
                    return;
                }
                *scratch = *bins;
                bins.fill(ZERO);
                for (k, bin) in scratch.iter().enumerate().take(STFT_HOP).skip(1) {
                    let target = k as i32 + shift;
                    if target <= 0 || target >= STFT_HOP as i32 {
                        continue;
                    }
                    let target = target as usize;
                    bins[target] = Complex {
                        re: bin.re * sign,
                        im: bin.im * sign,
                    };
                    bins[STFT_SIZE - target] = Complex {
                        re: bin.re * sign,
                        im: -bin.im * sign,
                    };
                }
            })
        });
        if hop {
            self.hop = self.hop.wrapping_add(1);
        }
        std::array::from_fn(|c| (dry[c] * (1. - mix) + wet[c] * mix).clamp(-16., 16.))
    }
}
#[cfg(test)]
mod bin_shift_tests {
    use super::*;
    #[test]
    fn odd_bin_shift_preserves_sample_phase_across_hops() {
        for shift in [-5., 5.] {
            let mut s = StereoSpectralShift::new(48000.);
            assert!(s.control(628, shift, false));
            let mut target = [0.; 2];
            let mut original = [0.; 2];
            let mut power = 0.;
            let n = STFT_SIZE * 4;
            for i in 0..STFT_SIZE * 8 {
                let a = std::f64::consts::TAU * 32. * i as f64 / STFT_SIZE as f64;
                let b = std::f64::consts::TAU * (32. + shift) * i as f64 / STFT_SIZE as f64;
                let y = s.sample([0.5 * a.sin(), -0.5 * a.sin()]);
                assert!((y[0] + y[1]).abs() < 1e-10);
                if i >= STFT_SIZE * 4 {
                    target[0] += y[0] * b.sin();
                    target[1] += y[0] * b.cos();
                    original[0] += y[0] * a.sin();
                    original[1] += y[0] * a.cos();
                    power += y[0] * y[0];
                }
            }
            let amplitude = target[0].hypot(target[1]) * 2. / n as f64;
            assert!((amplitude - 0.5).abs() < 0.02);
            assert!(original[0].hypot(original[1]) * 2. / (n as f64) < 0.02);
            assert!((power / n as f64 - 0.125).abs() < 0.005);
            assert!(!s.control(628, 1.5, false));
            assert!(!s.control(628, 5., true));
        }
    }
}

const SPECTRAL_DELAY_SLOTS: usize = 17;
/// Independent stereo spectral delay histories with bounded per-band feedback.
#[derive(Debug, Clone)]
pub(crate) struct StereoSpectralDelay {
    rate: f64,
    crossovers: [f64; 2],
    band: [usize; STFT_SIZE],
    delay: [usize; 3],
    feedback: [f64; 3],
    stft: [Box<Stft>; 2],
    history: [Box<[[Complex; STFT_SIZE]]>; 2],
    slot: usize,
    dry: [[f64; 2]; STFT_SIZE],
    cursor: usize,
    mix: crate::ramp::Ramp,
}
impl StereoSpectralDelay {
    pub(crate) fn storage_bytes() -> usize {
        std::mem::size_of::<Self>()
            + 2 * std::mem::size_of::<Stft>()
            + 2 * SPECTRAL_DELAY_SLOTS * STFT_SIZE * std::mem::size_of::<Complex>()
    }
    pub(crate) fn new(rate: f64) -> Self {
        let mut s = Self {
            rate,
            crossovers: [500., 4000.],
            band: [0; STFT_SIZE],
            delay: [0; 3],
            feedback: [0.; 3],
            stft: std::array::from_fn(|_| Box::new(Stft::new())),
            history: std::array::from_fn(|_| {
                vec![[ZERO; STFT_SIZE]; SPECTRAL_DELAY_SLOTS].into_boxed_slice()
            }),
            slot: 0,
            dry: [[0.; 2]; STFT_SIZE],
            cursor: 0,
            mix: crate::ramp::Ramp::new(1.),
        };
        s.update_bands();
        s
    }
    fn update_bands(&mut self) {
        let low = self.crossovers[0]
            .min(self.crossovers[1])
            .min(self.rate / 2.);
        let high = self.crossovers[0]
            .max(self.crossovers[1])
            .min(self.rate / 2.);
        for (i, b) in self.band.iter_mut().enumerate() {
            let hz = i.min(STFT_SIZE - i) as f64 * self.rate / STFT_SIZE as f64;
            *b = if hz < low {
                0
            } else if hz < high {
                1
            } else {
                2
            };
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            630..=631 if !live && (0.0..=192000.).contains(&value) => {
                self.crossovers[(id - 630) as usize] = value;
                self.update_bands();
                true
            }
            632..=634 if !live && (0.0..=16.).contains(&value) && value.fract() == 0. => {
                self.delay[(id - 632) as usize] = value as usize;
                true
            }
            635..=637 if !live && (-0.9..=0.9).contains(&value) => {
                self.feedback[(id - 635) as usize] = value;
                true
            }
            638 if (0.0..=1.).contains(&value) => {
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
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let input = input.map(|x| {
            if x.is_finite() {
                x.clamp(-16., 16.)
            } else {
                0.
            }
        });
        let mix = self.mix.tick();
        let dry = self.dry[self.cursor];
        self.dry[self.cursor] = input;
        self.cursor = (self.cursor + 1) % STFT_SIZE;
        let slot = self.slot;
        let hop = self.stft[0].frame + 1 == STFT_HOP;
        let band = &self.band;
        let delays = self.delay;
        let feedback = self.feedback;
        let wet = std::array::from_fn::<_, 2, _>(|c| {
            let history = &mut self.history[c];
            self.stft[c].sample_with(input[c], |bins| {
                for (i, bin) in bins.iter_mut().enumerate() {
                    let k = band[i];
                    let d = delays[k];
                    let input = *bin;
                    if d == 0 {
                        history[slot][i] = input;
                        continue;
                    }
                    let past = (slot + SPECTRAL_DELAY_SLOTS - d) % SPECTRAL_DELAY_SLOTS;
                    let delayed = history[past][i];
                    history[slot][i] = Complex {
                        re: (input.re + feedback[k] * delayed.re).clamp(-16384., 16384.),
                        im: (input.im + feedback[k] * delayed.im).clamp(-16384., 16384.),
                    };
                    *bin = delayed;
                }
            })
        });
        if hop {
            self.slot = (self.slot + 1) % SPECTRAL_DELAY_SLOTS;
        }
        std::array::from_fn(|c| (dry[c] * (1. - mix) + wet[c] * mix).clamp(-16., 16.))
    }
}
#[cfg(test)]
mod spectral_delay_tests {
    use super::*;
    #[test]
    fn spectral_delay_exact_hops_and_feedback_without_aliasing() {
        let mut s = StereoSpectralDelay::new(48000.);
        for p in 632..=634 {
            assert!(s.control(p, 1., false));
        }
        for p in 635..=637 {
            assert!(s.control(p, 0.5, false));
        }
        for i in 0..STFT_SIZE * 4 {
            let x = if i == 0 { [0.5, -0.25] } else { [0.; 2] };
            let y = s.sample(x);
            let expected = if i >= STFT_SIZE + STFT_HOP && (i - STFT_SIZE).is_multiple_of(STFT_HOP)
            {
                0.5 * 0.5_f64.powi(((i - STFT_SIZE) / STFT_HOP - 1) as i32)
            } else {
                0.
            };
            assert!(
                (y[0] - expected).abs() < 1e-10,
                "{i}: {} vs {expected}",
                y[0]
            );
            assert!((y[1] + expected * 0.5).abs() < 1e-10);
        }
        assert_eq!(s.band[0], 0);
        assert_eq!(s.band[24], 1);
        assert_eq!(s.band[STFT_SIZE - 24], 1);
        assert_eq!(s.band[STFT_HOP], 2);
        assert!(!s.control(632, 16.5, false));
        assert!(!s.control(635, 1., false));
        assert!(!s.control(632, 1., true));
        assert!(StereoSpectralDelay::storage_bytes() > 500_000);
    }
}

/// Positive spectral magnitude change, held until the next analysis hop.
/// Output 2 is one sample at each threshold crossing outside holdoff.
#[derive(Debug, Clone)]
pub(crate) struct SpectralFlux {
    rate: f64,
    stft: Stft,
    coherent: f64,
    previous: [f64; STFT_HOP + 1],
    seen_hops: u8,
    threshold: f64,
    holdoff_ms: f64,
    holdoff: u64,
    flux: f64,
    above: bool,
}
impl SpectralFlux {
    pub(crate) fn new(rate: f64) -> Self {
        let stft = Stft::new();
        let coherent = stft.window.iter().sum();
        Self {
            rate,
            stft,
            coherent,
            previous: [0.; STFT_HOP + 1],
            seen_hops: 0,
            threshold: 0.1,
            holdoff_ms: 50.,
            holdoff: 0,
            flux: 0.,
            above: false,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            639 if (0.001..=1.).contains(&value) => self.threshold = value,
            640 if (0.0..=500.).contains(&value) => self.holdoff_ms = value,
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> [f64; 2] {
        self.holdoff = self.holdoff.saturating_sub(1);
        if !self.stft.advance_analysis(input) {
            return [self.flux, 0.];
        }
        let mut sum = 0.;
        for (i, previous) in self.previous.iter_mut().enumerate() {
            let bin = self.stft.bins[i];
            let factor = if i == 0 || i == STFT_HOP { 1. } else { 2. };
            let mag = bin.re.hypot(bin.im) * factor / self.coherent;
            let d = (mag - *previous).max(0.);
            sum += d * d;
            *previous = mag;
        }
        if self.seen_hops < 2 {
            self.seen_hops += 1;
            self.flux = 0.;
            return [0.; 2];
        }
        self.flux = sum.sqrt().clamp(0., 1.);
        let high = self.flux >= self.threshold;
        let pulse = high && !self.above && self.holdoff == 0;
        self.above = high;
        if pulse {
            self.holdoff = (self.holdoff_ms * self.rate / 1000.).round() as u64;
        }
        [self.flux, if pulse { 1. } else { 0. }]
    }
}
#[cfg(test)]
mod flux_tests {
    use super::*;
    #[test]
    fn flux_only_triggers_positive_change_after_valid_history() {
        let mut f = SpectralFlux::new(48000.);
        assert!(f.control(639, 0.05));
        assert!(f.control(640, 100.));
        for _ in 0..STFT_SIZE * 3 {
            assert_eq!(f.sample(0.), [0.; 2]);
        }
        let mut pulses = 0;
        let mut peak = 0.0_f64;
        for i in 0..STFT_SIZE * 5 {
            let tone = 0.5 * (std::f64::consts::TAU * 32. * i as f64 / STFT_SIZE as f64).sin();
            let [flux, pulse] = f.sample(tone);
            peak = peak.max(flux);
            if i == STFT_HOP - 1 {
                assert_eq!(pulse, 1.);
                assert!(flux >= 0.05);
            }
            pulses += pulse as usize;
        }
        assert!(peak > 0.05);
        assert_eq!(pulses, 1);
        // Abrupt cessation can introduce positive spectral leakage in other
        // bins. Once both analysis windows contain silence, novelty is zero.
        for _ in 0..STFT_SIZE * 2 {
            let [flux, pulse] = f.sample(0.);
            assert!(pulse == 0. || flux >= 0.05);
        }
        for _ in 0..STFT_SIZE {
            assert_eq!(f.sample(0.), [0.; 2]);
        }
        assert!(!f.control(639, 0.));
        assert!(!f.control(640, 501.));
        assert!(!f.control(639, f64::NAN));
    }
}

pub const MAX_ALIGNMENT_FRAMES: usize = 16384;
/// Explicit manual route alignment. Fixed capacity, no feedback, no bypass
/// ambiguity, and configuration changes reset the ring.
#[derive(Debug, Clone)]
pub(crate) struct StereoLatencyAlign {
    buffer: Box<[[f64; 2]]>,
    cursor: usize,
    delay: usize,
}
impl StereoLatencyAlign {
    pub(crate) fn delay_frames(&self) -> u32 {
        self.delay as u32
    }
    pub(crate) fn storage_bytes() -> usize {
        std::mem::size_of::<Self>() + MAX_ALIGNMENT_FRAMES * std::mem::size_of::<[f64; 2]>()
    }
    pub(crate) fn new() -> Self {
        Self {
            buffer: vec![[0.; 2]; MAX_ALIGNMENT_FRAMES].into_boxed_slice(),
            cursor: 0,
            delay: 1024,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        if id != 641 || !(0.0..=MAX_ALIGNMENT_FRAMES as f64).contains(&value) || value.fract() != 0.
        {
            return false;
        }
        self.delay = value as usize;
        self.buffer.fill([0.; 2]);
        self.cursor = 0;
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let input = input.map(|x| {
            if x.is_finite() {
                x.clamp(-16., 16.)
            } else {
                0.
            }
        });
        if self.delay == 0 {
            return input;
        }
        let read = (self.cursor + MAX_ALIGNMENT_FRAMES - self.delay) % MAX_ALIGNMENT_FRAMES;
        let result = self.buffer[read];
        self.buffer[self.cursor] = input;
        self.cursor = (self.cursor + 1) % MAX_ALIGNMENT_FRAMES;
        result
    }
}
#[cfg(test)]
mod align_tests {
    use super::*;
    #[test]
    fn explicit_alignment_matches_spectral_identity_at_all_authored_delays() {
        let mut a = StereoLatencyAlign::new();
        let mut spectral = StereoSpectralBand::new(48000.);
        for i in 0..STFT_SIZE * 3 {
            let x = if i == 0 { [0.5, -0.25] } else { [0.; 2] };
            let y = a.sample(x);
            let z = spectral.sample(x);
            assert!((y[0] - z[0]).abs() < 1e-12);
            assert!((y[1] - z[1]).abs() < 1e-12);
        }
        assert!(a.control(641, MAX_ALIGNMENT_FRAMES as f64));
        for i in 0..=MAX_ALIGNMENT_FRAMES {
            let x = if i == 0 { [0.25, -0.5] } else { [0.; 2] };
            assert_eq!(
                a.sample(x),
                if i == MAX_ALIGNMENT_FRAMES {
                    [0.25, -0.5]
                } else {
                    [0.; 2]
                }
            );
        }
        assert!(a.control(641, 0.));
        assert_eq!(a.sample([0.3, -0.2]), [0.3, -0.2]);
        assert!(!a.control(641, 1.5));
        assert!(!a.control(641, 16385.));
    }
}

#[cfg(test)]
mod spectral_regression_properties {
    use super::*;
    fn numeric(i: usize) -> f64 {
        let v = (i as u32).wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from((v >> 16) as u16) / 65536. - 0.5
    }
    #[test]
    fn complement_and_identity_are_delay_aligned_across_device_rates() {
        for rate in [8000., 44100., 48000., 96000., 192000.] {
            let mut pass = Box::new(StereoSpectralBand::new(rate));
            let mut reject = Box::new(StereoSpectralBand::new(rate));
            let mut morph = Box::new(StereoSpectralMorph::new(rate));
            let mut delay = Box::new(StereoSpectralDelay::new(rate));
            for f in [&mut pass, &mut reject] {
                assert!(f.control(604, 500., false));
                assert!(f.control(605, 4000., false));
                assert!(f.control(606, 80., false));
            }
            assert!(reject.control(607, 1., false));
            assert!(morph.control(614, 0.37, false));
            assert!(morph.control(615, 1., false));
            for i in 0..STFT_SIZE * 4 {
                let x = [numeric(i), numeric(i + 1000)];
                let expected = if i < STFT_SIZE {
                    [0.; 2]
                } else {
                    [numeric(i - STFT_SIZE), numeric(i - STFT_SIZE + 1000)]
                };
                let a = pass.sample(x);
                let b = reject.sample(x);
                let c = morph.sample(x, x);
                let d = delay.sample(x);
                for ch in 0..2 {
                    assert!(
                        (a[ch] + b[ch] - expected[ch]).abs() < 2e-10,
                        "rate={rate} frame={i} ch={ch}"
                    );
                    assert!((c[ch] - expected[ch]).abs() < 2e-10);
                    assert!((d[ch] - expected[ch]).abs() < 2e-10);
                }
            }
        }
    }
    #[test]
    fn reset_and_block_partition_do_not_change_reconstruction() {
        let mut a = Stft::new();
        let mut b = Stft::new();
        let input: Vec<_> = (0..8192).map(numeric).collect();
        let expected: Vec<_> = input.iter().map(|x| a.sample(*x)).collect();
        let mut output = Vec::new();
        let mut at = 0;
        for size in [1, 127, 512, 3, 1024, 255, 6144, 126] {
            let end = (at + size).min(input.len());
            output.extend(input[at..end].iter().map(|x| b.sample(*x)));
            at = end;
            if at == input.len() {
                break;
            }
        }
        if at < input.len() {
            output.extend(input[at..].iter().map(|x| b.sample(*x)));
        }
        assert_eq!(output, expected);
        b.reset();
        assert_eq!(
            input.iter().map(|x| b.sample(*x)).collect::<Vec<_>>(),
            expected
        );
    }
}
