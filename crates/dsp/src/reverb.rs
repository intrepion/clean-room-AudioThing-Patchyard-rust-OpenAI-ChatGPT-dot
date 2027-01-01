//! Four-line orthogonal feedback network with independent stereo injection.
use crate::{delay::DelayLine, ramp::Ramp};
use std::f64::consts::TAU;
const MODULATION_SECONDS: f64 = 0.004;
const EARLY_SECONDS: f64 = 0.05;
const EARLY_TAPS: [(f64, f64, f64); 4] = [
    (0.007, 0.23, 0.0),
    (0.013, 0.0, 0.18),
    (0.019, -0.14, 0.0),
    (0.027, 0.0, 0.10),
];
const TIMES: [f64; 4] = [0.0297, 0.0371, 0.0413, 0.0437];
const DIFFUSE_TIMES: [f64; 4] = [0.0047, 0.0073, 0.0053, 0.0089];
#[derive(Debug, Clone)]
struct Allpass {
    line: DelayLine,
    distance: f64,
}
impl Allpass {
    fn new(rate: u32, seconds: f64) -> Self {
        Self {
            line: DelayLine::new(rate, seconds),
            distance: (f64::from(rate) * seconds).round().max(1.0),
        }
    }
    fn sample(&mut self, input: f64) -> f64 {
        let delayed = self.line.read(self.distance);
        let out = delayed - 0.55 * input;
        self.line.write(input + 0.55 * out);
        out
    }
}
#[derive(Debug, Clone)]
pub(crate) struct Reverb {
    lines: [DelayLine; 4],
    distances: [f64; 4],
    damping: f64,
    memory: [f64; 4],
    gains: [f64; 4],
    mix: Ramp,
    rate: f64,
    decay: f64,
    room_size: f64,
    early: [DelayLine; 2],
    early_level: Ramp,
    absorption: Ramp,
    early_memory: [f64; 2],
    diffusion: Ramp,
    mod_depth: Ramp,
    mod_rate: Ramp,
    phase: f64,
    diffusers: [Allpass; 4],
    frozen: bool,
    freeze_blend: Ramp,
}
fn hadamard([a, b, c, d]: [f64; 4]) -> [f64; 4] {
    [
        (a + b + c + d) * 0.5,
        (a - b + c - d) * 0.5,
        (a + b - c - d) * 0.5,
        (a - b - c + d) * 0.5,
    ]
}
impl Reverb {
    pub(crate) fn storage_bytes(rate: u32) -> usize {
        TIMES
            .into_iter()
            .map(|t| t + MODULATION_SECONDS)
            .chain(DIFFUSE_TIMES)
            .map(|seconds| DelayLine::capacity(rate, seconds) * std::mem::size_of::<f32>())
            .sum::<usize>()
            + 2 * DelayLine::capacity(rate, EARLY_SECONDS) * std::mem::size_of::<f32>()
    }
    pub(crate) fn new(rate: u32) -> Self {
        let mut s = Self {
            lines: TIMES.map(|t| DelayLine::new(rate, t + MODULATION_SECONDS)),
            distances: TIMES.map(|t| (t * f64::from(rate)).round()),
            damping: 0.2,
            memory: [0.0; 4],
            gains: [0.0; 4],
            mix: Ramp::new(0.35),
            rate: f64::from(rate),
            decay: 1.5,
            room_size: 1.0,
            early: std::array::from_fn(|_| DelayLine::new(rate, EARLY_SECONDS)),
            early_level: Ramp::new(0.0),
            absorption: Ramp::new(0.0),
            early_memory: [0.0; 2],
            diffusion: Ramp::new(0.0),
            mod_depth: Ramp::new(0.0),
            mod_rate: Ramp::new(0.17),
            phase: 0.0,
            diffusers: DIFFUSE_TIMES.map(|t| Allpass::new(rate, t)),
            frozen: false,
            freeze_blend: Ramp::new(0.),
        };
        s.configure(1.5, 0.2, 0.35);
        s
    }
    pub(crate) fn configure(&mut self, decay: f64, damping: f64, mix: f64) -> bool {
        if !decay.is_finite()
            || !(0.1..=30.0).contains(&decay)
            || !damping.is_finite()
            || !(0.0..=0.99).contains(&damping)
            || !mix.is_finite()
            || !(0.0..=1.0).contains(&mix)
        {
            return false;
        }
        self.gains = TIMES.map(|t| 10.0_f64.powf(-3.0 * t / decay));
        self.damping = damping;
        self.mix.set_now(mix);
        self.decay = decay;
        true
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            157 if !live && (0.5..=1.5).contains(&value) => {
                self.room_size = value;
                return true;
            }
            158 if (0.0..=1.0).contains(&value) => &mut self.early_level,
            159 if (0.0..=0.95).contains(&value) => &mut self.absorption,
            160 if !live => return self.configure(value, self.damping, self.mix.current()),
            161 if !live => return self.configure(self.decay, value, self.mix.current()),
            162 if (0.0..=1.0).contains(&value) => &mut self.mix,
            163 if (0.0..=1.0).contains(&value) => &mut self.diffusion,
            164 if (0.0..=4.0).contains(&value) => &mut self.mod_depth,
            165 if (0.03..=2.0).contains(&value) => &mut self.mod_rate,
            170 if value == 0.0 || value == 1.0 => {
                self.set_frozen(value == 1.0);
                return true;
            }
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn set_diffusion(&mut self, value: f64) -> bool {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return false;
        }
        self.diffusion.set_now(value);
        true
    }
    pub(crate) fn set_frozen(&mut self, frozen: bool) {
        self.frozen = frozen;
        self.freeze_blend
            .target(f64::from(u8::from(frozen)), self.rate);
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let [l, r] = input.map(|x| x.clamp(-16.0, 16.0));
        let early_level = self.early_level.tick();
        let absorption = self.absorption.tick();
        let mut reflections = [0.0; 2];
        // A finite, feedforward reflection pattern, independent of the late tail.
        for (time, direct, cross) in EARLY_TAPS {
            let delay = time * self.rate * self.room_size;
            let a = self.early[0].read(delay);
            let b = self.early[1].read(delay);
            reflections[0] += direct * a + cross * b;
            reflections[1] += direct * b + cross * a;
        }
        for (i, value) in [l, r].into_iter().enumerate() {
            self.early[i].write(if self.frozen { 0.0 } else { value });
            self.early_memory[i] += (reflections[i] - self.early_memory[i]) * (1.0 - absorption);
        }
        let a = self.diffusers[0].sample(if self.frozen { 0.0 } else { l });
        let b = self.diffusers[1].sample(a);
        let c = self.diffusers[2].sample(if self.frozen { 0.0 } else { r });
        let d = self.diffusers[3].sample(c);
        let diffusion = self.diffusion.tick();
        let in_l = l * (1.0 - diffusion) + b * diffusion;
        let in_r = r * (1.0 - diffusion) + d * diffusion;
        let freeze = self.freeze_blend.tick();
        let depth = self.mod_depth.tick() * 0.001 * self.rate * (1.0 - freeze);
        let speed = self.mod_rate.tick();
        let offsets = if depth > 0.0 {
            let (sin, cos) = (TAU * self.phase).sin_cos();
            [sin, cos, -sin, -cos].map(|x| x * depth)
        } else {
            [0.0; 4]
        };
        self.phase = (self.phase + speed / self.rate).fract();
        let wet: [f64; 4] =
            std::array::from_fn(|i| self.lines[i].read(self.distances[i] + offsets[i]));
        for (i, v) in wet.into_iter().enumerate() {
            self.memory[i] += (v - self.memory[i]) * (1.0 - self.damping * (1.0 - freeze));
        }
        let network = hadamard(self.memory);
        let injection = if self.frozen {
            [0.0; 4]
        } else {
            [in_l, in_r, in_l, -in_r]
        };
        for (i, line) in self.lines.iter_mut().enumerate() {
            line.write(
                injection[i] * 0.3 * (1.0 - freeze)
                    + network[i] * (self.gains[i] * (1.0 - freeze) + 0.99999 * freeze),
            );
        }
        let mix = self.mix.tick();
        let early_gain = early_level * (1.0 - freeze);
        [
            l * (1.0 - mix) + ((wet[0] + wet[2]) * 0.5 + self.early_memory[0] * early_gain) * mix,
            r * (1.0 - mix) + ((wet[1] + wet[3]) * 0.5 + self.early_memory[1] * early_gain) * mix,
        ]
        .map(|v| v.clamp(-16.0, 16.0))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn feedback_matrix_preserves_energy() {
        let input = [0.5, -0.7, 0.3, 0.9];
        let output = hadamard(input);
        let energy = |x: [f64; 4]| x.into_iter().map(|v| v * v).sum::<f64>();
        assert!((energy(input) - energy(output)).abs() < 1e-12);
    }
    #[test]
    fn diffusion_changes_tail_and_freeze_excludes_new_input() {
        let mut plain = Reverb::new(8000);
        plain.configure(1.5, 0.1, 1.0);
        let mut diffused = plain.clone();
        assert!(diffused.set_diffusion(1.0));
        assert!(!diffused.set_diffusion(1.1));
        let mut different = 0;
        for i in 0..2000 {
            let input = if i == 0 { [1.0, 0.0] } else { [0.0; 2] };
            different += usize::from(plain.sample(input) != diffused.sample(input));
        }
        assert!(different > 200);
        plain.set_frozen(true);
        let mut twin = plain.clone();
        let mut energy = 0.0;
        for i in 0..16000 {
            let a = plain.sample([0.0; 2]);
            let b = twin.sample([10.0, -10.0]);
            assert_eq!(a, b);
            if i >= 8000 {
                energy += a[0] * a[0] + a[1] * a[1];
            }
        }
        assert!(energy > 1e-6);
        plain.set_frozen(false);
        assert_ne!(plain.sample([1.0, 1.0]), [0.0; 2]);
    }

    #[test]
    fn original_early_reflections_have_exact_times_stereo_and_absorption() {
        let mut room = Reverb::new(8000);
        assert!(room.control(157, 0.5, false));
        assert!(room.control(158, 1., false));
        assert!(room.control(162, 1., false));
        let mut soft = room.clone();
        assert!(soft.control(159, 0.75, false));
        let mut a = Vec::new();
        let mut b = Vec::new();
        for i in 0..150 {
            let input = [if i == 0 { 1. } else { 0. }, 0.];
            a.push(room.sample(input));
            b.push(soft.sample(input));
        }
        assert!(a[..28].iter().all(|x| *x == [0.; 2]));
        assert_eq!(a[28], [0.23, 0.]);
        assert_eq!(a[52], [0., 0.18]);
        assert_eq!(a[76], [-0.14, 0.]);
        assert_eq!(a[108], [0., 0.10]);
        assert!((b[28][0] - 0.23 * 0.25).abs() < 1e-12);
        assert!((b[29][0] - 0.23 * 0.25 * 0.75).abs() < 1e-12);
        assert!(!room.control(157, 1.0, true));
        assert!(!room.control(160, 31., false));
        assert!(!room.control(159, 1., true));
    }
    #[test]
    fn modulated_diffuse_long_tail_is_deterministic_and_bounded() {
        let mut short = Reverb::new(8000);
        short.configure(0.8, 0.0, 1.0);
        let mut long = short.clone();
        assert!(long.control(160, 20., false));
        assert!(long.control(163, 0.8, true));
        assert!(long.control(164, 3., true));
        assert!(long.control(165, 0.5, true));
        let mut twin = long.clone();
        let mut early = 0.;
        let mut late = 0.;
        let mut short_late = 0.;
        for i in 0..48000 {
            let input = if i == 0 { [1., 0.] } else { [0.; 2] };
            let x = long.sample(input);
            assert_eq!(x, twin.sample(input));
            assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 16.));
            let y = short.sample(input);
            let energy = |v: [f64; 2]| v.iter().map(|x| x * x).sum::<f64>();
            if i < 8000 {
                early += energy(x);
            }
            if i > 32000 {
                late += energy(x);
                short_late += energy(y);
            }
        }
        assert!(early > 0.01 && late > 1e-6 && late < early);
        assert!(late > 10000. * short_late);
        let mut a = Reverb::new(8000);
        let mut b = a.clone();
        assert!(b.control(164, 4., false));
        let count = (0..4000)
            .filter(|i| {
                let input = if *i == 0 { [1., 0.] } else { [0.; 2] };
                a.sample(input) != b.sample(input)
            })
            .count();
        assert!(count > 1000);
    }
    #[test]
    fn freeze_transition_excludes_new_input_and_release_restores_decay() {
        let mut room = Reverb::new(8000);
        assert!(room.configure(0.5, 0.2, 1.0));
        assert!(room.control(164, 4., false));
        assert!(room.control(158, 1., false));
        assert!(room.control(170, 1., true));
        for _ in 0..1000 {
            assert_eq!(room.sample([16., -16.]), [0.; 2]);
        }
        assert_eq!(room.freeze_blend.current(), 1.);
        assert!(room.control(170, 0., true));
        for i in 0..2000 {
            room.sample(if i % 17 == 0 { [12., -12.] } else { [0.; 2] });
        }
        assert_eq!(room.freeze_blend.current(), 0.);
        assert!(room.control(170, 1., true));
        let mut twin = room.clone();
        let mut held_energy = 0.;
        for i in 0..160000 {
            let x = room.sample([0.; 2]);
            assert_eq!(x, twin.sample([16., -16.]));
            assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 16.));
            if i >= 152000 {
                held_energy += x[0] * x[0] + x[1] * x[1];
            }
        }
        assert!(held_energy > 0.001);
        assert!(room.control(170, 0., true));
        let mut tail = 0.;
        for i in 0..24000 {
            let x = room.sample([0.; 2]);
            if i >= 16000 {
                tail += x[0] * x[0] + x[1] * x[1];
            }
        }
        assert!(tail < held_energy * 1e-6);
        assert!(!room.control(170, 0.5, true));
    }
    #[test]
    fn stereo_impulse_reverberates_and_decays() {
        let mut r = Reverb::new(8000);
        assert!(r.configure(0.5, 0.15, 1.0));
        assert!(!r.configure(0.0, 0.15, 1.0));
        let mut early = 0.0;
        let mut late = 0.0;
        let mut spread = 0.0;
        for i in 0..16000 {
            let [a, b] = r.sample(if i == 0 { [1.0, 0.0] } else { [0.0; 2] });
            if i < 200 {
                assert_eq!([a, b], [0.0; 2]);
            }
            if i < 4000 {
                early += a * a + b * b;
            } else if i > 12000 {
                late += a * a + b * b;
            }
            spread += (a - b).abs();
            assert!(a.is_finite() && b.is_finite());
        }
        assert!(early > 0.01);
        assert!(late < early * 1e-6);
        assert!(spread > 0.1);
    }
}
