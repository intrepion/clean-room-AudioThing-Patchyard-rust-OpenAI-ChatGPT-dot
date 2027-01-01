//! Bounded caller-supplied impulse responses. No file I/O, network access,
//! sample capture, or allocation during rendering.
use crate::{ramp::Ramp, sample::SampleBuffer};

pub(crate) const MAX_IR_TAPS: usize = 16_384;
pub(crate) const MAX_PLAN_IR_TAPS: usize = 32_768;
#[derive(Debug, Clone)]
struct DirectIr {
    taps: Vec<[f64; 2]>,
    history: Vec<[f64; 2]>,
    next: usize,
}
fn prepare_taps(buffer: &SampleBuffer, rate: u32, budget: usize) -> Option<Vec<[f64; 2]>> {
    // Distribute each impulse tap to the two adjacent output-time samples.
    // This preserves signed DC sum and approximates fractional delays; it
    // is deliberately not claimed to be band-limited resampling.
    let numerator = (buffer.frames() - 1) as u64 * u64::from(rate);
    let length = numerator.div_ceil(u64::from(buffer.rate())) as usize + 1;
    if length > MAX_IR_TAPS || length > budget {
        return None;
    }
    let mut taps = vec![[0.0; 2]; length];
    for i in 0..buffer.frames() {
        let position = i as u64 * u64::from(rate);
        let at = (position / u64::from(buffer.rate())) as usize;
        let fraction = (position % u64::from(buffer.rate())) as f64 / f64::from(buffer.rate());
        let x = buffer.frame(i)?;
        for (channel, value) in x.into_iter().enumerate() {
            taps[at][channel] += f64::from(value) * (1.0 - fraction);
            if fraction > 0.0 {
                taps[at + 1][channel] += f64::from(value) * fraction;
            }
        }
    }
    let mut norm = [0.0_f64; 2];
    for t in &taps {
        for c in 0..2 {
            norm[c] += t[c].abs();
        }
    }
    for t in &mut taps {
        for c in 0..2 {
            t[c] /= norm[c].max(1.0);
        }
    }
    Some(taps)
}
impl DirectIr {
    fn new(taps: Vec<[f64; 2]>) -> Self {
        Self {
            history: vec![[0.0; 2]; taps.len()],
            taps,
            next: 0,
        }
    }
    fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        self.history[self.next] = input;
        let mut index = self.next;
        let mut out = [0.0; 2];
        for tap in &self.taps {
            let h = self.history[index];
            out[0] += h[0] * tap[0];
            out[1] += h[1] * tap[1];
            index = if index == 0 {
                self.history.len() - 1
            } else {
                index - 1
            };
        }
        self.next = (self.next + 1) % self.history.len();
        out
    }
}

// A short direct head keeps zero extra block latency; a 128-frame FFT
// overlap-add tail is prepared one block ahead. All storage is allocated
// during IR preparation; neither arbitrary caller partitions nor frame
// count change the internal block schedule.
const BLOCK: usize = 128;
const FFT: usize = BLOCK * 2;
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Complex {
    pub(crate) re: f64,
    pub(crate) im: f64,
}
impl Complex {
    pub(crate) fn mul(self, b: Self) -> Self {
        Self {
            re: self.re * b.re - self.im * b.im,
            im: self.re * b.im + self.im * b.re,
        }
    }
}
type Spectra = [[Complex; FFT]; 2];
pub(crate) const ZERO: Complex = Complex { re: 0.0, im: 0.0 };

