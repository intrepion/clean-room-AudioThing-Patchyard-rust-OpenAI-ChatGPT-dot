//! Bounded, read-only signal measurement on an existing caller-owned window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveformReading {
    pub minimum: f64,
    pub maximum: f64,
    pub mean: f64,
    pub rms: f64,
    pub peak: f64,
    /// Stable rising-crossing cycle estimate, not a polyphonic pitch detector.
    pub frequency: Option<f64>,
    pub periods: u32,
}
pub fn analyze_waveform(samples: &[f32], rate: u32) -> Option<WaveformReading> {
    if !(2..=8192).contains(&samples.len()) || !(8000..=384000).contains(&rate) {
        return None;
    }
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut sum = 0.;
    let mut squares = 0.;
    for &sample in samples {
        if !sample.is_finite() {
            return None;
        }
        let x = f64::from(sample);
        min = min.min(x);
        max = max.max(x);
        sum += x;
        squares += x * x;
    }
    let mean = sum / samples.len() as f64;
    let mut r = WaveformReading {
        minimum: min,
        maximum: max,
        mean,
        rms: (squares / samples.len() as f64).sqrt(),
        peak: min.abs().max(max.abs()),
        frequency: None,
        periods: 0,
    };
    if max - min < 1e-4 {
        return Some(r);
    }
    let hysteresis = (max - min) * 0.05;
    let mut prev = f64::from(samples[0]) - mean;
    let mut armed = prev <= -hysteresis;
    let mut last: Option<f64> = None;
    let mut min_period = f64::INFINITY;
    let mut max_period: f64 = 0.;
    let mut total = 0.;
    for (i, &sample) in samples.iter().enumerate().skip(1) {
        let x = f64::from(sample) - mean;
        if x <= -hysteresis {
            armed = true;
        }
        if armed && prev <= 0. && x > 0. {
            let crossing = (i - 1) as f64 - prev / (x - prev);
            if let Some(prior) = last {
                let period = crossing - prior;
                min_period = min_period.min(period);
                max_period = max_period.max(period);
                total += period;
                r.periods += 1;
            }
            last = Some(crossing);
            armed = false;
        }
        prev = x;
    }
    if r.periods >= 3 {
        let period = total / f64::from(r.periods);
        if period >= 4. && (max_period - min_period) <= period * 0.1 {
            r.frequency = Some(f64::from(rate) / period);
        }
    }
    Some(r)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sine_with_dc_has_exact_statistics_and_stable_cycle_estimate() {
        let a: Vec<_> = (0..2048)
            .map(|i| {
                (0.125 + 0.5 * (std::f64::consts::TAU * 16. * f64::from(i) / 2048.).sin()) as f32
            })
            .collect();
        let r = analyze_waveform(&a, 48000).unwrap();
        assert!((r.mean - 0.125).abs() < 1e-8);
        assert!((r.rms - (0.125_f64.powi(2) + 0.5_f64.powi(2) / 2.).sqrt()).abs() < 1e-8);
        assert_eq!(r.peak, 0.625);
        assert!((r.frequency.unwrap() - 375.).abs() < 1e-5);
        assert!(r.periods >= 14);
    }
    #[test]
    fn constant_short_irregular_and_high_frequency_have_no_reliable_cycle() {
        assert!(analyze_waveform(&[0.], 48000).is_none());
        assert!(analyze_waveform(&[0.; 2], 0).is_none());
        assert!(analyze_waveform(&[0., f32::NAN], 48000).is_none());
        let r = analyze_waveform(&[0.25; 2048], 48000).unwrap();
        assert_eq!(r.frequency, None);
        assert_eq!(r.mean, 0.25);
        assert_eq!(r.periods, 0);
        let short: Vec<_> = (0..32).map(|i| ((i as f64) * 0.05).sin() as f32).collect();
        assert_eq!(analyze_waveform(&short, 48000).unwrap().frequency, None);
        let alternating: Vec<_> = (0..2048)
            .map(|i| if i % 2 == 0 { 1. } else { -1. })
            .collect();
        assert_eq!(
            analyze_waveform(&alternating, 48000).unwrap().frequency,
            None
        );
        let irregular: Vec<_> = (0..2048)
            .map(|i| if i % 101 < 50 || i % 37 < 8 { 1. } else { -1. })
            .collect();
        assert_eq!(analyze_waveform(&irregular, 48000).unwrap().frequency, None);
    }
}
