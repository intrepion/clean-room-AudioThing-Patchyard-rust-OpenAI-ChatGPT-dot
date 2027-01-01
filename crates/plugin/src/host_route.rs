//! Explicit first-party host routing. No external binary is ever loaded here.
//! The owner manages graph changes outside the callback, and supplies buffers.
use crate::{
    HostTransport, PluginCore,
    timeline::{HostSnapshot, HostTimeline},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteRequest {
    /// Independently owned stereo effect compiled into this application.
    OwnedStereo,
    /// A discovery result is never consent to execute a third-party binary.
    ExternalCandidate,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteError {
    ExternalNotSupported,
    InvalidConfiguration,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteFault {
    InvalidBlock,
}
#[derive(Default)]
pub struct HostRoute {
    core: Option<PluginCore>,
    gesture_start: Option<f64>,
    fault: Option<RouteFault>,
}
impl HostRoute {
    pub fn latency_frames(&self) -> Option<u32> {
        self.core
            .as_ref()
            .map(|_| crate::latency::OWNED_LATENCY_FRAMES)
    }
    pub fn fault(&self) -> Option<RouteFault> {
        self.fault
    }
    pub fn enabled(&self) -> bool {
        self.core.is_some()
    }

    /// The user must explicitly request an owned route. Validate before replacing
    /// an active route; a rejected request leaves the previous route unchanged.
    pub fn enable(
        &mut self,
        request: RouteRequest,
        rate: f64,
        min: u32,
        max: u32,
    ) -> Result<(), RouteError> {
        if request != RouteRequest::OwnedStereo {
            return Err(RouteError::ExternalNotSupported);
        }
        let mut draft = PluginCore::default();
        if !(draft.init() && draft.activate(rate, min, max) && draft.start()) {
            return Err(RouteError::InvalidConfiguration);
        }
        self.core = Some(draft);
        self.gesture_start = None;
        self.fault = None;
        Ok(())
    }
    /// Quiesce the caller before retiring the preallocated processing state.
    /// Explicit first-party route preparation from a reviewed minimal patch.
    /// A cable gain is interpreted as the fixed stereo effect's parameter,
    /// not as arbitrary rack rendering. No external code, files, or devices.
    #[cfg(feature = "portable-patch")]
    pub fn prepare_fixed_patch(
        &mut self,
        document: &signalweft_patch_format::ValidatedPatch,
        rate: f64,
        min: u32,
        max: u32,
    ) -> Result<(), RouteError> {
        if self.gesture_start.is_some() {
            return Err(RouteError::InvalidConfiguration);
        }
        let gain = signalweft_patch_format::fixed_stereo_gain(document)
            .ok_or(RouteError::InvalidConfiguration)?;
        let mut draft = PluginCore::default();
        if !(draft.init()
            && draft.activate(rate, min, max)
            && draft.set_gain(gain)
            && draft.start())
        {
            return Err(RouteError::InvalidConfiguration);
        }
        self.core = Some(draft);
        self.gesture_start = None;
        self.fault = None;
        Ok(())
    }

    pub fn disable(&mut self) {
        self.core = None;
        self.gesture_start = None;
        self.fault = None;
    }
    pub fn gain(&mut self, gain: f64) -> bool {
        self.fault.is_none()
            && self.gesture_start.is_none()
            && self.core.as_mut().is_some_and(|core| core.set_gain(gain))
    }
    /// First-party manual edit lifecycle. No external host invocation or GUI
    /// gesture emission; a caller explicitly owns the gesture until commit/cancel.
    pub fn begin_gain_gesture(&mut self) -> bool {
        if self.fault.is_some() || self.gesture_start.is_some() {
            return false;
        }
        let Some(core) = self.core.as_ref() else {
            return false;
        };
        self.gesture_start = Some(core.gain());
        true
    }
    pub fn preview_gain(&mut self, value: f64) -> bool {
        self.fault.is_none()
            && self.gesture_start.is_some()
            && self.core.as_mut().is_some_and(|core| core.set_gain(value))
    }
    pub fn finish_gain_gesture(&mut self, commit: bool) -> bool {
        let Some(original) = self.gesture_start.take() else {
            return false;
        };
        commit
            || self
                .core
                .as_mut()
                .is_some_and(|core| core.set_gain(original))
    }
    pub fn transport(&mut self, position: HostTransport) -> bool {
        self.core
            .as_mut()
            .is_some_and(|core| core.host_transport(position))
    }
    pub fn snapshot(&mut self, snapshot: HostSnapshot) -> bool {
        self.core
            .as_mut()
            .is_some_and(|core| core.host_snapshot(snapshot))
    }
    pub fn timeline(&self) -> Option<HostTimeline> {
        self.core.as_ref()?.host_timeline()
    }
    pub fn save_state(&self) -> Option<[u8; crate::state::STATE_BYTES]> {
        self.core.as_ref()?.save_state()
    }
    pub fn load_state(&mut self, bytes: &[u8]) -> bool {
        self.gesture_start.is_none()
            && self
                .core
                .as_mut()
                .is_some_and(|core| core.load_state(bytes))
    }
    pub fn reset(&mut self) -> bool {
        self.finish_gain_gesture(false);
        if self.core.as_mut().is_some_and(PluginCore::reset) {
            self.fault = None;
            true
        } else {
            false
        }
    }
    /// No allocation, file, device, or network I/O; absent routing always zeros
    /// the caller's output. Invalid blocks fail closed through the core.
    pub fn render(&mut self, input: &[[f32; 2]], output: &mut [[f32; 2]]) -> bool {
        if self.fault.is_some() {
            output.fill([0.; 2]);
            return false;
        }
        match self.core.as_mut() {
            Some(core) => {
                if core.process(input, output) {
                    true
                } else {
                    self.fault = Some(RouteFault::InvalidBlock);
                    self.finish_gain_gesture(false);
                    false
                }
            }
            None => {
                output.fill([0.; 2]);
                false
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_block_latches_only_that_route_and_requires_explicit_reset() {
        let mut a = HostRoute::default();
        let mut b = HostRoute::default();
        for r in [&mut a, &mut b] {
            assert!(r.enable(RouteRequest::OwnedStereo, 48000., 8, 32).is_ok());
            assert!(r.gain(0.1));
        }
        let input = [[0.4, -0.6]; 16];
        let mut out = [[99.; 2]; 16];
        assert!(!a.render(&input[..7], &mut out));
        assert_eq!(out, [[0.; 2]; 16]);
        assert_eq!(a.fault(), Some(RouteFault::InvalidBlock));
        assert!(!a.render(&input, &mut out));
        assert!(out.iter().all(|x| *x == [0.; 2]));
        assert!(!a.gain(0.2));
        assert!(b.render(&input, &mut out));
        assert!(out.iter().any(|x| x[0] > 0.));
        assert_eq!(b.fault(), None);
        assert!(a.reset());
        assert_eq!(a.fault(), None);
        assert!(a.render(&input, &mut out));
        assert!(out.iter().any(|x| x[0] > 0.));
        a.disable();
        assert_eq!(a.fault(), None);
    }
    // Owned synthetic test process only; not an external-plugin sandbox.
    #[test]
    fn synthetic_worker_exit_is_contained() {
        if std::env::var_os("SIGNALWEFT_OWNED_TEST_EXIT").is_some() {
            let mut route = HostRoute::default();
            assert!(
                route
                    .enable(RouteRequest::OwnedStereo, 48000., 8, 32)
                    .is_ok()
            );
            let mut output = [[1.; 2]; 4];
            assert!(!route.render(&[[0.; 2]; 4], &mut output));
            assert_eq!(route.fault(), Some(RouteFault::InvalidBlock));
            std::process::exit(73);
        }
        let mut peer = HostRoute::default();
        assert!(
            peer.enable(RouteRequest::OwnedStereo, 48000., 1, 32)
                .is_ok()
        );
        assert!(peer.gain(0.1));
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "host_route::tests::synthetic_worker_exit_is_contained",
                "--nocapture",
            ])
            .env("SIGNALWEFT_OWNED_TEST_EXIT", "1")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if std::time::Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("Owned synthetic worker timed out");
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_eq!(status.code(), Some(73));
        let mut output = [[0.; 2]; 16];
        assert!(peer.render(&[[1., -1.]; 16], &mut output));
        assert!(output[15][0] > 0.);
        assert_eq!(peer.fault(), None);
        assert_eq!(
            peer.enable(RouteRequest::ExternalCandidate, 48000., 1, 32),
            Err(RouteError::ExternalNotSupported)
        );
    }
    #[test]
    fn manual_gesture_owns_gain_and_cancel_restores_target_without_step_discontinuity() {
        let mut route = HostRoute::default();
        assert!(!route.begin_gain_gesture());
        assert!(
            route
                .enable(RouteRequest::OwnedStereo, 48000., 1, 1024)
                .is_ok()
        );
        assert!(route.gain(0.05));
        let original = route.save_state().unwrap();
        assert!(route.begin_gain_gesture() && !route.begin_gain_gesture());
        assert!(
            route.preview_gain(0.2)
                && !route.preview_gain(f64::NAN)
                && !route.gain(0.1)
                && !route.load_state(&original)
        );
        let input = [[1., -1.]; 1024];
        let mut out = [[0.; 2]; 1024];
        assert!(route.render(&input, &mut out));
        let last = out[1023][0];
        assert!(last > 0.15);
        assert!(route.finish_gain_gesture(false) && !route.finish_gain_gesture(false));
        assert_eq!(route.save_state(), Some(original));
        assert!(route.render(&input, &mut out));
        assert!((out[0][0] - last).abs() < 0.001);
        assert!(out[1023][0] < 0.06);
        assert!(
            route.begin_gain_gesture()
                && route.preview_gain(0.12)
                && route.finish_gain_gesture(true)
        );
        assert_eq!(
            crate::state::decode(&route.save_state().unwrap()),
            Some(0.12)
        );
        assert!(route.begin_gain_gesture() && route.preview_gain(0.02) && route.reset());
        assert_eq!(
            crate::state::decode(&route.save_state().unwrap()),
            Some(0.12)
        );
        assert!(!route.preview_gain(0.1));
        route.disable();
        assert!(!route.finish_gain_gesture(true));
    }
    #[test]
    fn gesture_smoothing_is_identical_across_block_partitions_at_two_rates() {
        for rate in [44100., 96000.] {
            let mut a = HostRoute::default();
            let mut b = HostRoute::default();
            for r in [&mut a, &mut b] {
                assert!(r.enable(RouteRequest::OwnedStereo, rate, 1, 1024).is_ok());
                assert!(r.begin_gain_gesture());
            }
            let input = [[1., -1.]; 512];
            let mut x = [[0.; 2]; 512];
            let mut y = x;
            for gain in [0.2, 0.03, 0.17, 0.0] {
                assert!(a.preview_gain(gain) && b.preview_gain(gain));
                assert!(a.render(&input, &mut x));
                for (src, dst) in input.chunks(37).zip(y.chunks_mut(37)) {
                    assert!(b.render(src, dst));
                }
                assert_eq!(x, y);
                assert!(x.iter().all(|v| v[0] >= 0. && v[0] <= 0.2 && v[0] == -v[1]));
            }
        }
    }
    #[test]
    fn portable_state_restores_only_authored_parameter_and_rejects_corruption() {
        let mut a = HostRoute::default();
        let mut b = HostRoute::default();
        assert!(a.enable(RouteRequest::OwnedStereo, 48000., 1, 64).is_ok());
        assert!(b.enable(RouteRequest::OwnedStereo, 96000., 1, 64).is_ok());
        assert!(a.gain(0.127));
        let bytes = a.save_state().unwrap();
        assert!(b.load_state(&bytes));
        assert_eq!(b.save_state(), Some(bytes));
        let mut bad = bytes;
        bad[7] ^= 1;
        assert!(!b.load_state(&bad));
        assert_eq!(b.save_state(), Some(bytes));
        let mut output = [[0.; 2]; 64];
        assert!(b.render(&[[1., -1.]; 64], &mut output));
        assert!(output[63][0] > 0.);
    }
    #[test]
    fn explicit_route_rejection_preservation_and_revocation() {
        let mut route = HostRoute::default();
        let input = [[0.8, -0.4]; 1024];
        let mut output = [[1.0; 2]; 1024];
        assert!(!route.enabled() && !route.gain(0.1));
        assert_eq!(route.latency_frames(), None);
        assert!(!route.render(&input, &mut output) && output.iter().all(|v| *v == [0.0; 2]));
        assert_eq!(
            route.enable(RouteRequest::ExternalCandidate, 48000.0, 1, 1024),
            Err(RouteError::ExternalNotSupported)
        );
        assert_eq!(
            route.enable(RouteRequest::OwnedStereo, 0.0, 1, 1024),
            Err(RouteError::InvalidConfiguration)
        );
        assert!(
            route
                .enable(RouteRequest::OwnedStereo, 48000.0, 1, 1024)
                .is_ok()
        );
        assert_eq!(route.latency_frames(), Some(0));
        assert!(route.render(&input, &mut output) && output.iter().all(|v| *v == [0.0; 2]));
        assert!(route.gain(0.2));
        assert!(
            route.render(&input, &mut output) && output[1023][0] > 0.15 && output[1023][1] < -0.07
        );
        assert_eq!(
            route.enable(RouteRequest::ExternalCandidate, 48000.0, 1, 1024),
            Err(RouteError::ExternalNotSupported)
        );
        assert!(route.render(&input, &mut output) && output[1023][0] > 0.15);
        route.disable();
        assert!(!route.render(&input, &mut output) && output.iter().all(|v| *v == [0.0; 2]));
        assert!(
            route
                .enable(RouteRequest::OwnedStereo, 48000.0, 1, 1024)
                .is_ok()
        );
        assert!(route.render(&input, &mut output) && output.iter().all(|v| *v == [0.0; 2]));
    }
    #[test]
    fn independent_routes_and_invalid_blocks() {
        let mut a = HostRoute::default();
        let mut b = HostRoute::default();
        assert!(a.enable(RouteRequest::OwnedStereo, 44100.0, 8, 64).is_ok());
        assert!(b.enable(RouteRequest::OwnedStereo, 44100.0, 8, 64).is_ok());
        assert!(a.gain(0.15) && !b.gain(0.3));
        let input = [[0.2, -0.8]; 64];
        let mut x = [[0.0; 2]; 64];
        let mut y = x;
        assert!(a.render(&input, &mut x) && b.render(&input, &mut y));
        assert!(x.iter().any(|v| v[0] > 0.0 && v[1] < 0.0) && y.iter().all(|v| *v == [0.0; 2]));
        assert!(!a.render(&input[..7], &mut x[..7]));
        assert_eq!(x[..7], [[0.0; 2]; 7]);
        assert!(a.reset());
        assert!(a.transport(HostTransport {
            tempo: Some(128.0),
            increment: 0.0,
            beat_q31: Some(0),
            playing: true
        }));
    }
}

#[cfg(all(test, feature = "portable-patch"))]
mod portable_route_tests {
    use super::*;
    use signalweft_dsp::rack::ModuleKind;
    fn document(left: f64, right: f64) -> signalweft_patch_format::ValidatedPatch {
        let input = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::StereoInput)
            .unwrap();
        let output = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::StereoOutput)
            .unwrap();
        signalweft_patch_format::decode(&serde_json::json!({"schema":"signalweft.patch","version":1,
          "metadata":{"name":"Fixed parameter review","tags":[]},"patch":{"next":3,
          "nodes":[{"id":1,"code":input,"x":0,"y":0},{"id":2,"code":output,"x":20,"y":20}],
          "cables":[{"from":1,"out":0,"to":2,"in":0,"gain":left},{"from":1,"out":1,"to":2,"in":1,"gain":right}],
          "macros":[{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]}],"automation":[]}}).to_string()).unwrap()
    }
    #[test]
    fn prepared_local_patch_replaces_only_on_valid_explicit_request() {
        let mut route = HostRoute::default();
        let good = document(0.1, 0.1);
        let bad = document(0.1, 0.2);
        assert_eq!(
            route.prepare_fixed_patch(&bad, 48000., 1, 256),
            Err(RouteError::InvalidConfiguration)
        );
        assert!(!route.enabled());
        assert!(route.prepare_fixed_patch(&good, 48000., 1, 256).is_ok());
        let state = route.save_state();
        assert_eq!(state.and_then(|b| crate::state::decode(&b)), Some(0.1));
        assert!(route.begin_gain_gesture());
        assert!(route.prepare_fixed_patch(&good, 48000., 1, 256).is_err());
        assert!(route.finish_gain_gesture(false));
        assert!(route.prepare_fixed_patch(&bad, 48000., 1, 256).is_err());
        assert!(route.prepare_fixed_patch(&good, 0., 1, 256).is_err());
        assert_eq!(route.save_state(), state);
        let mut output = [[0.; 2]; 256];
        assert!(route.render(&[[1., -1.]; 256], &mut output));
        assert_eq!(output[0], [(0.1f64 / 240.) as f32, (-0.1f64 / 240.) as f32]);
        assert!(output[255][0] > 0.05 && output[255][1] < -0.05);
        route.disable();
        assert!(!route.render(&[[1., -1.]; 256], &mut output));
        assert_eq!(output, [[0.; 2]; 256]);
    }
}
