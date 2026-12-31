//! Sample-clock linear control ramp. An idle ramp is a single branch, no allocation.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ramp {
    current: f64,
    target: f64,
    delta: f64,
    remaining: u32,
}
impl Ramp {
    pub(crate) const fn new(value: f64) -> Self {
        Self {
            current: value,
            target: value,
            delta: 0.0,
            remaining: 0,
        }
    }
    pub(crate) fn set_now(&mut self, value: f64) {
        *self = Self::new(value);
    }
    pub(crate) fn target(&mut self, value: f64, rate: f64) {
        if value == self.target {
            return;
        }
        self.target = value;
        self.remaining = (rate * 0.005).round().max(1.0) as u32;
        self.delta = (value - self.current) / f64::from(self.remaining);
    }
    pub(crate) fn current(self) -> f64 {
        self.current
    }
    pub(crate) fn tick(&mut self) -> f64 {
        if self.remaining != 0 {
            self.remaining -= 1;
            if self.remaining == 0 {
                self.current = self.target;
            } else {
                self.current += self.delta;
            }
        }
        self.current
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_endpoints_at_supported_rates_and_retarget_without_jumps() {
        for rate in [8000.0, 44100.0, 48000.0, 384000.0] {
            let mut r = Ramp::new(0.0);
            r.target(1.0, rate);
            let n = (rate * 0.005_f64).round() as u32;
            for i in 1..n {
                assert!((r.tick() - f64::from(i) / f64::from(n)).abs() < 1e-12);
                r.target(1.0, rate);
            }
            assert_eq!(r.tick(), 1.0);
            assert_eq!(r.tick(), 1.0);
            r.target(0.0, rate);
            let x = r.tick();
            r.target(0.75, rate);
            assert!((r.tick() - (x + (0.75 - x) / f64::from(n))).abs() < 1e-12);
            r.set_now(-1.0);
            assert_eq!(r.tick(), -1.0);
        }
    }
}
