//! Oscillators share phase and sample-rate state. No allocation on render.
use crate::ramp::Ramp;
use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Waveform {
    Sine,
    Saw,
    Triangle,
    Pulse,
    Wavetable,
    HardSync,
    FrequencyModulation,
    PhaseModulation,
    Additive,
    Sub,
    Unison,
}

#[derive(Debug, Clone, Default)]
struct SyncState {
    high: bool,
    reset: bool,
    previous: f64,
    offset: f64,
    remaining: u32,
    total: u32,
}

impl SyncState {
    fn gate(&mut self, gate: f64) {
        let high = gate >= 0.5;
        self.reset = high && !self.high;
        self.high = high;
    }

    fn correct(&mut self, raw: f64, rate: f64) -> f64 {
        if self.reset {
            self.offset = self.previous - raw;
            self.total = (rate * 0.00015).round().clamp(2.0, 64.0) as u32;
            self.remaining = self.total;
            self.reset = false;
        }
        let x = if self.remaining > 0 {
            let t = f64::from(self.remaining) / f64::from(self.total);
            self.remaining -= 1;
            // Compact cubic transition: exact starting value and zero slope
            // at either end. Retriggers use the actual preceding output.
            raw + self.offset * t * t * (3.0 - 2.0 * t)
        } else {
            raw
        };
        self.previous = x.clamp(-1.0, 1.0);
        self.previous
    }
}

#[derive(Debug, Clone)]
struct UnisonState {
    phases: [f64; 6],
    ratios: [f64; 6],
    cached_cents: f64,
    spread: Ramp,
    voices: Ramp,
}

impl Default for UnisonState {
    fn default() -> Self {
        Self {
            phases: [0.0; 6],
            ratios: [1.0; 6],
            cached_cents: -1.0,
            spread: Ramp::new(12.0),
            voices: Ramp::new(3.0),
        }
    }
}

