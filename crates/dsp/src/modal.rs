//! Bounded original modal resonator bank.
/// Four independently damped complex modes; impulse/gate excitation and
/// octave pitch CV produce original modal resonances with no sample assets.
#[derive(Debug, Clone)]
struct PercussionMode {
    ratio: f64,
    decay: f64,
    level: f64,
    real: f64,
    imag: f64,
    cos: f64,
    sin: f64,
    enabled: bool,
}
impl PercussionMode {
    fn new(ratio: f64, decay: f64, level: f64) -> Self {
        Self {
            ratio,
            decay,
            level,
            real: 0.,
            imag: 0.,
            cos: 0.,
            sin: 0.,
            enabled: false,
        }
    }
    fn configure(&mut self, base: f64, rate: f64) {
        let hz = base * self.ratio;
        self.enabled = hz <= rate * 0.45;
        if !self.enabled {
            self.real = 0.;
            self.imag = 0.;
            return;
        }
        let radius = 10_f64.powf(-3. / (rate * self.decay));
        let (sin, cos) = (std::f64::consts::TAU * hz / rate).sin_cos();
        self.cos = radius * cos;
        self.sin = radius * sin;
    }
    fn sample(&mut self, excitation: f64) -> f64 {
        if !self.enabled {
            return 0.;
        }
        let real = self.real * self.cos - self.imag * self.sin + excitation;
        let imag = self.real * self.sin + self.imag * self.cos;
        self.real = real.clamp(-16., 16.);
        self.imag = imag.clamp(-16., 16.);
        self.imag * self.level
    }
}
#[derive(Debug, Clone)]
pub(crate) struct ModalPercussion {
    modes: [PercussionMode; 4],
    rate: f64,
    hz: f64,
    previous_hz: f64,
    strike: f64,
    edge: crate::control::Edge,
}
impl ModalPercussion {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            modes: [
                [1., 0.8, 0.8],
                [1.47, 0.6, 0.5],
                [2.31, 0.3, 0.35],
                [3.72, 0.15, 0.2],
            ]
            .map(|[r, d, l]| PercussionMode::new(r, d, l)),
            rate: f64::from(rate),
            hz: 220.,
            previous_hz: 0.,
            strike: 0.5,
            edge: Default::default(),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            389 if (20. ..=2000.).contains(&value) => self.hz = value,
            390..=393 if (0.5..=12.).contains(&value) => {
                self.modes[(id - 390) as usize].ratio = value
            }
            394..=397 if (0.01..=10.).contains(&value) => {
                self.modes[(id - 394) as usize].decay = value
            }
            398..=401 if (0. ..=1.).contains(&value) => {
                self.modes[(id - 398) as usize].level = value
            }
            402 if (0. ..=1.).contains(&value) => self.strike = value,
            _ => return false,
        }
        self.previous_hz = 0.;
        true
    }
    #[cfg(test)]
    pub(crate) fn sample(&mut self, excitation: f64, gate: f64, cv: f64) -> f64 {
        self.sample_velocity(excitation, gate, cv, 1.)
    }
    pub(crate) fn sample_velocity(
        &mut self,
        excitation: f64,
        gate: f64,
        cv: f64,
        velocity: f64,
    ) -> f64 {
        let hz = (if cv == 0. {
            self.hz
        } else {
            self.hz * cv.clamp(-10., 10.).exp2()
        })
        .clamp(20., self.rate * 0.45);
        if hz != self.previous_hz {
            self.previous_hz = hz;
            for mode in &mut self.modes {
                mode.configure(hz, self.rate);
            }
        }
        let input = (excitation
            + if self.edge.update(gate) {
                self.strike
                    * if velocity.is_finite() {
                        velocity.clamp(0., 1.)
                    } else {
                        0.
                    }
            } else {
                0.
            })
        .clamp(-16., 16.);
        self.modes.iter_mut().map(|m| m.sample(input)).sum::<f64>() * 0.25
    }
}
#[cfg(test)]
mod modal_tests {
    use super::*;
    #[test]
    fn modes_have_independent_frequency_level_and_t60() {
        let rate = 8000;
        let mut m = ModalPercussion::new(rate);
        for (id, v) in [
            (389, 500.),
            (390, 2.),
            (391, 2.),
            (394, 0.1),
            (395, 0.2),
            (398, 1.),
            (399, 1.),
            (400, 0.),
            (401, 0.),
        ] {
            assert!(m.control(id, v));
        }
        let r0 = 10_f64.powf(-3. / 800.);
        let r1 = 10_f64.powf(-3. / 1600.);
        for i in 0..1601 {
            let got = m.sample(if i == 0 { 1. } else { 0. }, 0., 0.);
            let expected = (r0.powi(i) + r1.powi(i))
                * (std::f64::consts::TAU * f64::from(i) / 8.).sin()
                * 0.25;
            assert!((got - expected).abs() < 1e-10);
            if i == 800 {
                assert!((m.modes[0].real.hypot(m.modes[0].imag) - 0.001).abs() < 1e-10);
                assert!((m.modes[1].real.hypot(m.modes[1].imag) - 0.001_f64.sqrt()).abs() < 1e-10);
            }
        }
    }
    #[test]
    fn held_gate_is_single_strike_and_modes_above_nyquist_clear() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut a = ModalPercussion::new(rate);
            let mut b = a.clone();
            for i in 0..rate / 10 {
                assert_eq!(
                    a.sample(0., 1., 0.),
                    b.sample(0., if i == 0 { 1. } else { 0. }, 0.)
                );
            }
            assert!(a.control(390, 12.));
            a.sample(1., 0., 10.);
            assert!(!a.modes[0].enabled);
            assert_eq!(a.modes[0].real, 0.);
            assert_eq!(a.modes[0].imag, 0.);
            for (id, v) in [
                (389, 19.),
                (390, 0.),
                (394, 0.),
                (398, 1.1),
                (402, -0.1),
                (999, 1.),
            ] {
                assert!(!a.control(id, v));
                assert!(!a.control(id, f64::NAN));
            }
            for _ in 0..1000 {
                let y = a.sample(100., 0., 0.);
                assert!(y.is_finite() && y.abs() <= 16.);
            }
        }
    }
}

#[cfg(test)]
mod modal_velocity_tests {
    use super::*;
    #[test]
    fn strike_velocity_scales_only_rising_edge_and_does_not_modify_external_excitation() {
        let mut normal = ModalPercussion::new(8000);
        let mut half = normal.clone();
        let mut zero = normal.clone();
        for i in 0..256 {
            let gate = if i < 128 { 1. } else { 0. };
            let a = normal.sample(0., gate, 0.);
            let b = half.sample_velocity(0., gate, 0., if i == 0 { 0.5 } else { 1. });
            let c = zero.sample_velocity(0., gate, 0., if i == 0 { f64::NAN } else { 1. });
            assert!((b - a * 0.5).abs() < 1e-12);
            assert_eq!(c, 0.);
        }
        let mut a = ModalPercussion::new(8000);
        let mut b = a.clone();
        for i in 0..64 {
            let input = if i == 0 { 0.5 } else { 0. };
            assert_eq!(
                a.sample(input, 0., 0.),
                b.sample_velocity(input, 0., 0., 0.)
            );
        }
    }
}
