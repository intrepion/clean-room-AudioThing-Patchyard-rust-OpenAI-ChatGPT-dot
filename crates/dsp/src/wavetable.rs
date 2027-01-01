//! Original analytic wavetable bank. All tables are immutable and shared, not
//! imported recordings. Initialization occurs only during plan compilation.
use std::{f64::consts::TAU, sync::OnceLock};

pub(crate) const LENGTH: usize = 512;
pub(crate) const MAX_USER_CYCLES: usize = 4;
pub(crate) const MAX_PLAN_USER_CYCLES: usize = 16;
const LEVELS: usize = 7;
pub(crate) type Bank = [[f32; LENGTH]; LEVELS];
pub(crate) const BANK_BYTES: usize = std::mem::size_of::<Bank>();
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

/// Prepare a bounded bank from explicitly supplied complete PCM cycles.
/// The WAV rate is not playback rate: each 512-frame segment is one cycle.
/// A shared gain across mip levels avoids clipping Fourier truncation peaks.
pub(crate) fn from_sample(buffer: &crate::sample::SampleBuffer) -> Option<std::sync::Arc<[Bank]>> {
    let frames = buffer.frames();
    if frames == 0 || !frames.is_multiple_of(LENGTH) || frames / LENGTH > MAX_USER_CYCLES {
        return None;
    }
    let mut banks = Vec::with_capacity(frames / LENGTH);
    for start in (0..frames).step_by(LENGTH) {
        let cycle: [f64; LENGTH] = std::array::from_fn(|i| {
            let [l, r] = buffer.frame(start + i).expect("validated frame range");
            (f64::from(l) + f64::from(r)) * 0.5
        });
        let dc = cycle.iter().sum::<f64>() / LENGTH as f64;
        let mut coefficient = [(0., 0.); 65];
        for (n, pair) in coefficient.iter_mut().enumerate().skip(1) {
            let (re, im) = cycle.iter().enumerate().fold((0., 0.), |(re, im), (i, x)| {
                let (s, c) = (TAU * (n * i) as f64 / LENGTH as f64).sin_cos();
                (re + x * c, im + x * s)
            });
            *pair = (2. * re / LENGTH as f64, 2. * im / LENGTH as f64);
        }
        let mut bank = [[0_f32; LENGTH]; LEVELS];
        let mut peak = 1_f64;
        for i in 0..LENGTH {
            let mut value = dc;
            for (level, table) in bank.iter_mut().enumerate() {
                let first = if level == 0 {
                    1
                } else {
                    (1 << (level - 1)) + 1
                };
                for (n, &(re, im)) in coefficient
                    .iter()
                    .enumerate()
                    .take((1 << level) + 1)
                    .skip(first)
                {
                    let (s, c) = (TAU * (n * i) as f64 / LENGTH as f64).sin_cos();
                    value += re * c + im * s;
                }
                peak = peak.max(value.abs());
                table[i] = value as f32;
            }
        }
        for value in bank.iter_mut().flatten() {
            *value = (f64::from(*value) / peak).clamp(-1., 1.) as f32;
        }
        banks.push(bank);
    }
    Some(banks.into())
}
pub(crate) fn user_morph(banks: &[Bank], phase: f64, step: f64, amount: f64) -> f64 {
    let position = amount.clamp(0., 1.) * (banks.len() - 1) as f64;
    let i = position.floor() as usize;
    let a = sample(&banks[i], phase, step);
    if i == banks.len() - 1 {
        return a;
    }
    a + (sample(&banks[i + 1], phase, step) - a) * position.fract()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(frames: usize, mut value: impl FnMut(usize) -> i16) -> crate::sample::SampleBuffer {
        let bytes = (frames * 2) as u32;
        let mut out = b"RIFF".to_vec();
        out.extend((36 + bytes).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16_u32.to_le_bytes());
        out.extend(1_u16.to_le_bytes());
        out.extend(1_u16.to_le_bytes());
        out.extend(48000_u32.to_le_bytes());
        out.extend(96000_u32.to_le_bytes());
        out.extend(2_u16.to_le_bytes());
        out.extend(16_u16.to_le_bytes());
        out.extend(b"data");
        out.extend(bytes.to_le_bytes());
        for i in 0..frames {
            out.extend(value(i).to_le_bytes());
        }
        crate::sample::SampleBuffer::from_wav(&out).unwrap()
    }
    #[test]
    fn imported_bank_morphs_same_phase_and_removes_out_of_band_harmonics() {
        let b = wav(1024, |i| {
            let phase = TAU * (i % LENGTH) as f64 / LENGTH as f64;
            let x = if i < LENGTH {
                0.5 * phase.sin() + 0.25 * (phase * 16.).sin()
            } else {
                0.5 * phase.cos()
            };
            (32768. * x).round() as i16
        });
        let bank = from_sample(&b).unwrap();
        assert_eq!(bank.len(), 2);
        for i in 0..LENGTH {
            let phase = i as f64 / LENGTH as f64;
            let a = TAU * phase;
            assert!(
                (user_morph(&bank, phase, 0., 0.) - (0.5 * a.sin() + 0.25 * (16. * a).sin())).abs()
                    < 3e-5
            );
            assert!((user_morph(&bank, phase, 0.45, 0.) - 0.5 * a.sin()).abs() < 3e-5);
            assert!((user_morph(&bank, phase, 0.45, 1.) - 0.5 * a.cos()).abs() < 3e-5);
            assert!(
                (user_morph(&bank, phase, 0.45, 0.5) - 0.25 * (a.sin() + a.cos())).abs() < 3e-5
            );
        }
        for frames in [1, 511, 513, 512 * 5] {
            assert!(from_sample(&wav(frames, |_| 0)).is_none());
        }
        let constant = from_sample(&wav(512, |_| 8192)).unwrap();
        assert!((user_morph(&constant, 0.999, 0.45, 1.) - 0.25).abs() < 1e-7);
        let square = from_sample(&wav(512, |i| if i < 256 { 32767 } else { -32768 })).unwrap();
        for i in 0..LENGTH {
            assert!(user_morph(&square, i as f64 / LENGTH as f64, 0., 0.).abs() <= 1.);
        }
    }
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