impl UnisonState {
    fn sample(&mut self, phase: f64, step: f64) -> f64 {
        let cents = self.spread.tick();
        if cents != self.cached_cents {
            for pair in 0..3 {
                let ratio = (cents * (pair + 1) as f64 / 3600.0).exp2();
                self.ratios[pair * 2] = 1.0 / ratio;
                self.ratios[pair * 2 + 1] = ratio;
            }
            self.cached_cents = cents;
        }
        let voices = self.voices.tick();
        let mut value = (phase * TAU).sin();
        let mut weight_sum = 1.0;
        // Always advance dormant voices. A voice-count sweep can fade each
        // symmetric pair in without resetting their phases or shifting pitch.
        for pair in 0..3 {
            let weight = ((voices - (pair * 2 + 1) as f64) * 0.5).clamp(0.0, 1.0);
            let i = pair * 2;
            if weight > 0.0 {
                value += weight * ((self.phases[i] * TAU).sin() + (self.phases[i + 1] * TAU).sin());
                weight_sum += 2.0 * weight;
            }
            for j in i..=i + 1 {
                self.phases[j] = (self.phases[j] + (step * self.ratios[j]).min(0.45)).fract();
            }
        }
        (value / weight_sum).clamp(-1.0, 1.0)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Oscillator {
    waveform: Waveform,
    phase: f64,
    frequency: Ramp,
    width: Ramp,
    morph: Ramp,
    sync: Option<SyncState>,
    fm_depth: Ramp,
    fm_offset: Ramp,
    pm_depth: Ramp,
    phase_offset: Ramp,
    partials: Ramp,
    sub_octaves: Ramp,
    reset_phase: f64,
    reset_high: bool,
    unison: Option<Box<UnisonState>>,
    aux: f64,
    tables: Option<&'static crate::wavetable::Bank>,
    user_tables: Option<std::sync::Arc<[crate::wavetable::Bank]>>,
}

impl Oscillator {
    pub(crate) fn new(waveform: Waveform) -> Self {
        Self {
            waveform,
            phase: 0.0,
            frequency: Ramp::new(220.0),
            width: Ramp::new(0.5),
            morph: Ramp::new(0.0),
            sync: (waveform == Waveform::HardSync).then(SyncState::default),
            fm_depth: Ramp::new(100.0),
            fm_offset: Ramp::new(0.),
            pm_depth: Ramp::new(0.25),
            phase_offset: Ramp::new(0.0),
            partials: Ramp::new(8.0),
            sub_octaves: Ramp::new(1.0),
            reset_phase: 0.0,
            reset_high: false,
            unison: (waveform == Waveform::Unison).then(|| Box::new(UnisonState::default())),
            aux: 0.0,
            tables: (waveform == Waveform::Wavetable).then(crate::wavetable::tables),
            user_tables: None,
        }
    }

    pub(crate) fn set_width(&mut self, width: f64) -> bool {
        if self.waveform != Waveform::Pulse || !width.is_finite() || !(0.01..=0.99).contains(&width)
        {
            return false;
        }
        self.width.set_now(width);
        true
    }

    pub(crate) fn set_frequency(&mut self, hz: f64, rate: f64) -> bool {
        if !hz.is_finite() || !(0.0..=rate * 0.45).contains(&hz) {
            return false;
        }
        self.frequency.set_now(hz);
        true
    }

    pub(crate) fn smooth_frequency(&mut self, hz: f64, rate: f64) -> bool {
        if !hz.is_finite() || !(0.0..=rate * 0.45).contains(&hz) {
            return false;
        }
        self.frequency.target(hz, rate);
        true
    }
    pub(crate) fn smooth_width(&mut self, width: f64, rate: f64) -> bool {
        if self.waveform != Waveform::Pulse || !width.is_finite() || !(0.01..=0.99).contains(&width)
        {
            return false;
        }
        self.width.target(width, rate);
        true
    }
    pub(crate) fn is_wavetable(&self) -> bool {
        self.waveform == Waveform::Wavetable
    }
    pub(crate) fn user_table_cycles(&self) -> usize {
        self.user_tables.as_ref().map_or(0, |b| b.len())
    }
    pub(crate) fn load_user_table(&mut self, buffer: &crate::sample::SampleBuffer) -> bool {
        if !self.is_wavetable() {
            return false;
        }
        let Some(banks) = crate::wavetable::from_sample(buffer) else {
            return false;
        };
        self.user_tables = Some(banks);
        true
    }
    pub(crate) fn set_morph(&mut self, value: f64, rate: Option<f64>) -> bool {
        if self.waveform != Waveform::Wavetable || !(0.0..=1.0).contains(&value) {
            return false;
        }
        if let Some(rate) = rate {
            self.morph.target(value, rate);
        } else {
            self.morph.set_now(value);
        }
        true
    }

    pub(crate) fn set_fm_offset(&mut self, value: f64, rate: Option<f64>) -> bool {
        if self.waveform != Waveform::FrequencyModulation || !(-20000. ..=20000.).contains(&value) {
            return false;
        }
        if let Some(rate) = rate {
            self.fm_offset.target(value, rate);
        } else {
            self.fm_offset.set_now(value);
        }
        true
    }
    pub(crate) fn set_fm_reset(&mut self, gate: f64) {
        if self.waveform != Waveform::FrequencyModulation {
            return;
        }
        let high = gate.is_finite() && gate >= 0.5;
        if high && !self.reset_high {
            self.phase = self.reset_phase;
        }
        self.reset_high = high;
    }
    pub(crate) fn set_fm_depth(&mut self, value: f64, rate: Option<f64>) -> bool {
        if self.waveform != Waveform::FrequencyModulation || !(0.0..=2000.0).contains(&value) {
            return false;
        }
        if let Some(rate) = rate {
            self.fm_depth.target(value, rate);
        } else {
            self.fm_depth.set_now(value);
        }
        true
    }

    pub(crate) fn set_phase_control(
        &mut self,
        parameter: u32,
        value: f64,
        rate: Option<f64>,
    ) -> bool {
        if self.waveform != Waveform::PhaseModulation {
            return false;
        }
        let ramp = match parameter {
            14 if (-1.0..=1.0).contains(&value) => &mut self.phase_offset,
            15 if (0.0..=4.0).contains(&value) => &mut self.pm_depth,
            _ => return false,
        };
        if let Some(rate) = rate {
            ramp.target(value, rate);
        } else {
            ramp.set_now(value);
        }
        true
    }

    pub(crate) fn set_partials(&mut self, value: f64, rate: Option<f64>) -> bool {
        if self.waveform != Waveform::Additive || !(1.0..=16.0).contains(&value) {
            return false;
        }
        if let Some(rate) = rate {
            self.partials.target(value, rate);
        } else {
            self.partials.set_now(value);
        }
        true
    }

    pub(crate) fn set_sub_octaves(&mut self, value: f64, rate: Option<f64>) -> bool {
        if self.waveform != Waveform::Sub || !(1.0..=3.0).contains(&value) {
            return false;
        }
        if let Some(rate) = rate {
            self.sub_octaves.target(value, rate);
        } else {
            self.sub_octaves.set_now(value);
        }
        true
    }

    pub(crate) fn set_unison(&mut self, parameter: u32, value: f64, rate: Option<f64>) -> bool {
        let Some(state) = &mut self.unison else {
            return false;
        };
        let ramp = match parameter {
            22 if (1.0..=7.0).contains(&value) => &mut state.voices,
            23 if (0.0..=100.0).contains(&value) => &mut state.spread,
            _ => return false,
        };
        if let Some(rate) = rate {
            ramp.target(value, rate);
        } else {
            ramp.set_now(value);
        }
        true
    }

    fn supports_reset(&self) -> bool {
        matches!(
            self.waveform,
            Waveform::Sine | Waveform::Additive | Waveform::Sub
        )
    }

    /// The target phase is sampled on the next rising edge, not while held.
    pub(crate) fn set_reset_phase(&mut self, value: f64) -> bool {
        if !(self.supports_reset() || self.waveform == Waveform::FrequencyModulation)
            || !(0.0..=1.0).contains(&value)
        {
            return false;
        }
        self.reset_phase = value.fract();
        true
    }

    pub(crate) fn set_aux(&mut self, signal: f64) {
        self.aux = if signal.is_finite() { signal } else { 0.0 };
        if self.supports_reset() {
            let high = self.aux >= 0.5;
            if high && !self.reset_high {
                self.phase = self.reset_phase;
            }
            self.reset_high = high;
        }
        if let Some(state) = &mut self.sync {
            state.gate(self.aux);
            if state.reset {
                self.phase = 0.0;
            }
        }
    }

    pub(crate) fn sample(&mut self, rate: f64, pitch_cv: f64) -> f64 {
        let frequency = self.frequency.tick();
        let width = self.width.tick();
        let hz = if pitch_cv == 0.0 {
            frequency
        } else {
            frequency * pitch_cv.clamp(-10.0, 10.0).exp2()
        };
        let step = if self.waveform == Waveform::Sub {
            (hz * (-self.sub_octaves.tick()).exp2() / rate).min(0.45)
        } else if self.waveform == Waveform::FrequencyModulation {
            // Signed Hz deviation, not octave modulation. Through-zero motion
            // naturally reverses the phase accumulator.
            let step = hz / rate + self.aux.clamp(-1.0, 1.0) * self.fm_depth.tick() / rate;
            let offset = self.fm_offset.tick();
            (if offset == 0. {
                step
            } else {
                step + offset / rate
            })
            .clamp(-0.45, 0.45)
        } else {
            (hz / rate).min(0.45)
        };
        let value = match self.waveform {
            Waveform::Sine | Waveform::FrequencyModulation | Waveform::Sub => {
                (self.phase * TAU).sin()
            }
            // Offset changes the read position only; the carrier clock keeps
            // advancing independently, even with a constant modulation input.
            Waveform::PhaseModulation => ((self.phase
                + self.phase_offset.tick()
                + self.aux.clamp(-1.0, 1.0) * self.pm_depth.tick())
                * TAU)
                .sin(),
            // A polynomial band-limited step suppresses the discontinuity at the wrap.
            Waveform::Pulse => {
                let high = if self.phase < width { 1.0 } else { -1.0 };
                (high + correction(self.phase, step)
                    - correction((self.phase + 1.0 - width).fract(), step))
                .clamp(-1.0, 1.0)
            }
            Waveform::Triangle => triangle(self.phase, step),
            Waveform::Additive => additive(self.phase, step, self.partials.tick()),
            Waveform::Unison => self
                .unison
                .as_mut()
                .expect("compiled voice bank")
                .sample(self.phase, step),
            Waveform::Wavetable => {
                let amount = self.morph.tick();
                if let Some(banks) = &self.user_tables {
                    crate::wavetable::user_morph(banks, self.phase, step, amount)
                } else {
                    crate::wavetable::morph(
                        self.tables.expect("compiled table"),
                        self.phase,
                        step,
                        amount,
                    )
                }
            }
            Waveform::Saw | Waveform::HardSync => {
                2.0 * self.phase - 1.0 - correction(self.phase, step)
            }
        };
        self.phase = if self.waveform == Waveform::FrequencyModulation {
            (self.phase + step).rem_euclid(1.0)
        } else {
            (self.phase + step).fract()
        };
        if let Some(state) = &mut self.sync {
            state.correct(value, rate)
        } else {
            value
        }
    }
}

// A normalized analytic harmonic series. Fractional counts and spectral
// fading avoid a discontinuous jump as partials enter or leave the safe band.
fn additive(phase: f64, step: f64, count: f64) -> f64 {
    let (sin, cos) = (phase * TAU).sin_cos();
    let mut sum = sin;
    let mut norm = 1.0;
    let mut previous = 0.0;
    let mut harmonic = sin;
    for n in 2..=16 {
        let n = f64::from(n);
        let amount = (count - n + 1.0).clamp(0.0, 1.0) * ((0.45 - n * step) / 0.05).clamp(0.0, 1.0);
        if amount == 0.0 {
            break;
        }
        let next = 2.0 * cos * harmonic - previous;
        previous = harmonic;
        harmonic = next;
        let weight = amount / n;
        sum += harmonic * weight;
        norm += weight;
    }
    (sum / norm).clamp(-1.0, 1.0)
}

// Smooth the slope discontinuities using the integral of a triangular kernel.
// This local polynomial approximation attenuates above-Nyquist harmonics without
// an accumulator, allocation, or frequency-dependent phase shift.
fn triangle(phase: f64, step: f64) -> f64 {
    let base = 1.0 - 4.0 * (phase - 0.5).abs();
    if step == 0.0 {
        return base;
    }
    let low = phase.min(1.0 - phase);
    let high = (phase - 0.5).abs();
    let corner = |distance: f64| {
        let t = (1.0 - distance / step).max(0.0);
        t * t * t
    };
    base + (4.0 / 3.0) * step * (corner(low) - corner(high))
}

fn correction(phase: f64, step: f64) -> f64 {
    if step <= 0.0 {
        return 0.0;
    }
    if phase < step {
        let x = phase / step;
        x + x - x * x - 1.0
    } else if phase > 1.0 - step {
        let x = (phase - 1.0) / step;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pulse_width_controls_duty_cycle_and_rejects_invalid_values() {
        let mut osc = Oscillator::new(Waveform::Pulse);
        osc.frequency.set_now(100.0);
        assert!(osc.set_width(0.25));
        for x in [0.0, 1.0, f64::NAN, f64::INFINITY] {
            assert!(!osc.set_width(x));
        }
        let sum = (0..80).map(|_| osc.sample(8000.0, 0.0)).sum::<f64>();
        assert!((sum / 80.0 + 0.5).abs() < 1e-10);
        assert!(!Oscillator::new(Waveform::Sine).set_width(0.25));
    }

    #[test]
    fn triangle_rounds_corners_and_preserves_linear_segments() {
        let mut osc = Oscillator::new(Waveform::Triangle);
        osc.frequency.set_now(1000.0);
        let expected = [
            -5.0 / 6.0,
            -0.5,
            0.0,
            0.5,
            5.0 / 6.0,
            0.5,
            0.0,
            -0.5,
            -5.0 / 6.0,
        ];
        for e in expected {
            assert!((osc.sample(8000.0, 0.0) - e).abs() < 1e-12);
        }
    }

    #[test]
    fn triangle_alias_energy_falls_without_losing_the_fundamental() {
        // A bin-centred tone: only the fundamental and third harmonic fit
        // below Nyquist. All remaining energy is distortion from folded harmonics.
        const N: usize = 4096;
        const BIN: usize = 673;
        let step = BIN as f64 / N as f64;
        let power = |samples: &[f64], bin: usize| {
            let (re, im) = samples
                .iter()
                .enumerate()
                .fold((0.0, 0.0), |(re, im), (i, x)| {
                    let (sin, cos) = (TAU * bin as f64 * i as f64 / N as f64).sin_cos();
                    (re + x * cos, im + x * sin)
                });
            2.0 * (re * re + im * im) / (N * N) as f64
        };
        let residual = |samples: &[f64]| {
            let total = samples.iter().map(|x| x * x).sum::<f64>() / N as f64;
            total - power(samples, BIN) - power(samples, BIN * 3)
        };
        let raw: Vec<_> = (0..N)
            .map(|i| 1.0 - 4.0 * ((i as f64 * step).fract() - 0.5).abs())
            .collect();
        let smooth: Vec<_> = (0..N)
            .map(|i| triangle((i as f64 * step).fract(), step))
            .collect();
        assert!(residual(&smooth) < residual(&raw) * 0.2);
        assert!(power(&smooth, BIN) > power(&raw, BIN) * 0.8);
    }

    #[test]
    fn triangle_sweeps_at_supported_rates_and_zero_frequency() {
        assert_eq!(triangle(0.0, 0.0), -1.0);
        for rate in [8000.0, 44100.0, 48000.0, 96000.0, 384000.0] {
            let mut osc = Oscillator::new(Waveform::Triangle);
            for i in 0..=512 {
                assert!(osc.smooth_frequency(rate * 0.45 * f64::from(i) / 512.0, rate));
                for _ in 0..8 {
                    let x = osc.sample(rate, 0.0);
                    assert!(x.is_finite() && (-1.0..=1.0).contains(&x));
                }
            }
        }
        for step in [0.01, 0.125, 0.45] {
            assert!((triangle(0.0, step) - triangle(1.0 - 1e-9, step)).abs() < 1e-8);
            for i in 0..500 {
                let phase = f64::from(i) / 1000.0;
                assert!((triangle(phase, step) + triangle(phase + 0.5, step)).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn wavetable_morph_keeps_phase_and_ramps_exactly() {
        let mut wave = Oscillator::new(Waveform::Wavetable);
        let rate = 8000.0;
        assert!(wave.set_frequency(100.0, rate));
        for bad in [-0.1, 1.1, f64::NAN, f64::INFINITY] {
            assert!(!wave.set_morph(bad, None));
        }
        assert!(!Oscillator::new(Waveform::Sine).set_morph(0.5, None));
        let bank = wave.tables.unwrap();
        assert!(wave.set_morph(0.25, None));
        wave.sample(rate, 0.0);
        assert_eq!(wave.phase, 100.0 / rate);
        assert!(wave.set_morph(1.0, Some(rate)));
        for i in 1..=40 {
            let previous = wave.phase;
            let expected = crate::wavetable::morph(
                bank,
                previous,
                100.0 / rate,
                0.25 + 0.75 * f64::from(i) / 40.0,
            );
            assert!((wave.sample(rate, 0.0) - expected).abs() < 1e-12);
            assert_eq!(wave.phase, (previous + 100.0 / rate).fract());
        }
        assert_eq!(wave.morph.current(), 1.0);
        assert!(wave.set_morph(0.0, Some(rate)));
        wave.sample(rate, 0.0);
        let before = wave.morph.current();
        assert!(wave.set_morph(0.5, Some(rate)));
        wave.sample(rate, 0.0);
        assert!((wave.morph.current() - (before + (0.5 - before) / 40.0)).abs() < 1e-12);
    }

    #[test]
    fn hard_sync_rising_edge_resets_phase_without_a_step_and_rearms() {
        for rate in [8000.0, 48000.0, 384000.0] {
            let mut osc = Oscillator::new(Waveform::HardSync);
            let mut reference = Oscillator::new(Waveform::Saw);
            assert!(osc.set_frequency(rate * 0.037, rate));
            assert!(reference.set_frequency(rate * 0.037, rate));
            let mut previous = 0.0;
            for _ in 0..13 {
                previous = osc.sample(rate, 0.0);
                assert_eq!(previous, reference.sample(rate, 0.0));
            }
            osc.set_aux(1.0);
            assert_eq!(osc.phase, 0.0);
            assert_eq!(osc.sample(rate, 0.0), previous);
            reference.phase = 0.0;
            reference.sample(rate, 0.0);
            for i in 1..100 {
                osc.set_aux(1.0);
                let actual = osc.sample(rate, 0.0);
                let expected = reference.sample(rate, 0.0);
                assert!(actual.is_finite() && actual.abs() <= 1.0);
                assert_eq!(osc.phase, reference.phase);
                if i >= (rate * 0.00015).round().clamp(2.0, 64.0) as u32 {
                    assert_eq!(actual, expected);
                }
            }
            osc.set_aux(0.0);
            previous = osc.sample(rate, 0.0);
            osc.set_aux(1.0);
            assert_eq!(osc.sample(rate, 0.0), previous);
            osc.set_aux(0.0);
            previous = osc.sample(rate, 0.0);
            // Retrigger during the previous transition.
            osc.set_aux(1.0);
            assert_eq!(osc.sample(rate, 0.0), previous);
        }
        let mut wave = Oscillator::new(Waveform::Wavetable);
        wave.sample(48000.0, 0.0);
        let phase = wave.phase;
        wave.set_aux(1.0);
        assert_eq!(wave.phase, phase);
    }

    #[test]
    fn frequency_modulation_is_signed_hz_and_through_zero_preserves_phase() {
        let mut fm = Oscillator::new(Waveform::FrequencyModulation);
        let rate = 8000.0;
        assert!(fm.set_frequency(100.0, rate));
        assert!(fm.set_fm_depth(200.0, None));
        for bad in [-1.0, 2001.0, f64::NAN] {
            assert!(!fm.set_fm_depth(bad, None));
        }
        assert!(!Oscillator::new(Waveform::Sine).set_fm_depth(100.0, None));
        for (cv, hz) in [
            (0.0, 100.0),
            (0.5, 200.0),
            (-0.5, 0.0),
            (-1.0, -100.0),
            (99.0, 300.0),
            (f64::NAN, 100.0),
        ] {
            fm.set_aux(cv);
            let phase = fm.phase;
            assert_eq!(fm.sample(rate, 0.0), (TAU * phase).sin());
            assert!((fm.phase - (phase + hz / rate).rem_euclid(1.0)).abs() < 1e-12);
        }
        fm.phase = 0.0;
        fm.set_aux(-1.0);
        fm.sample(rate, 0.0);
        assert!((fm.phase - 0.9875).abs() < 1e-12);
        assert!(fm.set_frequency(3600.0, rate));
        fm.set_aux(1.0);
        let before = fm.phase;
        fm.sample(rate, 1.0);
        assert!((fm.phase - (before + 0.45).rem_euclid(1.0)).abs() < 1e-12);
        assert!(fm.set_fm_depth(0.0, Some(rate)));
        for _ in 0..40 {
            fm.sample(rate, 0.0);
        }
        assert_eq!(fm.fm_depth.current(), 0.0);
    }

    #[test]
    fn through_zero_offset_and_independent_reset_preserve_signed_clock() {
        let mut fm = Oscillator::new(Waveform::FrequencyModulation);
        let rate = 48000.;
        assert!(fm.set_frequency(1000., rate));
        assert!(fm.set_fm_depth(500., None));
        assert!(fm.set_fm_offset(-1000., None));
        assert!(fm.set_reset_phase(0.25));
        fm.set_aux(-1.);
        fm.set_fm_reset(1.);
        for i in 0..96 {
            fm.set_fm_reset(1.);
            let expected = (TAU * (0.25 - f64::from(i) * 500. / rate)).sin();
            assert!((fm.sample(rate, 0.) - expected).abs() < 1e-12);
        }
        fm.set_aux(0.);
        let phase = fm.phase;
        for _ in 0..50 {
            assert_eq!(fm.sample(rate, 0.), (phase * TAU).sin());
            assert_eq!(fm.phase, phase);
        }
        fm.set_fm_reset(0.);
        fm.set_fm_reset(1.);
        assert!((fm.sample(rate, 0.) - 1.).abs() < 1e-12);
        assert!(fm.set_fm_offset(0., Some(rate)));
        let prior = fm.phase;
        for _ in 0..240 {
            fm.sample(rate, 0.);
        }
        assert_eq!(fm.fm_offset.current(), 0.);
        assert_ne!(fm.phase, prior);
        for bad in [-20001., 20001., f64::NAN] {
            assert!(!fm.set_fm_offset(bad, None));
        }
        assert!(!Oscillator::new(Waveform::Sine).set_fm_offset(0., None));
    }

    #[test]
    fn phase_modulation_changes_read_phase_not_the_carrier_clock() {
        let mut pm = Oscillator::new(Waveform::PhaseModulation);
        let rate = 8000.0;
        assert!(pm.set_frequency(100.0, rate));
        assert!(pm.set_phase_control(14, 0.25, None));
        assert!(pm.set_phase_control(15, 0.5, None));
        for (code, bad) in [
            (14, -1.1),
            (14, 1.1),
            (15, -0.1),
            (15, 4.1),
            (15, f64::NAN),
            (16, 0.0),
        ] {
            assert!(!pm.set_phase_control(code, bad, None));
        }
        assert!(!Oscillator::new(Waveform::Sine).set_phase_control(14, 0.25, None));
        for cv in [0.0, 0.5, -0.5, 2.0, -2.0, f64::INFINITY] {
            pm.set_aux(cv);
            let phase = pm.phase;
            let v = if cv.is_finite() {
                cv.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            assert!((pm.sample(rate, 0.0) - ((phase + 0.25 + v * 0.5) * TAU).sin()).abs() < 1e-12);
            assert_eq!(pm.phase, (phase + 100.0 / rate).fract());
        }
        pm.set_aux(0.5);
        assert!(pm.set_phase_control(14, -0.25, Some(rate)));
        assert!(pm.set_phase_control(15, 0.0, Some(rate)));
        for i in 1..=40 {
            let phase = pm.phase;
            let t = f64::from(i) / 40.0;
            let expected = ((phase + 0.25 - 0.5 * t + 0.25 * (1.0 - t)) * TAU).sin();
            assert!((pm.sample(rate, 0.0) - expected).abs() < 1e-12);
            assert_eq!(pm.phase, (phase + 100.0 / rate).fract());
        }
        assert_eq!(pm.phase_offset.current(), -0.25);
        assert_eq!(pm.pm_depth.current(), 0.0);
    }

    #[test]
    fn additive_matches_independent_partial_sum_and_safe_band_fade() {
        for phase in (0..256).map(|i| f64::from(i) / 256.0) {
            for step in [0.0, 0.01, 0.085, 0.21, 0.225, 0.45] {
                for count in [1.0, 1.5, 8.0, 15.5, 16.0] {
                    let mut sum = (phase * TAU).sin();
                    let mut norm = 1.0;
                    for n in 2..=16 {
                        let n = f64::from(n);
                        let weight = (count - n + 1.0).clamp(0.0_f64, 1.0)
                            * ((0.45 - n * step) / 0.05).clamp(0.0, 1.0)
                            / n;
                        sum += weight * (n * phase * TAU).sin();
                        norm += weight;
                    }
                    let actual = additive(phase, step, count);
                    assert!((actual - sum / norm).abs() < 1e-11);
                    assert!(actual.abs() <= 1.0);
                }
            }
        }
        assert_eq!(additive(0.25, 0.45, 16.0), 1.0);
        for boundary in [0.4 / 3.0, 0.45 / 3.0] {
            assert!(
                (additive(0.12, boundary - 1e-9, 8.0) - additive(0.12, boundary + 1e-9, 8.0)).abs()
                    < 1e-6
            );
        }
    }

    #[test]
    fn additive_count_ramps_with_stable_phase() {
        let mut osc = Oscillator::new(Waveform::Additive);
        let rate = 8000.0;
        assert!(osc.set_frequency(100.0, rate));
        assert!(osc.set_partials(1.0, None));
        for bad in [0.99, 16.01, f64::NAN, f64::INFINITY] {
            assert!(!osc.set_partials(bad, None));
        }
        assert!(!Oscillator::new(Waveform::Sine).set_partials(4.0, None));
        assert!(osc.set_partials(16.0, Some(rate)));
        for i in 1..=40 {
            let phase = osc.phase;
            let expected = additive(phase, 100.0 / rate, 1.0 + 15.0 * f64::from(i) / 40.0);
            assert!((osc.sample(rate, 0.0) - expected).abs() < 1e-12);
            assert_eq!(osc.phase, (phase + 100.0 / rate).fract());
        }
        assert_eq!(osc.partials.current(), 16.0);
    }

    #[test]
    fn sub_oscillator_exact_octaves_and_glide_preserve_phase() {
        let mut sub = Oscillator::new(Waveform::Sub);
        let rate = 8000.0;
        assert!(sub.set_frequency(800.0, rate));
        for octaves in [1.0, 2.0, 3.0] {
            assert!(sub.set_sub_octaves(octaves, None));
            for cv in [-1.0, 0.0, 1.0] {
                let phase = sub.phase;
                let expected = (phase + 800.0 * (cv - octaves).exp2() / rate).fract();
                assert_eq!(sub.sample(rate, cv), (phase * TAU).sin());
                assert!((sub.phase - expected).abs() < 1e-12);
            }
        }
        assert!(sub.set_sub_octaves(1.0, Some(rate)));
        for i in 1..=40 {
            let phase = sub.phase;
            let octave = 3.0 - 2.0 * f64::from(i) / 40.0;
            sub.sample(rate, 0.0);
            assert!((sub.phase - (phase + 800.0 * (-octave).exp2() / rate).fract()).abs() < 1e-12);
        }
        for bad in [0.0, 4.0, f64::INFINITY, f64::NAN] {
            assert!(!sub.set_sub_octaves(bad, None));
        }
        assert!(!Oscillator::new(Waveform::Sine).set_sub_octaves(1.0, None));
    }

    #[test]
    fn phase_aligned_reset_is_rising_edge_only_and_wrapped() {
        for kind in [Waveform::Sine, Waveform::Additive, Waveform::Sub] {
            for rate in [8000.0, 48000.0, 384000.0] {
                let mut osc = Oscillator::new(kind);
                assert!(osc.set_frequency(100.0, rate));
                for bad in [-0.1, 1.1, f64::NAN] {
                    assert!(!osc.set_reset_phase(bad));
                }
                osc.sample(rate, 0.0);
                let before = osc.phase;
                assert!(osc.set_reset_phase(0.25));
                assert_eq!(osc.phase, before);
                osc.set_aux(0.49);
                assert_eq!(osc.phase, before);
                osc.set_aux(0.5);
                assert_eq!(osc.phase, 0.25);
                let mut reference = osc.clone();
                assert_eq!(osc.sample(rate, 0.0), reference.sample(rate, 0.0));
                let before = osc.phase;
                assert!(osc.set_reset_phase(0.75));
                osc.set_aux(1.0);
                assert_eq!(osc.phase, before);
                osc.set_aux(f64::NAN);
                osc.set_aux(1.0);
                assert_eq!(osc.phase, 0.75);
                osc.set_aux(0.0);
                assert!(osc.set_reset_phase(1.0));
                osc.set_aux(1.0);
                assert_eq!(osc.phase, 0.0);
            }
        }
        assert!(!Oscillator::new(Waveform::HardSync).set_reset_phase(0.25));
    }

    #[test]
    fn unison_matches_independent_symmetric_voice_bank_and_normalizes() {
        let rate = 48000.0;
        let step = 440.0 / rate;
        for voices in [1.0, 2.0, 3.0, 5.5, 7.0] {
            let mut osc = Oscillator::new(Waveform::Unison);
            assert!(osc.set_frequency(440.0, rate));
            assert!(osc.set_unison(22, voices, None));
            assert!(osc.set_unison(23, 60.0, None));
            let mut phases = [0.0_f64; 7];
            for _ in 0..1024 {
                let mut value = (phases[0] * TAU).sin();
                let mut norm = 1.0;
                for pair in 0..3 {
                    let weight = ((voices - (pair * 2 + 1) as f64) / 2.0).clamp(0.0, 1.0);
                    for side in 0..2 {
                        let i = 1 + pair * 2 + side;
                        let sign = if side == 0 { -1.0 } else { 1.0 };
                        let ratio = (sign * 60.0 * (pair + 1) as f64 / 3600.0).exp2();
                        value += weight * (phases[i] * TAU).sin();
                        phases[i] = (phases[i] + step * ratio).fract();
                        norm += weight;
                    }
                }
                let actual = osc.sample(rate, 0.0);
                assert!((actual - value / norm).abs() < 1e-10);
                assert!(actual.abs() <= 1.0);
                phases[0] = (phases[0] + step).fract();
            }
        }
    }

    #[test]
    fn unison_ramps_controls_without_reinitializing_dormant_voices() {
        let mut osc = Oscillator::new(Waveform::Unison);
        for (id, bad) in [
            (22, 0.0),
            (22, 8.0),
            (23, -1.0),
            (23, 101.0),
            (23, f64::NAN),
            (24, 1.0),
        ] {
            assert!(!osc.set_unison(id, bad, None));
        }
        assert!(!Oscillator::new(Waveform::Sine).set_unison(22, 3.0, None));
        assert!(osc.set_unison(22, 1.0, None));
        assert!(osc.set_unison(23, 0.0, None));
        for _ in 0..31 {
            osc.sample(8000.0, 0.0);
        }
        assert_eq!(osc.unison.as_ref().unwrap().phases, [osc.phase; 6]);
        let phases = osc.unison.as_ref().unwrap().phases;
        assert!(osc.set_unison(22, 7.0, Some(8000.0)));
        assert!(osc.set_unison(23, 100.0, Some(8000.0)));
        assert_eq!(osc.unison.as_ref().unwrap().phases, phases);
        for _ in 0..40 {
            assert!(osc.sample(8000.0, 4.0).abs() <= 1.0);
        }
        let state = osc.unison.as_ref().unwrap();
        assert_eq!(state.voices.current(), 7.0);
        assert_eq!(state.spread.current(), 100.0);
        assert!(state.phases.iter().all(|v| (0.0..1.0).contains(v)));
    }

    #[test]
    fn saw_step_shape_and_wrap_are_corrected() {
        let mut oscillator = Oscillator::new(Waveform::Saw);
        oscillator.frequency.set_now(800.0);
        let mut actual: [f64; 11] = [0.0; 11];
        for x in &mut actual {
            *x = oscillator.sample(8000.0, 0.0);
        }
        let expected = [0.0, -0.8, -0.6, -0.4, -0.2, 0.0, 0.2, 0.4, 0.6, 0.8, 0.0];
        for (a, e) in actual.into_iter().zip(expected) {
            assert!((a - e).abs() < 1e-12);
        }
        assert_eq!(correction(0.0, 0.0), 0.0);
        assert!((correction(0.95, 0.1) - 0.25).abs() < 1e-12);
    }
}

#[cfg(test)]
mod live_control_tests {
    use super::*;
    #[test]
    fn immediate_and_smoothed_frequency_width_reject_invalid_and_preserve_phase() {
        let mut pulse = Oscillator::new(Waveform::Pulse);
        for bad in [f64::NAN, f64::INFINITY, -1.0, 4000.0] {
            assert!(!pulse.set_frequency(bad, 8000.0));
            assert!(!pulse.smooth_frequency(bad, 8000.0));
        }
        for bad in [f64::NAN, f64::INFINITY, 0.0, 1.0] {
            assert!(!pulse.smooth_width(bad, 8000.0));
        }
        assert!(pulse.set_frequency(0.0, 8000.0));
        assert!(pulse.sample(8000.0, 0.0).is_finite());
        assert!(pulse.smooth_frequency(400.0, 8000.0));
        assert!(pulse.smooth_width(0.25, 8000.0));
        for _ in 0..40 {
            assert!(pulse.sample(8000.0, 1.0).is_finite());
        }
        assert_eq!(pulse.frequency.current(), 400.0);
        assert_eq!(pulse.width.current(), 0.25);
        assert!(!Oscillator::new(Waveform::Sine).smooth_width(0.25, 8000.0));
    }
}

/// One deterministic phase accumulator, independent sine and cosine outputs.
/// The sockets are I/Q, not an implied stereo pair.
#[derive(Debug, Clone)]
pub(crate) struct QuadratureOscillator {
    rate: f64,
    hz: f64,
    phase: f64,
    reset_phase: f64,
    amplitude: f64,
    edge: crate::control::Edge,
}
impl QuadratureOscillator {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            rate: f64::from(rate),
            hz: 220.,
            phase: 0.,
            reset_phase: 0.,
            amplitude: 0.5,
            edge: Default::default(),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            419 if (20. ..=20000.).contains(&value) => self.hz = value,
            420 if (0. ..=1.).contains(&value) => self.reset_phase = value,
            421 if (0. ..=1.).contains(&value) => self.amplitude = value,
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, cv: f64, gate: f64) -> [f64; 2] {
        if self.edge.update(gate) {
            self.phase = self.reset_phase.rem_euclid(1.);
        }
        let (s, c) = (std::f64::consts::TAU * self.phase).sin_cos();
        let hz = (if cv == 0. {
            self.hz
        } else {
            self.hz * cv.clamp(-10., 10.).exp2()
        })
        .min(self.rate * 0.45);
        self.phase = (self.phase + hz / self.rate).rem_euclid(1.);
        [s * self.amplitude, c * self.amplitude]
    }
}
#[cfg(test)]
mod quadrature_tests {
    use super::*;
    #[test]
    fn exact_phase_relation_pitch_cv_and_hysteretic_reset() {
        let mut q = QuadratureOscillator::new(48000);
        assert!(q.control(419, 500.));
        assert!(q.control(421, 1.));
        for i in 0..128 {
            let [s, c] = q.sample(1., 0.);
            let (want_s, want_c) = (std::f64::consts::TAU * f64::from(i) / 48.).sin_cos();
            assert!((s - want_s).abs() < 1e-12 && (c - want_c).abs() < 1e-12);
            assert!((s * s + c * c - 1.).abs() < 1e-12);
        }
        assert!(q.control(420, 0.25));
        let [s, c] = q.sample(0., 1.);
        assert!((s - 1.).abs() < 1e-12 && c.abs() < 1e-12);
        let [_, c] = q.sample(0., 1.);
        assert!(c < 0.);
        q.sample(0., 0.);
        assert!((q.sample(0., 1.)[0] - 1.).abs() < 1e-12);
        for (id, v) in [(419, 19.), (420, 1.1), (421, -0.1), (999, 1.)] {
            assert!(!q.control(id, v));
            assert!(!q.control(id, f64::NAN));
        }
    }
    #[test]
    fn maximum_pitch_is_nyquist_safe_and_equal_power_at_every_supported_rate() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut q = QuadratureOscillator::new(rate);
            assert!(q.control(419, 20000.));
            let first = q.sample(10., 0.);
            assert_eq!(first, [0., 0.5]);
            assert!((q.phase - 0.45).abs() < 1e-12);
            for _ in 0..1000 {
                let [s, c] = q.sample(10., 0.);
                assert!((s * s + c * c - 0.25).abs() < 1e-12);
            }
        }
    }
}

/// Continuous adjacent-shape interpolation at a single phase. The existing
/// band-limited saw, triangle, and pulse kernels preserve their endpoints.
#[derive(Debug, Clone)]
pub(crate) struct AnalyticMorph {
    rate: f64,
    phase: f64,
    hz: Ramp,
    shape: Ramp,
    width: Ramp,
    reset_phase: f64,
    amplitude: Ramp,
    edge: crate::control::Edge,
}
impl AnalyticMorph {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            rate: f64::from(rate),
            phase: 0.,
            hz: Ramp::new(220.),
            shape: Ramp::new(0.),
            width: Ramp::new(0.5),
            reset_phase: 0.,
            amplitude: Ramp::new(0.5),
            edge: Default::default(),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            423 if (20. ..=20000.).contains(&value) => &mut self.hz,
            424 if (0. ..=3.).contains(&value) => &mut self.shape,
            425 if (0.05..=0.95).contains(&value) => &mut self.width,
            426 if (0. ..=1.).contains(&value) => {
                self.reset_phase = value.rem_euclid(1.);
                return true;
            }
            427 if (0. ..=1.).contains(&value) => &mut self.amplitude,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    fn wave(kind: usize, phase: f64, step: f64, width: f64) -> f64 {
        match kind {
            0 => (phase * TAU).sin(),
            1 => triangle(phase, step),
            2 => 2. * phase - 1. - correction(phase, step),
            _ => {
                let high = if phase < width { 1. } else { -1. };
                (high + correction(phase, step) - correction((phase + 1. - width).fract(), step))
                    .clamp(-1., 1.)
            }
        }
    }
    pub(crate) fn sample(&mut self, pitch: f64, morph_cv: f64, gate: f64) -> f64 {
        if self.edge.update(gate) {
            self.phase = self.reset_phase;
        }
        let hz = self.hz.tick();
        let step = (if pitch == 0. {
            hz
        } else {
            hz * pitch.clamp(-10., 10.).exp2()
        }) / self.rate;
        let step = step.min(0.45);
        let shape = (self.shape.tick() + morph_cv.clamp(-1., 1.)).clamp(0., 3.);
        let lo = shape.floor() as usize;
        let t = shape.fract();
        let width = self.width.tick();
        let a = Self::wave(lo, self.phase, step, width);
        let value = if lo == 3 || t == 0. {
            a
        } else {
            a + (Self::wave(lo + 1, self.phase, step, width) - a) * t
        };
        self.phase = (self.phase + step).fract();
        value.clamp(-1., 1.) * self.amplitude.tick()
    }
}
#[cfg(test)]
mod analytic_morph_tests {
    use super::*;
    #[test]
    fn endpoints_equal_original_kernels_and_adjacent_shapes_have_no_jumps() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut a = AnalyticMorph::new(rate);
            assert!(a.control(423, 1000., false));
            assert!(a.control(427, 1., false));
            let step = (1000. / f64::from(rate)).min(0.45);
            for i in 0..64 {
                let phase = f64::from(i) / 64.;
                for (kind, wave) in [
                    (0, Waveform::Sine),
                    (1, Waveform::Triangle),
                    (2, Waveform::Saw),
                    (3, Waveform::Pulse),
                ] {
                    let mut old = Oscillator::new(wave);
                    assert!(old.set_frequency(1000., f64::from(rate)));
                    old.phase = phase;
                    let mut new = a.clone();
                    new.phase = phase;
                    assert!(new.control(424, f64::from(kind), false));
                    assert!(
                        (old.sample(f64::from(rate), 0.).clamp(-1., 1.) - new.sample(0., 0., 0.))
                            .abs()
                            < 1e-12
                    );
                }
                for boundary in [1., 2.] {
                    let mut l = a.clone();
                    let mut r = a.clone();
                    l.phase = phase;
                    r.phase = phase;
                    assert!(l.control(424, boundary - 1e-8, false));
                    assert!(r.control(424, boundary + 1e-8, false));
                    assert!((l.sample(0., 0., 0.) - r.sample(0., 0., 0.)).abs() < 4e-8);
                    assert!((l.phase - (phase + step).fract()).abs() < 1e-12);
                }
            }
        }
    }
    #[test]
    fn live_morph_does_not_reset_phase_and_cv_moves_only_shape() {
        let mut a = AnalyticMorph::new(48000);
        assert!(a.control(423, 1000., false));
        assert!(a.control(427, 1., false));
        let mut b = a.clone();
        assert!(a.control(424, 3., true));
        for _ in 0..240 {
            a.sample(0., 0.5, 0.);
            b.sample(0., 0., 0.);
            assert_eq!(a.phase, b.phase);
        }
        assert_eq!(a.shape.current(), 3.);
        assert!(a.control(426, 0.25, true));
        assert!(a.control(424, 0., false));
        assert!((a.sample(0., 0., 1.) - 1.).abs() < 1e-12);
        assert!(a.sample(0., 0., 1.) < 1.);
        for (id, v) in [
            (423, 19.),
            (424, 3.1),
            (425, 0.),
            (426, -0.1),
            (427, 1.1),
            (999, 0.),
        ] {
            assert!(!a.control(id, v, true));
            assert!(!a.control(id, f64::NAN, false));
        }
    }
}
