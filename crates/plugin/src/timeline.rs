//! Optional host position metadata is a snapshot, not an inferred song clock.
use crate::HostTransport;
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HostTimeline {
    /// Signed host Q31 seconds, independent of the DSP render-frame counter.
    pub seconds_q31: Option<i64>,
    pub bar: Option<(i32, i64)>,
    pub signature: Option<(u16, u16)>,
    pub loop_active: bool,
    pub loop_beats: Option<(i64, i64)>,
    pub loop_seconds: Option<(i64, i64)>,
    pub recording: bool,
    pub preroll: bool,
}
impl HostTimeline {
    pub fn valid(self, transport: HostTransport) -> bool {
        self.signature.is_none_or(|(n, d)| n > 0 && d > 0)
            && (self.bar.is_none() || transport.beat_q31.is_some())
            && self.loop_beats.is_none_or(|(start, end)| {
                self.loop_active && transport.beat_q31.is_some() && start < end
            })
            && self.loop_seconds.is_none_or(|(start, end)| {
                self.loop_active && self.seconds_q31.is_some() && start < end
            })
    }
}
#[derive(Debug, Clone, Copy)]
pub struct HostSnapshot {
    pub transport: HostTransport,
    pub timeline: HostTimeline,
}
impl HostSnapshot {
    pub fn valid(self) -> bool {
        self.transport.valid() && self.timeline.valid(self.transport)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::PluginCore;
    #[test]
    fn metadata_is_optional_validated_transactionally_and_never_fabricated() {
        let mut p = PluginCore::default();
        assert!(p.init() && p.activate(48000., 1, 128) && p.start());
        let transport = HostTransport {
            tempo: Some(120.),
            increment: 0.,
            beat_q31: Some(3 << 31),
            playing: true,
        };
        let timeline = HostTimeline {
            seconds_q31: Some(2 << 31),
            bar: Some((1, 0)),
            signature: Some((7, 8)),
            loop_active: true,
            loop_beats: Some((0, 8 << 31)),
            loop_seconds: Some((0, 4 << 31)),
            recording: true,
            preroll: false,
        };
        assert!(p.host_snapshot(HostSnapshot {
            transport,
            timeline
        }));
        assert_eq!(p.host_timeline(), Some(timeline));
        let position = p.transport_position();
        for invalid in [
            HostTimeline {
                signature: Some((0, 4)),
                ..timeline
            },
            HostTimeline {
                loop_beats: Some((2, 1)),
                ..timeline
            },
            HostTimeline {
                loop_seconds: Some((1, 1)),
                ..timeline
            },
            HostTimeline {
                loop_active: false,
                ..timeline
            },
            HostTimeline {
                seconds_q31: None,
                ..timeline
            },
        ] {
            assert!(!p.host_snapshot(HostSnapshot {
                transport,
                timeline: invalid
            }));
            assert_eq!(p.host_timeline(), Some(timeline));
            assert_eq!(p.transport_position(), position);
        }
        assert!(!p.host_snapshot(HostSnapshot {
            transport: HostTransport {
                beat_q31: None,
                ..transport
            },
            timeline
        }));
        assert!(p.host_transport(transport));
        assert_eq!(p.host_timeline(), Some(HostTimeline::default()));
        assert!(p.reset());
        assert_eq!(p.host_timeline(), None);
        assert!(p.deactivate());
        assert_eq!(p.host_timeline(), None);
    }
}