pub(crate) fn transform<const N: usize>(
    values: &mut [Complex; N],
    twiddles: &[Complex],
    inverse: bool,
) {
    for i in 0..N {
        let j = i.reverse_bits() >> (usize::BITS - N.trailing_zeros());
        if j > i {
            values.swap(i, j);
        }
    }
    let mut span = 2;
    while span <= N {
        let half = span / 2;
        for start in (0..N).step_by(span) {
            for j in 0..half {
                let mut w = twiddles[j * N / span];
                if inverse {
                    w.im = -w.im;
                }
                let a = values[start + j];
                let b = values[start + j + half].mul(w);
                values[start + j] = Complex {
                    re: a.re + b.re,
                    im: a.im + b.im,
                };
                values[start + j + half] = Complex {
                    re: a.re - b.re,
                    im: a.im - b.im,
                };
            }
        }
        span *= 2;
    }
    if inverse {
        for v in values {
            v.re /= N as f64;
            v.im /= N as f64;
        }
    }
}
#[derive(Debug, Clone)]
struct PartitionedIr {
    length: usize,
    head: DirectIr,
    kernels: Vec<Spectra>,
    inputs: Vec<Spectra>,
    twiddles: [Complex; BLOCK],
    pending: Spectra,
    overlap: [[f64; 2]; BLOCK],
    output: [[f64; 2]; BLOCK],
    frame: usize,
    cursor: usize,
}
impl PartitionedIr {
    fn new(taps: Vec<[f64; 2]>) -> Self {
        let length = taps.len();
        let twiddles = std::array::from_fn(|i| {
            let (sin, cos) = (-std::f64::consts::TAU * i as f64 / FFT as f64).sin_cos();
            Complex { re: cos, im: sin }
        });
        let kernels: Vec<_> = taps[BLOCK..]
            .chunks(BLOCK)
            .map(|chunk| {
                let mut spectrum = [[ZERO; FFT]; 2];
                for (i, tap) in chunk.iter().enumerate() {
                    for c in 0..2 {
                        spectrum[c][i].re = tap[c];
                    }
                }
                for channel in &mut spectrum {
                    transform(channel, &twiddles, false);
                }
                spectrum
            })
            .collect();
        let inputs = vec![[[ZERO; FFT]; 2]; kernels.len()];
        Self {
            length,
            head: DirectIr::new(taps[..BLOCK].to_vec()),
            kernels,
            inputs,
            twiddles,
            pending: [[ZERO; FFT]; 2],
            overlap: [[0.0; 2]; BLOCK],
            output: [[0.0; 2]; BLOCK],
            frame: 0,
            cursor: 0,
        }
    }
    fn finish_block(&mut self) {
        for channel in &mut self.pending {
            transform(channel, &self.twiddles, false);
        }
        self.inputs[self.cursor] = self.pending;
        let mut result = [[ZERO; FFT]; 2];
        let count = self.kernels.len();
        for (p, kernel) in self.kernels.iter().enumerate() {
            let slot = (self.cursor + count - p) % count;
            let input = &self.inputs[slot];
            for c in 0..2 {
                for ((acc, x), h) in result[c]
                    .iter_mut()
                    .zip(input[c].iter())
                    .zip(kernel[c].iter())
                {
                    let product = x.mul(*h);
                    acc.re += product.re;
                    acc.im += product.im;
                }
            }
        }
        for channel in &mut result {
            transform(channel, &self.twiddles, true);
        }
        for i in 0..BLOCK {
            for (c, channel) in result.iter().enumerate() {
                self.output[i][c] = channel[i].re + self.overlap[i][c];
                self.overlap[i][c] = channel[i + BLOCK].re;
            }
        }
        self.pending = [[ZERO; FFT]; 2];
        self.cursor = (self.cursor + 1) % count;
        self.frame = 0;
    }
    fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let direct = self.head.sample(input);
        let result = [0, 1].map(|c| direct[c] + self.output[self.frame][c]);
        for (c, x) in input.into_iter().enumerate() {
            self.pending[c][self.frame].re = x;
        }
        self.frame += 1;
        if self.frame == BLOCK {
            self.finish_block();
        }
        result
    }
}
#[derive(Debug, Clone)]
enum Kernel {
    Direct(DirectIr),
    Partitioned(Box<PartitionedIr>),
}
impl Kernel {
    fn new(taps: Vec<[f64; 2]>) -> Self {
        if taps.len() <= 2 * BLOCK {
            Self::Direct(DirectIr::new(taps))
        } else {
            Self::Partitioned(Box::new(PartitionedIr::new(taps)))
        }
    }
    fn len(&self) -> usize {
        match self {
            Self::Direct(ir) => ir.taps.len(),
            Self::Partitioned(ir) => ir.length,
        }
    }
    fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        match self {
            Self::Direct(ir) => ir.sample(input),
            Self::Partitioned(ir) => ir.sample(input),
        }
    }
}

