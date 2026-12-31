//! Bounded caller-supplied impulse responses. No file I/O, network access,
//! sample capture, or allocation during rendering.
use crate::{ramp::Ramp, sample::SampleBuffer};

pub(crate) const MAX_IR_TAPS: usize = 2048;
pub(crate) const MAX_PLAN_IR_TAPS: usize = 4096;
#[derive(Debug, Clone)]
struct DirectIr {
    taps: Vec<[f64; 2]>,
    history: Vec<[f64; 2]>,
    next: usize,
}
impl DirectIr {
    fn new(buffer: &SampleBuffer, rate: u32, budget: usize) -> Option<Self> {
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
        Some(Self {
            history: vec![[0.0; 2]; length],
            taps,
            next: 0,
        })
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

/// True independent L/R diagonal convolution. No IR is a transparent bypass.
#[derive(Debug, Clone)]
pub(crate) struct Convolver {
    ir: Option<Box<DirectIr>>,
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
        self.ir.as_ref().map_or(0, |ir| ir.taps.len())
    }
    pub(crate) fn load(&mut self, buffer: &SampleBuffer, rate: u32, budget: usize) -> bool {
        let Some(ir) = DirectIr::new(buffer, rate, budget) else {
            return false;
        };
        self.ir = Some(Box::new(ir));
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
