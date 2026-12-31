//! Sample-clock DSP primitives. Rendering never allocates or performs I/O.
#![forbid(unsafe_code)]

use std::f64::consts::TAU;
mod calibration;
mod cellular;
pub mod control;
mod convolution;
mod delay;
mod detector;
pub mod dynamics;
mod envelope;
mod filter;
mod freeze;
mod granular;
mod lfo;
pub mod meter;
pub mod midi;
pub mod midi_output;
mod mixer;
mod modal;
mod modulation;
mod noise;
mod nonlinear;
mod oscillator;
mod pattern;
pub mod plan;
mod probe;
pub mod processor;
pub mod rack;
mod ramp;
mod reverb;
pub mod sample;
pub mod sequencer;
pub mod smf;
pub mod spectral;
pub mod spectrum;
mod spring;
pub mod transport;
pub mod tuning;
pub mod utility;
pub mod waveform;
mod wavetable;

/// A bounded, phase-continuous test oscillator with smoothed output gain.
#[derive(Debug, Clone)]
pub struct Voice {
    rate: f64,
    phase: f64,
    frequency: f64,
    gain: f64,
    target: f64,
}
impl Voice {
    pub fn new(sample_rate: u32) -> Option<Self> {
        (8_000..=384_000).contains(&sample_rate).then_some(Self {
            rate: f64::from(sample_rate),
            phase: 0.0,
            frequency: 220.0,
            gain: 0.0,
            target: 0.0,
        })
    }
    pub fn set_frequency(&mut self, hz: f64) -> bool {
        if !hz.is_finite() || !(0.0..=self.rate * 0.45).contains(&hz) {
            return false;
        }
        self.frequency = hz;
        true
    }
    pub fn set_gain(&mut self, gain: f64) -> bool {
        if !gain.is_finite() || !(0.0..=0.2).contains(&gain) {
            return false;
        }
        self.target = gain;
        true
    }
    pub fn sample(&mut self) -> f32 {
        // 5 ms time constant, independent of the caller's block size.
        self.gain += (self.target - self.gain) / (self.rate * 0.005);
        let value = (self.phase * TAU).sin() * self.gain;
        self.phase = (self.phase + self.frequency / self.rate).fract();
        value as f32
    }
    pub fn render(&mut self, output: &mut [f32]) {
        output.iter_mut().for_each(|sample| *sample = self.sample());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_rates_are_bounded() {
        assert!(Voice::new(7999).is_none());
        assert!(Voice::new(384001).is_none());
        assert!(Voice::new(8000).is_some());
        assert!(Voice::new(384000).is_some());
    }
    #[test]
    fn invalid_controls_do_not_change_state() {
        let mut a = Voice::new(48000).unwrap();
        let mut b = a.clone();
        for bad in [f64::NAN, f64::INFINITY, -1.0, 21601.0] {
            assert!(!a.set_frequency(bad));
        }
        for bad in [f64::NAN, f64::INFINITY, -1.0, 0.201] {
            assert!(!a.set_gain(bad));
        }
        assert!(a.set_gain(0.1));
        assert!(b.set_gain(0.1));
        let mut x = [0.0; 256];
        let mut y = [0.0; 256];
        a.render(&mut x);
        b.render(&mut y);
        assert_eq!(x, y);
    }
    #[test]
    fn silence_and_block_partition_invariance() {
        let mut a = Voice::new(48000).unwrap();
        let mut silent = [9.0; 256];
        a.render(&mut silent);
        assert_eq!(silent, [0.0; 256]);
        assert!(a.set_frequency(440.0));
        assert!(a.set_gain(0.2));
        let mut b = a.clone();
        let mut x = [0.0; 4096];
        let mut y = [0.0; 4096];
        a.render(&mut x);
        for chunk in y.chunks_mut(113) {
            b.render(chunk);
        }
        assert_eq!(x, y);
        assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 0.2));
        assert!(x.iter().any(|v| v.abs() > 0.15));
        assert!(a.set_gain(0.0));
        a.render(&mut x);
        assert!(x[4095].abs() < 0.0001);
    }
}
