//! Deterministic one-sided magnitude spectrum, independent of audio device APIs.
use std::f64::consts::TAU;
pub const FFT_SIZE: usize = 2048;
pub const FFT_BINS: usize = FFT_SIZE / 2 + 1;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpectralWindow {
    Hann,
    Rectangular,
    Hamming,
    Blackman,
}
impl SpectralWindow {
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::Hann),
            1 => Some(Self::Rectangular),
            2 => Some(Self::Hamming),
            3 => Some(Self::Blackman),
            _ => None,
        }
    }
}

pub struct Spectrum {
    real: Vec<f64>,
    imag: Vec<f64>,
    window: Vec<f64>,
    window_kind: SpectralWindow,
    coherent_sum: f64,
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
            window_kind: SpectralWindow::Hann,
            coherent_sum: FFT_SIZE as f64 / 2.,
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
    /// Change the preallocated window only when explicitly requested.
    pub fn set_window(&mut self, kind: SpectralWindow) {
        if kind == self.window_kind {
            return;
        }
        self.window_kind = kind;
        for (i, w) in self.window.iter_mut().enumerate() {
            let angle = TAU * i as f64 / FFT_SIZE as f64;
            *w = match kind {
                SpectralWindow::Hann => 0.5 - 0.5 * angle.cos(),
                SpectralWindow::Rectangular => 1.,
                SpectralWindow::Hamming => 0.54 - 0.46 * angle.cos(),
                SpectralWindow::Blackman => 0.42 - 0.5 * angle.cos() + 0.08 * (2. * angle).cos(),
            };
        }
        self.coherent_sum = match kind {
            SpectralWindow::Hann => FFT_SIZE as f64 / 2.,
            _ => self.window.iter().sum(),
        };
    }
    /// Magnitudes use full-scale sinusoid peak amplitude with coherent window correction;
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
                1.0
            } else {
                2.0
            };
            self.bins[k] =
                (self.real[k].hypot(self.imag[k]) * multiplier / self.coherent_sum) as f32;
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

#[derive(Debug, Clone, Copy)]
pub struct SpectralPeak {
    pub bin: f64,
    pub amplitude: f64,
}
/// Estimate the dominant frequency using a log-parabolic fit between neighboring bins.
/// No peak is returned below -120 dBFS. DC/Nyquist use their exact edge bins.
pub fn dominant_peak(bins: &[f32]) -> Option<SpectralPeak> {
    let (index, &amplitude) = bins
        .iter()
        .enumerate()
        .filter(|(_, v)| v.is_finite() && **v > 1e-6)
        .max_by(|(ai, a), (bi, b)| a.total_cmp(b).then_with(|| bi.cmp(ai)))?;
    if index == 0 || index + 1 == bins.len() {
        return Some(SpectralPeak {
            bin: index as f64,
            amplitude: f64::from(amplitude),
        });
    }
    let left = f64::from(bins[index - 1]).max(1e-12).ln();
    let center = f64::from(amplitude).ln();
    let right = f64::from(bins[index + 1]).max(1e-12).ln();
    let denominator = left - 2.0 * center + right;
    let offset = if denominator.abs() > 1e-12 {
        (0.5 * (left - right) / denominator).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    Some(SpectralPeak {
        bin: index as f64 + offset,
        amplitude: (center - 0.25 * (left - right) * offset).exp(),
    })
}
#[cfg(test)]
mod peak_tests {
    use super::*;
    #[test]
    fn sub_bin_estimate_and_silence() {
        let mut fft = Spectrum::default();
        let rate = 48000.0;
        let hz = 437.3;
        let samples: Vec<_> = (0..FFT_SIZE)
            .map(|i| (0.25 * (TAU * hz * i as f64 / rate).sin()) as f32)
            .collect();
        let peak = dominant_peak(fft.analyze(&samples).unwrap()).unwrap();
        assert!((peak.bin * rate / FFT_SIZE as f64 - hz).abs() < 0.5);
        assert!((peak.amplitude - 0.25).abs() < 0.015);
        assert!(dominant_peak(&[0.0, f32::NAN, 1e-8]).is_none());
        assert_eq!(dominant_peak(&[0.4, 0.2, 0.1]).unwrap().bin, 0.0);
        assert_eq!(dominant_peak(&[0.1, 0.2, 0.4]).unwrap().bin, 2.0);
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;
    #[test]
    fn selectable_windows_preserve_coherent_amplitude_and_dc() {
        let mut s = Spectrum::default();
        let input: Vec<_> = (0..FFT_SIZE)
            .map(|i| (0.5 * (TAU * 37. * i as f64 / FFT_SIZE as f64).sin()) as f32)
            .collect();
        let hann = s.analyze(&input).unwrap().to_vec();
        for code in [1, 2, 3, 0] {
            s.set_window(SpectralWindow::from_code(code).unwrap());
            let v = s.analyze(&input).unwrap();
            assert!((v[37] - 0.5).abs() < 1e-6);
            if code == 1 {
                assert!(v[36] < 1e-6);
            }
            if code == 0 {
                assert_eq!(v, hann);
            }
            assert!((s.analyze(&[0.25; FFT_SIZE]).unwrap()[0] - 0.25).abs() < 1e-6);
        }
        assert_eq!(SpectralWindow::from_code(4), None);
    }
}
