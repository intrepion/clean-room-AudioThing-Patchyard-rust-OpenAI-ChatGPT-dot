//! Bounded first-party parallel path alignment. Prepared outside rendering.
pub const MAX_COMPENSATION_FRAMES: u32 = 16384;
pub const OWNED_LATENCY_FRAMES: u32 = 0;
struct StereoDelay {
    frames: Vec<[f32; 2]>,
    cursor: usize,
}
impl StereoDelay {
    fn new(frames: u32) -> Self {
        Self {
            frames: vec![[0.; 2]; frames as usize],
            cursor: 0,
        }
    }
    fn sample(&mut self, input: [f32; 2]) -> [f32; 2] {
        let input = input.map(|x| if x.is_finite() { x } else { 0. });
        if self.frames.is_empty() {
            return input;
        }
        let output = std::mem::replace(&mut self.frames[self.cursor], input);
        self.cursor = (self.cursor + 1) % self.frames.len();
        output
    }
    fn reset(&mut self) {
        self.frames.fill([0.; 2]);
        self.cursor = 0;
    }
}
/// The caller supplies two stereo paths with known, immutable latency for the
/// prepared session. Outputs are separate so the caller decides the mix.
pub struct ParallelAlignment {
    delay: [StereoDelay; 2],
    latency: u32,
}
impl ParallelAlignment {
    pub fn prepare(latency_a: u32, latency_b: u32) -> Option<Self> {
        let latency = latency_a.max(latency_b);
        if latency > MAX_COMPENSATION_FRAMES {
            return None;
        }
        Some(Self {
            delay: [
                StereoDelay::new(latency - latency_a),
                StereoDelay::new(latency - latency_b),
            ],
            latency,
        })
    }
    pub fn latency_frames(&self) -> u32 {
        self.latency
    }
    pub fn compensation_frames(&self) -> [u32; 2] {
        self.delay.each_ref().map(|d| d.frames.len() as u32)
    }
    pub fn reset(&mut self) {
        for delay in &mut self.delay {
            delay.reset();
        }
    }
    /// Validates lengths before touching alignment state. Invalid blocks silence
    /// both outputs; valid processing never allocates or queries a host.
    pub fn align(
        &mut self,
        a: &[[f32; 2]],
        b: &[[f32; 2]],
        out_a: &mut [[f32; 2]],
        out_b: &mut [[f32; 2]],
    ) -> bool {
        let n = a.len();
        if n == 0
            || n > crate::MAX_FRAMES as usize
            || b.len() != n
            || out_a.len() != n
            || out_b.len() != n
        {
            out_a.fill([0.; 2]);
            out_b.fill([0.; 2]);
            return false;
        }
        for i in 0..n {
            out_a[i] = self.delay[0].sample(a[i]);
            out_b[i] = self.delay[1].sample(b[i]);
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aligns_parallel_impulses_across_block_boundaries_and_resets() {
        for (a, b) in [(0, 7), (7, 0), (7, 7), (0, 0)] {
            let mut align = ParallelAlignment::prepare(a, b).unwrap();
            assert_eq!(align.latency_frames(), a.max(b));
            assert_eq!(align.compensation_frames(), [a.max(b) - a, a.max(b) - b]);
            let mut x = [[0.; 2]; 32];
            let mut y = x;
            x[a as usize] = [0.75, -0.5];
            y[b as usize] = [0.75, -0.5];
            let mut u = [[0.; 2]; 32];
            let mut v = u;
            for i in (0..32).step_by(4) {
                assert!(align.align(
                    &x[i..i + 4],
                    &y[i..i + 4],
                    &mut u[i..i + 4],
                    &mut v[i..i + 4]
                ));
            }
            assert_eq!(u, v);
            assert_eq!(u[a.max(b) as usize], [0.75, -0.5]);
            assert_eq!(u.iter().filter(|x| **x != [0.; 2]).count(), 1);
            align.reset();
            assert!(align.align(&x, &y, &mut u, &mut v));
            assert_eq!(u, v);
        }
        assert!(ParallelAlignment::prepare(0, MAX_COMPENSATION_FRAMES + 1).is_none());
        let mut align = ParallelAlignment::prepare(0, 1).unwrap();
        let mut a = [[99.; 2]; 1];
        let mut b = [[99.; 2]; 2];
        assert!(!align.align(&[[1., 1.]], &[[0.; 2]], &mut a, &mut b));
        assert_eq!(a, [[0.; 2]]);
        assert_eq!(b, [[0.; 2]; 2]);
        let mut b = [[0.; 2]; 1];
        assert!(align.align(&[[f32::NAN, 0.5]], &[[0.; 2]], &mut a, &mut b));
        assert_eq!(a, [[0.; 2]]);
        assert!(align.align(&[[0.; 2]], &[[0.; 2]], &mut a, &mut b));
        assert_eq!(a, [[0., 0.5]]);
    }
}
