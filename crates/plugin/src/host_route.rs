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
#[derive(Default)]
pub struct HostRoute {
    core: Option<PluginCore>,
}
impl HostRoute {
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
        Ok(())
    }
    /// Quiesce the caller before retiring the preallocated processing state.
    pub fn disable(&mut self) {
        self.core = None;
    }
    pub fn gain(&mut self, gain: f64) -> bool {
        self.core.as_mut().is_some_and(|core| core.set_gain(gain))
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
        self.core
            .as_mut()
            .is_some_and(|core| core.load_state(bytes))
    }
    pub fn reset(&mut self) -> bool {
        self.core.as_mut().is_some_and(PluginCore::reset)
    }
    /// No allocation, file, device, or network I/O; absent routing always zeros
    /// the caller's output. Invalid blocks fail closed through the core.
    pub fn render(&mut self, input: &[[f32; 2]], output: &mut [[f32; 2]]) -> bool {
        match self.core.as_mut() {
            Some(core) => core.process(input, output),
            None => {
                output.fill([0.0; 2]);
                false
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
