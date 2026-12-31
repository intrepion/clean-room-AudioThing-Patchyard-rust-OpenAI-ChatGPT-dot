//! Original analytic wavetable bank. All tables are immutable and shared, not
//! imported recordings. Initialization occurs only during plan compilation.
use std::{f64::consts::TAU, sync::OnceLock};

const LENGTH: usize = 512;
const LEVELS: usize = 7;
pub(crate) type Bank = [[f32; LENGTH]; LEVELS];
static TABLES: OnceLock<Bank> = OnceLock::new();

pub(crate) fn tables() -> &'static Bank {
    TABLES.get_or_init(|| {
        let mut bank = [[0.0; LENGTH]; LEVELS];
        for i in 0..LENGTH {
            let phase = TAU * i as f64 / LENGTH as f64;
            let mut value = 0.75 * phase.sin();
            bank[0][i] = value as f32;
            for (level, table) in bank.iter_mut().enumerate().skip(1) {
                for n in ((1 << (level - 1)) + 1)..=(1 << level) {
                    let h = f64::from(n);
                    value += 0.35 * (phase * h).sin() / (h * h);
                }
                table[i] = value as f32;
            }
        }
        bank
    })
}

fn interpolate(table: &[f32; LENGTH], phase: f64) -> f64 {
    let offset = phase * LENGTH as f64;
    let i = offset as usize;
    let t = offset.fract();
    let a = f64::from(table[i]);
    a + t * (f64::from(table[(i + 1) % LENGTH]) - a)
}

pub(crate) fn sample(bank: &Bank, phase: f64, step: f64) -> f64 {
    // A band is introduced gradually only when every partial in it fits
    // within 45% of the sample rate. The blend is continuous at boundaries.
    let mut level = 0;
    while level + 1 < LEVELS && step * ((1 << (level + 1)) as f64) <= 0.45 {
        level += 1;
    }
    let a = interpolate(&bank[level], phase);
    if level == 0 {
        return a;
    }
    let t = if step == 0.0 {
        1.0
    } else {
        (0.45 / (step * ((1 << level) as f64)) - 1.0).clamp(0.0, 1.0)
    };
    let b = interpolate(&bank[level - 1], phase);
    b + t * (a - b)
}

/// Morph in place between the rich analytic waveform and its fundamental.
/// Both read identical phase and retain the same anti-alias band constraints.
pub(crate) fn morph(bank: &Bank, phase: f64, step: f64, amount: f64) -> f64 {
    if amount == 1.0 {
        return interpolate(&bank[0], phase);
    }
    let rich = sample(bank, phase, step);
    if amount == 0.0 {
        return rich;
    }
    rich + amount * (interpolate(&bank[0], phase) - rich)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_bank_matches_original_analytic_samples_and_wraps() {
        let bank = tables();
        assert!(std::ptr::eq(bank, tables()));
        for (level, table) in bank.iter().enumerate() {
            for (i, actual) in table.iter().enumerate() {
                let phase = TAU * i as f64 / LENGTH as f64;
                let want = 0.75 * phase.sin()
                    + (2..=(1 << level))
                        .map(|n| {
                            let h = f64::from(n);
                            0.35 * (h * phase).sin() / (h * h)
                        })
                        .sum::<f64>();
                assert!((f64::from(*actual) - want).abs() < 1e-7);
            }
        }
        assert_eq!(interpolate(&bank[0], 0.0), 0.0);
        let phase = 1.0 - 0.5 / LENGTH as f64;
        assert!(
            (interpolate(&bank[0], phase) - f64::from(bank[0][LENGTH - 1]) * 0.5).abs() < 1e-12
        );
    }

    #[test]
    fn morph_endpoints_and_midpoint_use_identical_phase() {
        let bank = tables();
        for i in 0..LENGTH {
            let phase = (i as f64 + 0.4) / LENGTH as f64;
            for step in [0.0, 0.01, 0.1, 0.45] {
                let rich = sample(bank, phase, step);
                let sine = interpolate(&bank[0], phase);
                assert_eq!(morph(bank, phase, step, 0.0), rich);
                assert_eq!(morph(bank, phase, step, 1.0), sine);
                assert!((morph(bank, phase, step, 0.5) - (rich + sine) * 0.5).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn high_pitch_removes_higher_partials_and_band_changes_are_continuous() {
        let bank = tables();
        for i in 0..LENGTH {
            let phase = i as f64 / LENGTH as f64;
            assert_eq!(sample(bank, phase, 0.45), f64::from(bank[0][i]));
            assert_eq!(sample(bank, phase, 0.0), f64::from(bank[LEVELS - 1][i]));
            for level in 1..LEVELS {
                let step = 0.45 / ((1 << level) as f64);
                let a = sample(bank, phase, step * (1.0 - 1e-9));
                let b = sample(bank, phase, step * (1.0 + 1e-9));
                assert!((a - b).abs() < 1e-8);
            }
            for step in [0.0, 0.001, 0.01, 0.1, 0.45] {
                assert!(sample(bank, phase, step).abs() <= 1.0);
            }
        }
    }
}
