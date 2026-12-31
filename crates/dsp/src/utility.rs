//! Utility signal math and DC preservation/removal.
use std::f64::consts::TAU;

#[derive(Debug, Clone)]
pub(crate) struct DcBlock {
    previous: f64,
    output: f64,
    pole: f64,
    rate: f64,
}
impl DcBlock {
    pub(crate) fn new(rate: u32) -> Self {
        let mut f = Self {
            previous: 0.0,
            output: 0.0,
            pole: 0.0,
            rate: f64::from(rate),
        };
        f.configure(10.0);
        f
    }
    pub(crate) fn configure(&mut self, hz: f64) -> bool {
        if !hz.is_finite() || !(1.0..=100.0).contains(&hz) {
            return false;
        }
        self.pole = (-TAU * hz / self.rate).exp();
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let x = input.clamp(-16.0, 16.0);
        self.output = (x - self.previous + self.pole * self.output).clamp(-16.0, 16.0);
        self.previous = x;
        self.output
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MathMode {
    #[default]
    Add,
    Subtract,
    Multiply,
    Divide,
    Minimum,
    Maximum,
    Absolute,
}
impl MathMode {
    pub(crate) fn sample(self, a: f64, b: f64) -> f64 {
        let a = a.clamp(-16.0, 16.0);
        let b = b.clamp(-16.0, 16.0);
        match self {
            Self::Add => a + b,
            Self::Subtract => a - b,
            Self::Multiply => a * b,
            Self::Divide => {
                if b.abs() < 1e-12 {
                    0.0
                } else {
                    a / b
                }
            }
            Self::Minimum => a.min(b),
            Self::Maximum => a.max(b),
            Self::Absolute => a.abs(),
        }
        .clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dc_blocker_step_response() {
        let mut f = DcBlock::new(8000);
        assert!(f.configure(10.0));
        assert!(!f.configure(0.0));
        let pole = (-TAU * 10.0 / 8000.0).exp();
        for i in 0..4000 {
            assert!((f.sample(0.5) - 0.5 * pole.powi(i)).abs() < 1e-12);
        }
        assert!((f.sample(0.0) + 0.5).abs() < 1e-12);
    }
    #[test]
    fn math_operations_have_safe_zero_and_clipping() {
        for (mode, y) in [
            (MathMode::Add, -1.0),
            (MathMode::Subtract, 5.0),
            (MathMode::Multiply, -6.0),
            (MathMode::Divide, -2.0 / 3.0),
            (MathMode::Minimum, -3.0),
            (MathMode::Maximum, 2.0),
            (MathMode::Absolute, 2.0),
        ] {
            assert_eq!(mode.sample(2.0, -3.0), y);
        }
        assert_eq!(MathMode::Divide.sample(1.0, 0.0), 0.0);
        assert_eq!(MathMode::Multiply.sample(15.0, 15.0), 16.0);
    }
}

/// Independently smoothed signed mid/side transform, decoded back to L/R.
#[derive(Debug, Clone)]
pub(crate) struct StereoMatrix {
    coefficients: [crate::ramp::Ramp; 4],
}
impl Default for StereoMatrix {
    fn default() -> Self {
        use crate::ramp::Ramp;
        Self {
            coefficients: [
                Ramp::new(1.0),
                Ramp::new(1.0),
                Ramp::new(0.0),
                Ramp::new(0.0),
            ],
        }
    }
}
impl StereoMatrix {
    pub(crate) fn control(&mut self, parameter: u32, value: f64, rate: Option<f64>) -> bool {
        if !(24..=27).contains(&parameter) || !(-2.0..=2.0).contains(&value) {
            return false;
        }
        let r = &mut self.coefficients[(parameter - 24) as usize];
        if let Some(rate) = rate {
            r.target(value, rate);
        } else {
            r.set_now(value);
        }
        true
    }

    pub(crate) fn sample(&mut self, left: f64, right: f64) -> [f64; 2] {
        let mid = (left + right) * 0.5;
        let side = (left - right) * 0.5;
        let [mm, ss, ms, sm] = self.coefficients.each_mut().map(|r| r.tick());
        let m = mid * mm + side * sm;
        let s = side * ss + mid * ms;
        [(m + s).clamp(-16.0, 16.0), (m - s).clamp(-16.0, 16.0)]
    }
}

#[cfg(test)]
mod matrix_tests {
    use super::*;
    #[test]
    fn mid_side_matrix_identity_width_swap_crossfeed_and_ramps() {
        let mut matrix = StereoMatrix::default();
        assert_eq!(matrix.sample(0.5, -0.25), [0.5, -0.25]);
        assert!(matrix.control(25, 0.0, None));
        assert_eq!(matrix.sample(0.5, -0.25), [0.125, 0.125]);
        assert!(matrix.control(25, -1.0, None));
        assert_eq!(matrix.sample(0.5, -0.25), [-0.25, 0.5]);
        assert!(matrix.control(24, 0.0, None));
        assert!(matrix.control(25, 0.0, None));
        assert!(matrix.control(26, 1.0, None));
        assert!(matrix.control(27, 1.0, None));
        assert_eq!(matrix.sample(0.5, -0.25), [0.5, 0.25]);
        for (id, bad) in [(23, 1.0), (28, 1.0), (24, f64::NAN), (25, -2.1), (26, 2.1)] {
            assert!(!matrix.control(id, bad, None));
        }
        assert!(matrix.control(26, -1.0, Some(8000.0)));
        for i in 1..=40 {
            let side = 0.125 * (1.0 - 2.0 * f64::from(i) / 40.0);
            let [l, r] = matrix.sample(0.5, -0.25);
            assert!((l - (0.375 + side)).abs() < 1e-12);
            assert!((r - (0.375 - side)).abs() < 1e-12);
        }
        assert_eq!(matrix.sample(1000.0, -1000.0), [16.0, 16.0]);
    }
}

/// Stereo balance and first-order low-side removal. Mono sum is preserved
/// before applying balance, except at the shared overload clamp.
#[derive(Debug, Clone)]
pub(crate) struct StereoBalance {
    rate: f64,
    low_side: crate::filter::Crossover,
    balance: crate::ramp::Ramp,
    amount: crate::ramp::Ramp,
}
impl StereoBalance {
    pub(crate) fn new(rate: u32) -> Self {
        let hz = f64::from(rate);
        Self {
            rate: hz,
            low_side: crate::filter::Crossover::new(hz, 120.),
            balance: crate::ramp::Ramp::new(0.),
            amount: crate::ramp::Ramp::new(0.),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            191 if (-1.0..=1.0).contains(&value) => &mut self.balance,
            192 if (20.0..=400.0).contains(&value) => return self.low_side.control(value, live),
            193 if (0.0..=1.0).contains(&value) => &mut self.amount,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, [l, r]: [f64; 2]) -> [f64; 2] {
        let [l, r] = [l, r].map(|v| v.clamp(-16., 16.));
        let side = (l - r) * 0.5;
        let removed = self.low_side.sample(side, 0.)[0] * self.amount.tick();
        let balance = self.balance.tick();
        [
            ((l - removed) * (1. - balance.max(0.))).clamp(-16., 16.),
            ((r + removed) * (1. + balance.min(0.))).clamp(-16., 16.),
        ]
    }
}
#[cfg(test)]
mod balance_tests {
    use super::*;
    #[test]
    fn balance_is_not_pan_and_ramps_exactly() {
        let mut b = StereoBalance::new(8000);
        assert_eq!(b.sample([0.5, -0.25]), [0.5, -0.25]);
        assert!(b.control(191, 1., true));
        for i in 1..=40 {
            let [l, r] = b.sample([0.5, -0.25]);
            assert!((l - 0.5 * (1. - f64::from(i) / 40.)).abs() < 1e-12);
            assert_eq!(r, -0.25);
        }
        assert!(b.control(191, -1., false));
        assert_eq!(b.sample([0.5, -0.25]), [0.5, 0.]);
        assert!(!b.control(191, 1.1, false));
    }
    #[test]
    fn low_side_suppression_preserves_mono_sum_and_high_frequency_energy() {
        let mut b = StereoBalance::new(8000);
        assert!(b.control(192, 120., false));
        assert!(b.control(193, 1., false));
        let energy = |hz: f64| {
            let mut b = b.clone();
            let mut total = 0.;
            for i in 0..8000 {
                let side = 0.25 * (TAU * hz * f64::from(i) / 8000.).sin();
                let [l, r] = b.sample([0.2 + side, 0.2 - side]);
                assert!((l + r - 0.4).abs() < 1e-12);
                if i >= 4000 {
                    total += (l - r).powi(2);
                }
            }
            total
        };
        let low = energy(20.);
        let high = energy(1500.);
        assert!(low < 15.);
        assert!(high > 490.);
        assert!(high > 20. * low);
        for _ in 0..1000 {
            b.sample([0.5, -0.5]);
        }
        assert!(b.sample([0.5, -0.5]).iter().all(|v| v.abs() < 1e-10));
        assert!(b.control(193, 0., true));
        for _ in 0..40 {
            b.sample([0.5, -0.5]);
        }
        assert_eq!(b.sample([0.5, -0.5]), [0.5, -0.5]);
    }
}

/// Full-wave or polarity-specific half-wave rectification of a control voltage.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Rectifier(u8);
impl Rectifier {
    pub(crate) fn control(&mut self, value: f64) -> bool {
        if !(0.0..=2.0).contains(&value) || value.fract() != 0.0 {
            return false;
        }
        self.0 = value as u8;
        true
    }
    pub(crate) fn sample(self, value: f64) -> f64 {
        let x = if value.is_finite() {
            value.clamp(-16.0, 16.0)
        } else {
            0.0
        };
        match self.0 {
            1 => x.max(0.0),
            2 => (-x).max(0.0),
            _ => x.abs(),
        }
    }
}

/// Bipolar differential comparator with configurable symmetric deadband and
/// complementary outputs. The second input is an optional reference voltage.
#[derive(Debug, Clone, Default)]
pub(crate) struct Comparator {
    offset: f64,
    hysteresis: f64,
    high: bool,
}
impl Comparator {
    pub(crate) fn control(&mut self, parameter: u32, value: f64) -> bool {
        match parameter {
            65 if (-10.0..=10.0).contains(&value) => {
                self.offset = value;
                true
            }
            66 if (0.0..=2.0).contains(&value) => {
                self.hysteresis = value;
                true
            }
            _ => false,
        }
    }
    pub(crate) fn sample(&mut self, a: f64, b: f64) -> [f64; 2] {
        if !a.is_finite() || !b.is_finite() {
            self.high = false;
        } else {
            let delta = a.clamp(-16.0, 16.0) - b.clamp(-16.0, 16.0) - self.offset;
            self.high = delta
                >= if self.high {
                    -self.hysteresis * 0.5
                } else {
                    self.hysteresis * 0.5
                };
        }
        [f64::from(self.high), f64::from(!self.high)]
    }
}

#[cfg(test)]
mod cv_tests {
    use super::*;
    #[test]
    fn rectifier_modes_are_bounded_and_validate_integer_mode() {
        let mut r = Rectifier::default();
        for (mode, expected) in [(0.0, [0.8, 0.4]), (1.0, [0.0, 0.4]), (2.0, [0.8, 0.0])] {
            assert!(r.control(mode));
            assert_eq!([r.sample(-0.8), r.sample(0.4)], expected);
            assert_eq!(r.sample(f64::NAN), 0.0);
        }
        for v in [-1.0, 1.5, 3.0, f64::INFINITY] {
            assert!(!r.control(v));
        }
        assert_eq!(r.sample(-100.0), 16.0);
    }
    #[test]
    fn comparator_reference_offset_hysteresis_and_complement_are_exact() {
        let mut c = Comparator::default();
        assert!(c.control(65, -0.5));
        assert!(c.control(66, 0.5));
        for (a, b, want) in [
            (0.0, 1.0, 0.0),
            (0.75, 1.0, 1.0),
            (0.5, 1.0, 1.0),
            (0.25, 1.0, 1.0),
            (0.24, 1.0, 0.0),
            (0.6, 1.0, 0.0),
            (0.75, 1.0, 1.0),
            (f64::NAN, 0.0, 0.0),
        ] {
            assert_eq!(c.sample(a, b), [want, 1.0 - want]);
        }
        for (id, bad) in [
            (65, -10.1),
            (65, 10.1),
            (66, -0.1),
            (66, 2.1),
            (66, f64::NAN),
            (67, 0.0),
        ] {
            assert!(!c.control(id, bad));
        }
        let mut zero = Comparator::default();
        assert_eq!(zero.sample(0.0, 0.0), [1.0, 0.0]);
        assert_eq!(zero.sample(-0.01, 0.0), [0.0, 1.0]);
    }
}

/// Inclusive entry half-width, with an outward exit margin that only applies
/// while inside. The second input offsets the window center.
#[derive(Debug, Clone)]
pub(crate) struct WindowComparator {
    center: f64,
    width: f64,
    margin: f64,
    inside: bool,
}
impl Default for WindowComparator {
    fn default() -> Self {
        Self {
            center: 0.,
            width: 0.5,
            margin: 0.1,
            inside: false,
        }
    }
}
impl WindowComparator {
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            491 if (-10. ..=10.).contains(&value) => self.center = value,
            492 if (0. ..=10.).contains(&value) => self.width = value,
            493 if (0. ..=2.).contains(&value) => self.margin = value,
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, x: f64, reference: f64) -> [f64; 2] {
        if !x.is_finite() || !reference.is_finite() {
            self.inside = false;
        } else {
            let distance = (x.clamp(-16., 16.) - reference.clamp(-16., 16.) - self.center).abs();
            let boundary = self.width + if self.inside { self.margin } else { 0. };
            self.inside = distance <= boundary;
        }
        [f64::from(self.inside), f64::from(!self.inside)]
    }
}
#[cfg(test)]
mod window_comparator_tests {
    use super::*;
    #[test]
    fn window_has_symmetric_inclusive_entry_and_wider_exit_boundaries() {
        let mut c = WindowComparator::default();
        assert!(c.control(491, 0.25));
        assert!(c.control(492, 0.25));
        assert!(c.control(493, 0.125));
        for (distance, want) in [
            (0.375, false),
            (0.25, true),
            (0.375, true),
            (0.376, false),
            (0.3, false),
            (0.125, true),
            (-0.375, true),
            (-0.376, false),
            (-0.3, false),
            (-0.25, true),
        ] {
            assert_eq!(
                c.sample(0.25 + 0.5 + distance, 0.5),
                [f64::from(want), f64::from(!want)]
            );
        }
        assert_eq!(c.sample(f64::NAN, 0.), [0., 1.]);
        assert_eq!(c.sample(0., f64::INFINITY), [0., 1.]);
        for (id, v) in [(491, 10.1), (492, -0.01), (493, 2.01), (999, 0.)] {
            assert!(!c.control(id, v));
            assert!(!c.control(id, f64::NAN));
        }
        assert!(c.control(491, 0.));
        assert!(c.control(492, 0.));
        assert!(c.control(493, 0.));
        assert_eq!(c.sample(0.5, 0.5), [1., 0.]);
        assert_eq!(c.sample(0.51, 0.5), [0., 1.]);
    }
}

/// Two stereo pairs, one smoothed crossfade, and a continuous law blend.
/// A single pair of gains ensures no left/right phase or timing discrepancy.
#[derive(Debug, Clone)]
pub(crate) struct StereoCrossfade {
    rate: f64,
    blend: crate::ramp::Ramp,
    law: crate::ramp::Ramp,
}
impl StereoCrossfade {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            rate: f64::from(rate),
            blend: crate::ramp::Ramp::new(0.),
            law: crate::ramp::Ramp::new(1.),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        if !(0. ..=1.).contains(&value) {
            return false;
        }
        let ramp = match id {
            497 => &mut self.blend,
            498 => &mut self.law,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, [al, ar, bl, br]: [f64; 4]) -> [f64; 2] {
        let blend = self.blend.tick();
        let law = self.law.tick();
        if blend == 0. {
            return [al.clamp(-16., 16.), ar.clamp(-16., 16.)];
        }
        if blend == 1. {
            return [bl.clamp(-16., 16.), br.clamp(-16., 16.)];
        }
        let a = 1. - blend;
        let b = blend;
        let ga = a + (a.sqrt() - a) * law;
        let gb = b + (b.sqrt() - b) * law;
        [
            (al * ga + bl * gb).clamp(-16., 16.),
            (ar * ga + br * gb).clamp(-16., 16.),
        ]
    }
}
#[cfg(test)]
mod stereo_crossfade_tests {
    use super::*;
    #[test]
    fn crossfade_endpoints_power_law_channel_isolation_and_live_ramps() {
        let mut c = StereoCrossfade::new(8000);
        assert_eq!(c.sample([0.25, -0.5, -0.75, 1.]), [0.25, -0.5]);
        for i in 0..=100 {
            let x = f64::from(i) / 100.;
            assert!(c.control(497, x, false));
            let [a, b] = c.sample([1., 0., 0., 1.]);
            assert!((a * a + b * b - 1.).abs() < 1e-14);
            assert!((a - (1. - x).sqrt()).abs() < 1e-14);
            assert!((b - x.sqrt()).abs() < 1e-14);
        }
        assert_eq!(c.sample([0.25, -0.5, -0.75, 1.]), [-0.75, 1.]);
        assert!(c.control(498, 0., false));
        assert!(c.control(497, 0.5, false));
        assert_eq!(c.sample([0.25, -0.5, -0.75, 1.]), [-0.25, 0.25]);
        assert!(c.control(498, 1., true));
        assert!(c.control(497, 0., true));
        for _ in 0..40 {
            let y = c.sample([0.25, -0.5, -0.75, 1.]);
            assert!(y.into_iter().all(f64::is_finite));
        }
        assert_eq!(c.sample([0.25, -0.5, -0.75, 1.]), [0.25, -0.5]);
        assert!(!c.control(497, -0.1, true));
        assert!(!c.control(498, 1.1, false));
        assert!(!c.control(498, f64::NAN, true));
        assert!(!c.control(999, 0.5, false));
    }
}

/// Independently configured DC poles in L/R or M/S space. Partial M/S modes
/// preserve the unselected component, rather than summing it into the filter.
#[derive(Debug, Clone)]
pub(crate) struct StereoDcRemoval {
    rate: f64,
    filters: [DcBlock; 2],
    mode: u8,
    mix: crate::ramp::Ramp,
}
impl StereoDcRemoval {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            rate: f64::from(rate),
            filters: std::array::from_fn(|_| DcBlock::new(rate)),
            mode: 0,
            mix: crate::ramp::Ramp::new(1.),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            564..=565 => self.filters[(id - 564) as usize].configure(value),
            566 if !live && (0. ..=3.).contains(&value) && value.fract() == 0. => {
                self.mode = value as u8;
                for f in &mut self.filters {
                    f.previous = 0.;
                    f.output = 0.;
                }
                true
            }
            567 if (0. ..=1.).contains(&value) => {
                if live {
                    self.mix.target(value, self.rate);
                } else {
                    self.mix.set_now(value);
                }
                true
            }
            _ => false,
        }
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let dry = input.map(|v| v.clamp(-16., 16.));
        let mix = self.mix.tick();
        let [a, b] = if self.mode == 0 {
            dry
        } else {
            [(dry[0] + dry[1]) * 0.5, (dry[0] - dry[1]) * 0.5]
        };
        let filtered = [self.filters[0].sample(a), self.filters[1].sample(b)];
        let wet = if self.mode == 0 {
            filtered
        } else {
            let mid = if self.mode == 3 { a } else { filtered[0] };
            let side = if self.mode == 2 { b } else { filtered[1] };
            [mid + side, mid - side]
        };
        if mix == 0. {
            dry
        } else {
            std::array::from_fn(|i| (dry[i] + (wet[i] - dry[i]) * mix).clamp(-16., 16.))
        }
    }
}
#[cfg(test)]
mod stereo_dc_removal_tests {
    use super::*;
    #[test]
    fn lr_poles_mid_side_isolation_and_dry_endpoint() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut d = StereoDcRemoval::new(rate);
            assert!(d.control(564, 5., false));
            assert!(d.control(565, 20., false));
            for i in 0..rate / 20 {
                let t = f64::from(i) / f64::from(rate);
                let y = d.sample([0.25, -0.125]);
                assert!((y[0] - 0.25 * (-TAU * 5. * t).exp()).abs() < 1e-10);
                assert!((y[1] + 0.125 * (-TAU * 20. * t).exp()).abs() < 1e-10);
            }
            for (mode, input) in [(2, [0.25, -0.25]), (3, [0.25, 0.25])] {
                assert!(d.control(566, f64::from(mode), false));
                for _ in 0..256 {
                    assert_eq!(d.sample(input), input);
                }
            }
            assert!(d.control(566, 1., false));
            let x = d.sample([0.25, 0.]);
            assert_eq!(x, [0.25, 0.]);
            let y = d.sample([0.25, 0.]);
            let mid = 0.125 * (-TAU * 5. / f64::from(rate)).exp();
            let side = 0.125 * (-TAU * 20. / f64::from(rate)).exp();
            assert!((y[0] - mid - side).abs() < 1e-12);
            assert!((y[1] - mid + side).abs() < 1e-12);
            assert!(d.control(567, 0., true));
            for _ in 0..rate / 200 {
                d.sample([0.25, -0.125]);
            }
            assert_eq!(d.sample([0.25, -0.125]), [0.25, -0.125]);
            for (id, v) in [(564, 0.), (565, 100.1), (566, 1.5), (567, 1.1), (999, 0.)] {
                assert!(!d.control(id, v, false));
                assert!(!d.control(id, f64::NAN, true));
            }
            assert!(!d.control(566, 0., true));
        }
    }
}