/// True independent L/R diagonal convolution. No IR is a transparent bypass.
#[derive(Debug, Clone)]
pub(crate) struct Convolver {
    ir: Option<Box<Kernel>>,
    mix: Ramp,
}
impl Default for Convolver {
    fn default() -> Self {
        Self {
            ir: None,
            mix: Ramp::new(1.0),
        }
    }
}
impl Convolver {
    pub(crate) fn taps(&self) -> usize {
        self.ir.as_ref().map_or(0, |ir| ir.len())
    }
    pub(crate) fn load(&mut self, buffer: &SampleBuffer, rate: u32, budget: usize) -> bool {
        let Some(taps) = prepare_taps(buffer, rate, budget) else {
            return false;
        };
        self.ir = Some(Box::new(Kernel::new(taps)));
        true
    }
    pub(crate) fn control(&mut self, value: f64, rate: Option<f64>) -> bool {
        if !(0.0..=1.0).contains(&value) {
            return false;
        }
        if let Some(rate) = rate {
            self.mix.target(value, rate);
        } else {
            self.mix.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let dry = input.map(|v| {
            if v.is_finite() {
                v.clamp(-16.0, 16.0)
            } else {
                0.0
            }
        });
        let mix = self.mix.tick();
        if let Some(ir) = &mut self.ir {
            let wet = ir.sample(dry);
            [0, 1].map(|c| (dry[c] * (1.0 - mix) + wet[c] * mix).clamp(-16.0, 16.0))
        } else {
            dry
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(rate: u32, samples: &[[i16; 2]]) -> SampleBuffer {
        let bytes = 4 * samples.len() as u32;
        let mut data = b"RIFF".to_vec();
        data.extend((36 + bytes).to_le_bytes());
        data.extend(b"WAVEfmt ");
        data.extend(16_u32.to_le_bytes());
        data.extend(1_u16.to_le_bytes());
        data.extend(2_u16.to_le_bytes());
        data.extend(rate.to_le_bytes());
        data.extend((rate * 4).to_le_bytes());
        data.extend(4_u16.to_le_bytes());
        data.extend(16_u16.to_le_bytes());
        data.extend(b"data");
        data.extend(bytes.to_le_bytes());
        for frame in samples {
            for value in frame {
                data.extend(value.to_le_bytes());
            }
        }
        SampleBuffer::from_wav(&data).unwrap()
    }
    #[test]
    fn direct_stereo_convolution_matches_explicit_impulse_and_arbitrary_signal() {
        let ir = fixture(48000, &[[16384, 8192], [-8192, 16384], [4096, 0]]);
        let mut c = Convolver::default();
        assert_eq!(c.sample([0.25, -0.5]), [0.25, -0.5]);
        assert!(c.load(&ir, 48000, MAX_PLAN_IR_TAPS));
        let taps = [[0.5, 0.25], [-0.25, 0.5], [0.125, 0.0]];
        let mut all = Vec::new();
        for i in 0..1024 {
            let x = [(f64::from(i) * 0.1).sin(), (f64::from(i) * 0.2).cos()];
            all.push(x);
            let expected = [0, 1].map(|ch| {
                (0..taps.len().min(all.len()))
                    .map(|j| taps[j][ch] * all[all.len() - 1 - j][ch])
                    .sum::<f64>()
            });
            assert_eq!(c.sample(x), expected);
        }
        assert!(c.control(0.0, Some(48000.0)));
        for _ in 0..240 {
            c.sample([0.25, 0.5]);
        }
        assert_eq!(c.sample([0.3, -0.4]), [0.3, -0.4]);
        assert!(!c.control(1.1, None));
    }
    #[test]
    fn hybrid_partitioned_tail_matches_direct_at_every_sample_and_block_boundary() {
        for length in [257, 511, 1025, 4097, 16384] {
            let taps: Vec<_> = (0..length)
                .map(|i| {
                    let n = i as f64;
                    [
                        (n * 0.37).sin() / length as f64,
                        (n * 0.21).cos() / length as f64,
                    ]
                })
                .collect();
            let mut reference = DirectIr::new(taps.clone());
            let mut hybrid = Kernel::new(taps);
            assert!(matches!(hybrid, Kernel::Partitioned(_)));
            for i in 0..length + 513 {
                let x = if i < 513 {
                    [(i as f64 * 0.13).sin(), (i as f64 * 0.31).cos()]
                } else {
                    [0.0; 2]
                };
                let a = reference.sample(x);
                let b = hybrid.sample(x);
                for c in 0..2 {
                    assert!(
                        (a[c] - b[c]).abs() < 1e-11,
                        "length {length}, frame {i}: {a:?} vs {b:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn partitioned_impulse_tail_has_no_extra_latency_and_preserves_budget() {
        let mut fixture_frames = vec![[0_i16; 2]; 1025];
        fixture_frames[0] = [8192, 4096];
        fixture_frames[128] = [4096, -8192];
        fixture_frames[1024] = [-8192, 4096];
        let fixture = fixture(48000, &fixture_frames);
        let mut c = Convolver::default();
        assert!(c.load(&fixture, 48000, 1025));
        for i in 0..1400 {
            let x = c.sample(if i == 0 { [1.0; 2] } else { [0.0; 2] });
            let expected = match i {
                0 => [0.25, 0.125],
                128 => [0.125, -0.25],
                1024 => [-0.25, 0.125],
                _ => [0.0; 2],
            };
            assert!((x[0] - expected[0]).abs() < 1e-12 && (x[1] - expected[1]).abs() < 1e-12);
        }
        assert!(!c.load(&fixture, 48000, 1024));
        assert_eq!(c.taps(), 1025);
    }

    #[test]
    fn resampled_impulse_preserves_timing_and_l1_budget_with_atomic_rejection() {
        let buffer = fixture(48000, &[[16384, 0], [0, 0], [0, 16384]]);
        let mut c = Convolver::default();
        assert!(c.load(&buffer, 96000, 10));
        assert_eq!(c.taps(), 5);
        assert_eq!(c.sample([1.0, 1.0]), [0.5, 0.0]);
        assert!(!c.load(&buffer, 96000, 4));
        assert_eq!(c.taps(), 5);
        for _ in 0..3 {
            assert_eq!(c.sample([0.0, 0.0]), [0.0, 0.0]);
        }
        assert_eq!(c.sample([0.0, 0.0]), [0.0, 0.5]);
        let saturated = fixture(48000, &[[32767, 32767]; 4]);
        assert!(c.load(&saturated, 48000, 4));
        for _ in 0..8 {
            assert!(c.sample([1.0, -1.0]).iter().all(|v| v.abs() <= 1.0));
        }
        assert_eq!(c.sample([1.0, -1.0]), [1.0, -1.0]);
        let too_long = fixture(48000, &[[0, 0]; MAX_IR_TAPS + 1]);
        assert!(!c.load(&too_long, 48000, MAX_PLAN_IR_TAPS));
        assert_eq!(c.taps(), 4);
    }
}
