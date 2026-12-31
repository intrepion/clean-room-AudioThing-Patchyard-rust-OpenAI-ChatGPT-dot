//! Deterministic one-sided magnitude spectrum, independent of audio device APIs.
use std::f64::consts::TAU;
pub const FFT_SIZE: usize = 2048;
pub const FFT_BINS: usize = FFT_SIZE / 2 + 1;

pub struct Spectrum {
    real: Vec<f64>,
    imag: Vec<f64>,
    window: Vec<f64>,
    twiddle: Vec<(f64, f64)>,
    bins: Vec<f32>,
}
impl Default for Spectrum {
    fn default() -> Self {
        Self {
            real: vec![0.0; FFT_SIZE],
            imag: vec![0.0; FFT_SIZE],
            window: (0..FFT_SIZE)
                .map(|i| 0.5 - 0.5 * (TAU * i as f64 / FFT_SIZE as f64).cos())
                .collect(),
            twiddle: (0..FFT_SIZE / 2)
                .map(|i| {
                    let a = -TAU * i as f64 / FFT_SIZE as f64;
                    (a.cos(), a.sin())
                })
                .collect(),
            bins: vec![0.0; FFT_BINS],
        }
    }
}
impl Spectrum {
    /// Periodic Hann window. Magnitudes use full-scale sinusoid peak amplitude;
    /// DC and Nyquist are not doubled. Runtime uses only preallocated storage.
    pub fn analyze(&mut self, samples: &[f32]) -> Option<&[f32]> {
        if samples.len() != FFT_SIZE {
            return None;
        }
        for (i, sample) in samples.iter().enumerate() {
            let j = i.reverse_bits() >> (usize::BITS - FFT_SIZE.trailing_zeros());
            self.real[j] = if sample.is_finite() {
                f64::from(*sample) * self.window[i]
            } else {
                0.0
            };
            self.imag[j] = 0.0;
        }
        let mut span = 2;
        while span <= FFT_SIZE {
            let half = span / 2;
            for start in (0..FFT_SIZE).step_by(span) {
                for j in 0..half {
                    let (wr, wi) = self.twiddle[j * FFT_SIZE / span];
                    let a = start + j;
                    let b = a + half;
                    let r = wr * self.real[b] - wi * self.imag[b];
                    let i = wr * self.imag[b] + wi * self.real[b];
                    let ar = self.real[a];
                    let ai = self.imag[a];
                    self.real[b] = ar - r;
                    self.imag[b] = ai - i;
                    self.real[a] = ar + r;
                    self.imag[a] = ai + i;
                }
            }
            span *= 2;
        }
        for k in 0..FFT_BINS {
            let multiplier = if k == 0 || k == FFT_SIZE / 2 {
                2.0
            } else {
                4.0
            };
            self.bins[k] = (self.real[k].hypot(self.imag[k]) * multiplier / FFT_SIZE as f64) as f32;
        }
        Some(&self.bins)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hann_amplitude_dc_nyquist_and_repeated_transform() {
        let mut fft = Spectrum::default();
        let mut samples = vec![0.0; FFT_SIZE];
        assert!(fft.analyze(&samples[..7]).is_none());
        assert!(fft.analyze(&samples).unwrap().iter().all(|v| *v == 0.0));
        for (i, v) in samples.iter_mut().enumerate() {
            *v = (0.5 * (TAU * 37.0 * i as f64 / FFT_SIZE as f64).sin()) as f32;
        }
        let bins = fft.analyze(&samples).unwrap().to_vec();
        assert!((bins[37] - 0.5).abs() < 1e-6);
        assert!((bins[36] - 0.25).abs() < 1e-6);
        assert!(bins[100] < 1e-6);
        assert_eq!(fft.analyze(&samples).unwrap(), bins);
        samples.fill(0.25);
        assert!((fft.analyze(&samples).unwrap()[0] - 0.25).abs() < 1e-6);
        for (i, v) in samples.iter_mut().enumerate() {
            *v = if i % 2 == 0 { 0.75 } else { -0.75 };
        }
        assert!((fft.analyze(&samples).unwrap()[FFT_SIZE / 2] - 0.75).abs() < 1e-6);
        samples.fill(f32::NAN);
        assert!(fft.analyze(&samples).unwrap().iter().all(|v| *v == 0.0));
    }
}
