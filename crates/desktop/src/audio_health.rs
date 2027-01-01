//! One-way session failure latch. A new user-authorized session must create a
//! fresh plan, input queue, and device configuration; no callback reopens devices.
use cpal::ErrorKind;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Fault {
    Route = 1,
    Format = 2,
    Device = 3,
    Permission = 4,
    UnderOverrun = 5,
    Realtime = 6,
    InputQueue = 7,
    MidiQueue = 8,
    Other = 9,
}
impl Fault {
    pub fn from_kind(kind: ErrorKind) -> Self {
        match kind {
            ErrorKind::DeviceChanged => Self::Route,
            ErrorKind::StreamInvalidated | ErrorKind::UnsupportedConfig => Self::Format,
            ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable | ErrorKind::DeviceBusy => {
                Self::Device
            }
            ErrorKind::PermissionDenied => Self::Permission,
            ErrorKind::Xrun => Self::UnderOverrun,
            ErrorKind::RealtimeDenied => Self::Realtime,
            _ => Self::Other,
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Route => "audio route changed",
            Self::Format => "audio format invalidated",
            Self::Device => "audio device unavailable",
            Self::Permission => "audio permission denied",
            Self::UnderOverrun => "audio buffer overrun/underrun",
            Self::Realtime => "real-time scheduling denied",
            Self::InputQueue => "input queue closed or overrun",
            Self::MidiQueue => "MIDI queue closed or overrun",
            Self::Other => "audio device error",
        }
    }
    pub fn retry_title(self, input: bool, midi: bool) -> String {
        let command = if input {
            "N to reconnect input muted"
        } else if midi {
            "M to reconnect MIDI"
        } else {
            "Space to retry output"
        };
        format!("Signalweft • {} • {command}", self.description())
    }
}
pub struct Health {
    fault: AtomicU8,
    notify: Box<dyn Fn() + Send + Sync>,
}
impl Health {
    pub fn new(notify: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            fault: AtomicU8::new(0),
            notify: Box::new(notify),
        }
    }
    pub fn fail(&self, fault: Fault) {
        if self
            .fault
            .compare_exchange(0, fault as u8, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            (self.notify)();
        }
    }
    pub fn healthy(&self) -> bool {
        self.fault.load(Ordering::Acquire) == 0
    }
    pub fn fault(&self) -> Option<Fault> {
        Some(match self.fault.load(Ordering::Acquire) {
            0 => return None,
            1 => Fault::Route,
            2 => Fault::Format,
            3 => Fault::Device,
            4 => Fault::Permission,
            5 => Fault::UnderOverrun,
            6 => Fault::Realtime,
            7 => Fault::InputQueue,
            8 => Fault::MidiQueue,
            _ => Fault::Other,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, atomic::AtomicUsize};
    #[test]
    fn route_and_rate_errors_are_classified_and_first_fault_notified_once() {
        for (kind, fault) in [
            (ErrorKind::DeviceChanged, Fault::Route),
            (ErrorKind::StreamInvalidated, Fault::Format),
            (ErrorKind::UnsupportedConfig, Fault::Format),
            (ErrorKind::DeviceNotAvailable, Fault::Device),
            (ErrorKind::HostUnavailable, Fault::Device),
            (ErrorKind::DeviceBusy, Fault::Device),
            (ErrorKind::PermissionDenied, Fault::Permission),
            (ErrorKind::Xrun, Fault::UnderOverrun),
            (ErrorKind::RealtimeDenied, Fault::Realtime),
            (ErrorKind::Other, Fault::Other),
        ] {
            let count = Arc::new(AtomicUsize::new(0));
            let seen = count.clone();
            let health = Health::new(move || {
                seen.fetch_add(1, Ordering::Relaxed);
            });
            assert!(health.healthy());
            assert_eq!(health.fault(), None);
            health.fail(Fault::from_kind(kind));
            health.fail(Fault::InputQueue);
            assert_eq!(health.fault(), Some(fault));
            assert!(!health.healthy());
            assert_eq!(count.load(Ordering::Relaxed), 1);
            assert!(
                fault
                    .retry_title(true, false)
                    .contains("N to reconnect input muted")
            );
            assert!(
                fault
                    .retry_title(false, true)
                    .contains("M to reconnect MIDI")
            );
            assert!(
                fault
                    .retry_title(false, false)
                    .contains("Space to retry output")
            );
            assert!(Health::new(|| {}).healthy());
        }
    }
    #[test]
    fn simultaneous_input_and_output_fault_only_notify_once() {
        let count = Arc::new(AtomicUsize::new(0));
        let c = count.clone();
        let health = Arc::new(Health::new(move || {
            c.fetch_add(1, Ordering::Relaxed);
        }));
        std::thread::scope(|scope| {
            let h = health.clone();
            scope.spawn(move || h.fail(Fault::InputQueue));
            health.fail(Fault::MidiQueue);
        });
        assert!(matches!(
            health.fault(),
            Some(Fault::InputQueue | Fault::MidiQueue)
        ));
        assert_eq!(count.load(Ordering::Relaxed), 1);
    }
}
