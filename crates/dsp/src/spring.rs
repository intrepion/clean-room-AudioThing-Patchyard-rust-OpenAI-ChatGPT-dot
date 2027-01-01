//! Original dispersive spring-style effect, not a physical spring simulation.
use crate::{delay::DelayLine, ramp::Ramp};
const TIMES: [[f64; 4]; 2] = [
    [0.0031, 0.0067, 0.0113, 0.0157],
    [0.0041, 0.0071, 0.0101, 0.0163],
];
const PRE: [f64; 2] = [0.012, 0.017];
#[derive(Debug, Clone)]
struct Channel {
    pre: DelayLine,
    stages: [DelayLine; 4],
    distances: [f64; 4],
    delay: f64,
    memory: f64,
}
impl Channel {
    fn new(rate: u32, c: usize) -> Self {
        let hz = f64::from(rate);
        Self {
            pre: DelayLine::new(rate, PRE[c]),
            stages: TIMES[c].map(|t| DelayLine::new(rate, t)),
            distances: TIMES[c].map(|t| (t * hz).round()),
            delay: (PRE[c] * hz).round(),
            memory: 0.,
        }
    }
    fn sample(&mut self, input: f64, dispersion: f64, feedback: f64, damping: f64) -> f64 {
        let mut x = self.pre.read(self.delay);
        self.pre
            .write((input + self.memory * feedback).clamp(-16., 16.));
        for (i, line) in self.stages.iter_mut().enumerate() {
            let g = dispersion * [1., -0.9, 0.8, -0.7][i];
            let delayed = line.read(self.distances[i]);
            let y = delayed - g * x;
            line.write(x + g * y);
            x = y;
        }
        self.memory += (x - self.memory) * (1. - damping);
        x
    }
}
#[derive(Debug, Clone)]
pub(crate) struct Spring {
    channels: [Channel; 2],
    rate: f64,
    dispersion: Ramp,
    feedback: Ramp,
    damping: Ramp,
    mix: Ramp,
}
impl Spring {
    pub(crate) fn storage_bytes(rate: u32) -> usize {
        TIMES
            .into_iter()
            .flatten()
            .chain(PRE)
            .map(|t| DelayLine::capacity(rate, t) * std::mem::size_of::<f32>())
            .sum()
    }
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            channels: std::array::from_fn(|c| Channel::new(rate, c)),
            rate: f64::from(rate),
            dispersion: Ramp::new(0.65),
            feedback: Ramp::new(0.6),
            damping: Ramp::new(0.15),
            mix: Ramp::new(0.35),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            166 if (0.0..=0.8).contains(&value) => &mut self.dispersion,
            167 if (0.0..=0.9).contains(&value) => &mut self.feedback,
            168 if (0.0..=0.95).contains(&value) => &mut self.damping,
            169 if (0.0..=1.0).contains(&value) => &mut self.mix,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let dispersion = self.dispersion.tick();
        let feedback = self.feedback.tick();
        let damping = self.damping.tick();
        let mix = self.mix.tick();
        std::array::from_fn(|i| {
            let x = input[i].clamp(-16., 16.);
            let wet = self.channels[i].sample(x, dispersion, feedback, damping);
            (x * (1. - mix) + wet * mix).clamp(-16., 16.)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zero_dispersion_is_independent_exact_integer_delay() {
        let mut s = Spring::new(8000);
        assert!(s.control(166, 0., false));
        assert!(s.control(167, 0., false));
        assert!(s.control(169, 1., false));
        let delays = [391, 437];
        for i in 0..1000 {
            let x = s.sample(if i == 0 { [0.5, -0.25] } else { [0.; 2] });
            assert_eq!(
                x,
                [
                    if i == delays[0] { 0.5 } else { 0. },
                    if i == delays[1] { -0.25 } else { 0. }
                ]
            );
        }
    }
    #[test]
    fn allpass_dispersion_preserves_impulse_energy_without_feedback() {
        let mut s = Spring::new(8000);
        assert!(s.control(167, 0., false));
        assert!(s.control(169, 1., false));
        let mut energy = [0.; 2];
        let mut hits = [0; 2];
        for i in 0..16000 {
            let x = s.sample(if i == 0 { [0.5, -0.25] } else { [0.; 2] });
            for c in 0..2 {
                energy[c] += x[c] * x[c];
                hits[c] += usize::from(x[c].abs() > 0.001);
            }
        }
        assert!((energy[0] - 0.25).abs() < 1e-6);
        assert!((energy[1] - 0.0625).abs() < 1e-6);
        assert!(hits.iter().all(|n| *n > 100));
        assert!(s.control(167, 0.9, true));
        assert!(s.control(168, 0.4, true));
        for i in 0..16000 {
            let x = s.sample(if i % 13 == 0 { [16., -16.] } else { [0.; 2] });
            assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 16.));
        }
    }
}
