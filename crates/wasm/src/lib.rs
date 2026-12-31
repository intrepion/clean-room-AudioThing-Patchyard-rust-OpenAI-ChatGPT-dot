use signalweft_dsp::Voice;
use std::cell::RefCell;

thread_local! {
    static VOICE: RefCell<Option<Voice>> = const { RefCell::new(None) };
}
#[unsafe(no_mangle)]
pub extern "C" fn initialize(rate: u32) -> u32 {
    VOICE.with(|v| {
        *v.borrow_mut() = Voice::new(rate);
        u32::from(v.borrow().is_some())
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn frequency(hz: f64) -> u32 {
    VOICE.with(|v| u32::from(v.borrow_mut().as_mut().is_some_and(|v| v.set_frequency(hz))))
}
#[unsafe(no_mangle)]
pub extern "C" fn level(gain: f64) -> u32 {
    VOICE.with(|v| u32::from(v.borrow_mut().as_mut().is_some_and(|v| v.set_gain(gain))))
}
#[unsafe(no_mangle)]
pub extern "C" fn sample() -> f32 {
    VOICE.with(|v| v.borrow_mut().as_mut().map_or(0.0, Voice::sample))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lifecycle() {
        assert_eq!(sample(), 0.0);
        assert_eq!(frequency(440.0), 0);
        assert_eq!(level(0.1), 0);
        assert_eq!(initialize(1), 0);
        assert_eq!(initialize(48000), 1);
        assert_eq!(frequency(440.0), 1);
        assert_eq!(level(0.1), 1);
        assert_eq!(level(1.0), 0);
        assert!((0..256).any(|_| sample() > 0.001));
        assert_eq!(initialize(1), 0);
        assert_eq!(sample(), 0.0);
    }
}

// Stable numeric catalog IDs are positions in ModuleKind::ALL; append new types.
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, NodeId, Port, Rack},
};
#[derive(Default)]
struct Patch {
    rack: Rack,
    plan: Option<RenderPlan>,
    rate: u32,
    right: f32,
    meter: signalweft_dsp::meter::MeterReading,
    sample_upload: Vec<u8>,
    cable_upload: Vec<u8>,
    sample_preview: Option<signalweft_dsp::sample::SampleBuffer>,
    dc_preview: Option<signalweft_dsp::sample::SampleBuffer>,
    dc_stats: [f32; 3],
    sample_onsets: Vec<usize>,
    latency_snapshot: Vec<i64>,
    preview_output: Vec<u8>,
}
thread_local! {static PATCH:RefCell<Patch>=RefCell::new(Patch::default());}
fn kind(code: u32) -> Option<ModuleKind> {
    ModuleKind::ALL.get(code as usize).copied()
}
#[unsafe(no_mangle)]
pub extern "C" fn module_count() -> u32 {
    ModuleKind::ALL.len() as u32
}
#[unsafe(no_mangle)]
pub extern "C" fn module_name_ptr(code: u32) -> usize {
    kind(code).map_or(0, |k| k.descriptor().name.as_ptr() as usize)
}
#[unsafe(no_mangle)]
pub extern "C" fn module_name_len(code: u32) -> u32 {
    kind(code).map_or(0, |k| k.descriptor().name.len() as u32)
}
#[unsafe(no_mangle)]
pub extern "C" fn module_inputs(code: u32) -> u32 {
    kind(code).map_or(0, |k| u32::from(k.descriptor().inputs))
}
#[unsafe(no_mangle)]
pub extern "C" fn module_outputs(code: u32) -> u32 {
    kind(code).map_or(0, |k| u32::from(k.descriptor().outputs))
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_reset(rate: u32) -> u32 {
    PATCH.with(|p| {
        *p.borrow_mut() = Patch {
            rate,
            ..Patch::default()
        }
    });
    u32::from((8000..=384000).contains(&rate))
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_add(code: u32) -> u32 {
    let Some(k) = kind(code) else {
        return 0;
    };
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        p.plan = None;
        p.rack.add(k).map_or(0, NodeId::get)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_connect(source: u32, source_port: u32, dest: u32, dest_port: u32) -> u32 {
    let (Some(source), Some(dest), Ok(source_port), Ok(dest_port)) = (
        NodeId::from_raw(source),
        NodeId::from_raw(dest),
        u8::try_from(source_port),
        u8::try_from(dest_port),
    ) else {
        return 0;
    };
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        if p.rack
            .connect(Cable {
                source: Port {
                    node: source,
                    index: source_port,
                },
                destination: Port {
                    node: dest,
                    index: dest_port,
                },
            })
            .is_ok()
        {
            p.plan = None;
            1
        } else {
            0
        }
    })
}
/// Staged 24-byte little-endian cable records: four u32 fields then f64 gain.
#[unsafe(no_mangle)]
pub extern "C" fn patch_batch_begin(count: usize) -> usize {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        p.cable_upload.clear();
        if !(1..=signalweft_dsp::rack::MAX_CABLES).contains(&count) {
            return 0;
        }
        p.cable_upload.resize(count * 24, 0);
        p.cable_upload.as_mut_ptr() as usize
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_batch_commit() -> u32 {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        let bytes = std::mem::take(&mut p.cable_upload);
        if bytes.is_empty() || !bytes.len().is_multiple_of(24) {
            return 0;
        }
        let mut edges = Vec::with_capacity(bytes.len() / 24);
        for chunk in bytes.as_chunks::<24>().0 {
            let field =
                |at| u32::from_le_bytes(chunk[at..at + 4].try_into().expect("bounded record"));
            let (Some(source), Ok(out), Some(dest), Ok(input)) = (
                NodeId::from_raw(field(0)),
                u8::try_from(field(4)),
                NodeId::from_raw(field(8)),
                u8::try_from(field(12)),
            ) else {
                return 0;
            };
            let gain = f64::from_le_bytes(chunk[16..24].try_into().expect("bounded record"));
            edges.push((
                Cable {
                    source: Port {
                        node: source,
                        index: out,
                    },
                    destination: Port {
                        node: dest,
                        index: input,
                    },
                },
                gain,
            ));
        }
        if p.rack.connect_batch(&edges).is_err() {
            return 0;
        }
        p.plan = None;
        1
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_compile() -> u32 {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        p.plan = RenderPlan::compile(&p.rack, p.rate).ok();
        u32::from(p.plan.is_some())
    })
}
/// The caller copies a selected WAV into a bounded staging region while stopped.
#[unsafe(no_mangle)]
pub extern "C" fn patch_sample_begin(length: usize) -> usize {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        p.sample_upload.clear();
        if !(12..=signalweft_dsp::sample::MAX_WAV_BYTES).contains(&length) {
            return 0;
        }
        p.sample_upload.resize(length, 0);
        p.sample_upload.as_mut_ptr() as usize
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_sample_commit(id: u32) -> u32 {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        let bytes = std::mem::take(&mut p.sample_upload);
        let (Some(id), Ok(buffer)) = (
            NodeId::from_raw(id),
            signalweft_dsp::sample::SampleBuffer::from_wav(&bytes),
        ) else {
            return 0;
        };
        u32::from(
            p.plan
                .as_mut()
                .is_some_and(|plan| plan.set_sample_buffer(id, buffer)),
        )
    })
}
/// Explicit local AIFF-to-WAV format conversion; shares bounded staging and
/// output buffer with the isolated editor, never installs a graph attachment.
#[unsafe(no_mangle)]
pub extern "C" fn sample_aiff_convert() -> usize {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        let bytes = std::mem::take(&mut p.sample_upload);
        p.preview_output.clear();
        let Ok(wav) = signalweft_dsp::sample::aiff_to_wav(&bytes) else {
            return 0;
        };
        p.preview_output = wav;
        p.preview_output.as_ptr() as usize
    })
}
/// Decode in an isolated editor instance, without installing into the live graph.
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_commit() -> u32 {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        let bytes = std::mem::take(&mut p.sample_upload);
        p.preview_output.clear();
        p.dc_preview = None;
        p.dc_stats = [f32::NAN; 3];
        p.sample_onsets.clear();
        p.sample_preview = signalweft_dsp::sample::SampleBuffer::from_wav(&bytes).ok();
        u32::from(p.sample_preview.is_some())
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_frames() -> usize {
    PATCH.with(|p| p.borrow().sample_preview.as_ref().map_or(0, |b| b.frames()))
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_rate() -> u32 {
    PATCH.with(|p| p.borrow().sample_preview.as_ref().map_or(0, |b| b.rate()))
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_peak(start: usize, end: usize) -> f32 {
    PATCH.with(|p| {
        p.borrow()
            .sample_preview
            .as_ref()
            .and_then(|b| b.range_peak(start, end))
            .unwrap_or(f32::NAN)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_bound(
    start: usize,
    end: usize,
    channel: usize,
    which: usize,
) -> f32 {
    PATCH.with(|p| {
        p.borrow()
            .sample_preview
            .as_ref()
            .and_then(|b| b.range_bounds(start, end, channel))
            .and_then(|b| b.get(which).copied())
            .unwrap_or(f32::NAN)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_edit(start: usize, end: usize, normalize: u32) -> usize {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        p.preview_output.clear();
        if normalize > 1 {
            return 0;
        }
        let Some(bytes) = p
            .sample_preview
            .as_ref()
            .and_then(|b| b.edited_wav(start, end, normalize == 1))
        else {
            return 0;
        };
        p.preview_output = bytes;
        p.preview_output.as_ptr() as usize
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_fade_peak(
    start: usize,
    end: usize,
    fade_in: usize,
    fade_out: usize,
) -> f32 {
    PATCH.with(|p| {
        p.borrow()
            .sample_preview
            .as_ref()
            .and_then(|b| b.range_peak_fades(start, end, fade_in, fade_out))
            .unwrap_or(f32::NAN)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_fade_bound(
    start: usize,
    end: usize,
    a: usize,
    b: usize,
    selector: usize,
    fade_in: usize,
    fade_out: usize,
) -> f32 {
    PATCH.with(|p| {
        p.borrow()
            .sample_preview
            .as_ref()
            .and_then(|buf| {
                buf.range_bounds_fades([start, end], [a, b], selector / 2, [fade_in, fade_out])
            })
            .and_then(|bounds| bounds.get(selector % 2).copied())
            .unwrap_or(f32::NAN)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_edit_fades(
    start: usize,
    end: usize,
    normalize: u32,
    fade_in: usize,
    fade_out: usize,
) -> usize {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        p.preview_output.clear();
        if normalize > 1 {
            return 0;
        }
        let Some(bytes) = p
            .sample_preview
            .as_ref()
            .and_then(|b| b.edited_wav_fades(start, end, normalize == 1, fade_in, fade_out))
        else {
            return 0;
        };
        p.preview_output = bytes;
        p.preview_output.as_ptr() as usize
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_transform_peak(
    start: usize,
    end: usize,
    fade_in: usize,
    fade_out: usize,
    reverse: u32,
) -> f32 {
    if reverse > 1 {
        return f32::NAN;
    }
    PATCH.with(|p| {
        p.borrow()
            .sample_preview
            .as_ref()
            .and_then(|b| b.range_peak_transform([start, end], [fade_in, fade_out], reverse == 1))
            .unwrap_or(f32::NAN)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_transform_bound(
    start: usize,
    end: usize,
    a: usize,
    b: usize,
    selector: usize,
    fade_in: usize,
    fade_out: usize,
) -> f32 {
    if selector >= 8 {
        return f32::NAN;
    }
    PATCH.with(|p| {
        p.borrow()
            .sample_preview
            .as_ref()
            .and_then(|buf| {
                buf.range_bounds_transform(
                    [start, end],
                    [a, b],
                    (selector % 4) / 2,
                    [fade_in, fade_out],
                    selector >= 4,
                )
            })
            .and_then(|bounds| bounds.get(selector % 2).copied())
            .unwrap_or(f32::NAN)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_transform_edit(
    start: usize,
    end: usize,
    flags: u32,
    fade_in: usize,
    fade_out: usize,
) -> usize {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        p.preview_output.clear();
        if flags >= 4 {
            return 0;
        }
        let Some(bytes) = p.sample_preview.as_ref().and_then(|b| {
            b.edited_wav_transform(
                [start, end],
                flags & 1 != 0,
                [fade_in, fade_out],
                flags & 2 != 0,
            )
        }) else {
            return 0;
        };
        p.preview_output = bytes;
        p.preview_output.as_ptr() as usize
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_dc_prepare(
    start: usize,
    end: usize,
    mode: u32,
    correct: u32,
) -> u32 {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        p.dc_preview = None;
        p.dc_stats = [f32::NAN; 3];
        if correct > 1 {
            return 0;
        }
        let Some(source) = p.sample_preview.as_ref() else {
            return 0;
        };
        if correct == 1 {
            let Some((copy, [l, r], scale)) = source.dc_corrected([start, end], mode) else {
                return 0;
            };
            p.dc_preview = Some(copy);
            p.dc_stats = [l, r, scale];
        } else {
            let Some([l, r]) = source.range_dc([start, end], mode) else {
                return 0;
            };
            p.dc_stats = [l, r, 1.];
        }
        1
    })
}
/// Prepare a local seam edit after optional DC correction and channel processing.
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_seam_prepare(
    start: usize,
    end: usize,
    mode: u32,
    correct: u32,
    reverse: u32,
    overlap: usize,
) -> u32 {
    if reverse > 1 || overlap == 0 || end.checked_sub(start).is_none_or(|n| overlap > n / 2) {
        PATCH.with(|p| {
            let mut p = p.borrow_mut();
            p.dc_preview = None;
            p.dc_stats = [f32::NAN; 3];
        });
        return 0;
    }
    if sample_preview_dc_prepare(start, end, mode, correct) == 0 {
        return 0;
    }
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        let copy = if correct == 1 {
            p.dc_preview
                .as_ref()
                .and_then(|b| b.seam_copy([0, end - start], 0, reverse == 1, overlap))
        } else {
            p.sample_preview
                .as_ref()
                .and_then(|b| b.seam_copy([start, end], mode, reverse == 1, overlap))
        };
        p.dc_preview = copy;
        u32::from(p.dc_preview.is_some())
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_resample_prepare(
    start: usize,
    end: usize,
    mode: u32,
    reverse: u32,
    target: u32,
    prepared: u32,
) -> usize {
    if reverse > 1 || prepared > 1 {
        PATCH.with(|p| {
            let mut p = p.borrow_mut();
            p.dc_preview = None;
            p.dc_stats = [f32::NAN; 3];
        });
        return 0;
    }
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        let source = if prepared == 1 {
            p.dc_preview.as_ref()
        } else {
            p.sample_preview.as_ref()
        };
        let copy = source.and_then(|b| b.resample_copy([start, end], mode, reverse == 1, target));
        p.dc_preview = copy;
        p.dc_preview.as_ref().map_or(0, |b| b.frames())
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_dc_stat(index: usize) -> f32 {
    PATCH.with(|p| p.borrow().dc_stats.get(index).copied().unwrap_or(f32::NAN))
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_channel_peak(
    start: usize,
    end: usize,
    fade_in: usize,
    fade_out: usize,
    flags: u32,
) -> f32 {
    if flags >= 12 {
        return f32::NAN;
    }
    PATCH.with(|p| {
        let p = p.borrow();
        let b = if flags >= 10 {
            p.dc_preview.as_ref()
        } else {
            p.sample_preview.as_ref()
        };
        b.and_then(|b| {
            b.range_peak_channels(
                [start, end],
                [fade_in, fade_out],
                flags & 1 != 0,
                (flags % 10) / 2,
            )
        })
        .unwrap_or(f32::NAN)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_channel_bound(
    start: usize,
    end: usize,
    a: usize,
    b: usize,
    selector: usize,
    fade_in: usize,
    fade_out: usize,
) -> f32 {
    if selector >= 48 {
        return f32::NAN;
    }
    PATCH.with(|p| {
        let p = p.borrow();
        let buf = if selector >= 40 {
            p.dc_preview.as_ref()
        } else {
            p.sample_preview.as_ref()
        };
        buf.and_then(|buf| {
            buf.range_bounds_channels(
                [start, end],
                [a, b],
                (selector % 4) / 2,
                [fade_in, fade_out],
                selector % 8 >= 4,
                ((selector % 40) / 8) as u32,
            )
        })
        .and_then(|bounds| bounds.get(selector % 2).copied())
        .unwrap_or(f32::NAN)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_channel_edit(
    start: usize,
    end: usize,
    flags: u32,
    fade_in: usize,
    fade_out: usize,
) -> usize {
    sample_preview_precision_edit(start, end, flags, fade_in, fade_out, 16)
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_precision_edit(
    start: usize,
    end: usize,
    flags: u32,
    fade_in: usize,
    fade_out: usize,
    bits: u32,
) -> usize {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        p.preview_output.clear();
        if flags >= 24 || !matches!(bits, 16 | 24 | 32) {
            return 0;
        }
        let buf = if flags >= 20 {
            p.dc_preview.as_ref()
        } else {
            p.sample_preview.as_ref()
        };
        let Some(bytes) = buf.and_then(|b| {
            b.edited_wav_precision(
                [start, end],
                flags & 1 != 0,
                [fade_in, fade_out],
                flags % 4 >= 2,
                (flags % 20) / 4,
                bits as u16,
            )
        }) else {
            return 0;
        };
        p.preview_output = bytes;
        p.preview_output.as_ptr() as usize
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_suggest_onsets(
    window: usize,
    threshold: f64,
    min_gap: usize,
) -> i32 {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        p.sample_onsets.clear();
        let Some(result) = p
            .sample_preview
            .as_ref()
            .and_then(|b| b.suggest_onsets(window, threshold, min_gap))
        else {
            return -1;
        };
        p.sample_onsets = result;
        p.sample_onsets.len() as i32
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_onset_at(index: usize) -> usize {
    PATCH.with(|p| {
        p.borrow()
            .sample_onsets
            .get(index)
            .copied()
            .unwrap_or(usize::MAX)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_aiff_export() -> usize {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        let wav = std::mem::take(&mut p.preview_output);
        let Ok(aiff) = signalweft_dsp::sample::canonical_wav_to_aiff(&wav) else {
            return 0;
        };
        p.preview_output = aiff;
        p.preview_output.as_ptr() as usize
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn sample_preview_edit_len() -> usize {
    PATCH.with(|p| p.borrow().preview_output.len())
}

/// Explicit host actions, not patch controls. Reading partial capture is forbidden.
#[unsafe(no_mangle)]
pub extern "C" fn patch_recorder_arm(id: u32, frames: usize) -> u32 {
    let Some(id) = NodeId::from_raw(id) else {
        return 0;
    };
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|v| v.arm_graph_recorder(id, frames)),
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_recorder_stop(id: u32) -> u32 {
    let Some(id) = NodeId::from_raw(id) else {
        return 0;
    };
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|v| v.stop_graph_recorder(id)),
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_recorder_clear(id: u32) -> u32 {
    let Some(id) = NodeId::from_raw(id) else {
        return 0;
    };
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|v| v.clear_graph_recorder(id)),
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_recorder_frames(id: u32) -> usize {
    let Some(id) = NodeId::from_raw(id) else {
        return 0;
    };
    PATCH.with(|p| {
        p.borrow()
            .plan
            .as_ref()
            .map_or(0, |v| v.recorded_frames(id))
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_recorder_sample(id: u32, frame: usize, channel: usize) -> f32 {
    let Some(id) = NodeId::from_raw(id) else {
        return f32::NAN;
    };
    PATCH.with(|p| {
        p.borrow()
            .plan
            .as_ref()
            .and_then(|v| v.recorded_frame(id, frame))
            .and_then(|v| v.get(channel).copied())
            .unwrap_or(f32::NAN)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_transport_tempo(bpm: f64) -> u32 {
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|v| v.set_tempo(bpm)),
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_transport_play(playing: u32) -> u32 {
    if playing > 1 {
        return 0;
    }
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        let Some(v) = p.plan.as_mut() else {
            return 0;
        };
        v.play_transport(playing == 1);
        1
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_transport_schedule(frame: u32, bpm: f64) -> u32 {
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|v| v.schedule_tempo_change(u64::from(frame), bpm)),
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_transport_current_tempo() -> f64 {
    PATCH.with(|p| p.borrow().plan.as_ref().map_or(0., |v| v.transport_tempo()))
}
/// Host caller may deliver a complete realtime byte before rendering the next sample.
#[unsafe(no_mangle)]
pub extern "C" fn patch_midi_realtime(id: u32, status: u32) -> u32 {
    let (Some(id), Ok(status)) = (NodeId::from_raw(id), u8::try_from(status)) else {
        return 0;
    };
    let Some(event) = signalweft_dsp::midi::MidiRealtime::parse(&[status]) else {
        return 0;
    };
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|v| v.midi_realtime_event(id, event)),
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_midi_short(id: u32, status: u32, a: u32, b: u32, length: u32) -> u32 {
    let (Some(id), Ok(status), Ok(a), Ok(b)) = (
        NodeId::from_raw(id),
        u8::try_from(status),
        u8::try_from(a),
        u8::try_from(b),
    ) else {
        return 0;
    };
    if !(2..=3).contains(&length) {
        return 0;
    }
    let packet = [status, a, b];
    let Some(event) = signalweft_dsp::midi::MidiEvent::parse(&packet[..length as usize]) else {
        return 0;
    };
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|v| v.midi_event(id, event)),
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_midi_recover(id: u32) -> u32 {
    let Some(id) = NodeId::from_raw(id) else {
        return 0;
    };
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|plan| plan.recover_midi_target(id)),
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_midi_output_frame(id: u32) -> u64 {
    let Some(id) = NodeId::from_raw(id) else {
        return u64::MAX;
    };
    PATCH.with(|p| {
        p.borrow()
            .plan
            .as_ref()
            .and_then(|plan| plan.peek_midi_output(id))
            .map_or(u64::MAX, |packet| packet.frame)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_midi_output_pop(id: u32) -> u32 {
    let Some(id) = NodeId::from_raw(id) else {
        return 0;
    };
    PATCH.with(|p| {
        p.borrow_mut()
            .plan
            .as_mut()
            .and_then(|plan| plan.pop_midi_output(id))
            .map_or(0, |packet| {
                u32::from_le_bytes([packet.bytes[0], packet.bytes[1], packet.bytes[2], 0])
            })
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_midi_broadcast(status: u32, a: u32, b: u32, length: u32) -> u32 {
    let (Ok(status), Ok(a), Ok(b)) = (u8::try_from(status), u8::try_from(a), u8::try_from(b))
    else {
        return 0;
    };
    if !(2..=3).contains(&length) {
        return 0;
    }
    let packet = [status, a, b];
    let Some(event) = signalweft_dsp::midi::MidiEvent::parse(&packet[..length as usize]) else {
        return 0;
    };
    PATCH.with(|p| {
        p.borrow_mut()
            .plan
            .as_mut()
            .map_or(0, |plan| plan.broadcast_midi_event(event) as u32)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_midi_schedule(
    id: u32,
    frame: u32,
    status: u32,
    a: u32,
    b: u32,
    length: u32,
) -> u32 {
    let (Some(id), Ok(status), Ok(a), Ok(b)) = (
        NodeId::from_raw(id),
        u8::try_from(status),
        u8::try_from(a),
        u8::try_from(b),
    ) else {
        return 0;
    };
    if !(2..=3).contains(&length) {
        return 0;
    }
    let packet = [status, a, b];
    let Some(event) = signalweft_dsp::midi::MidiEvent::parse(&packet[..length as usize]) else {
        return 0;
    };
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|v| v.schedule_midi_event(id, u64::from(frame), event)),
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_midi_cc_learn(id: u32, armed: u32) -> u32 {
    let Some(id) = NodeId::from_raw(id) else {
        return 0;
    };
    if armed > 1 {
        return 0;
    }
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|v| v.arm_midi_cc_learn(id, armed == 1)),
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_midi_cc_assignment(id: u32) -> i32 {
    let Some(id) = NodeId::from_raw(id) else {
        return -1;
    };
    PATCH.with(|p| {
        p.borrow()
            .plan
            .as_ref()
            .and_then(|v| v.midi_cc_assignment(id))
            .map_or(-1, |[c, n]| i32::from(c) * 128 + i32::from(n))
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_frequency(id: u32, hz: f64) -> u32 {
    let Some(id) = NodeId::from_raw(id) else {
        return 0;
    };
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|v| v.set_frequency(id, hz)),
        )
    })
}
/// Stable control identifiers for the browser and future native inspectors.
#[unsafe(no_mangle)]
pub extern "C" fn patch_control(id: u32, parameter: u32, value: f64) -> u32 {
    let Some(id) = NodeId::from_raw(id) else {
        return 0;
    };
    PATCH.with(|p| {
        let mut patch = p.borrow_mut();
        let Some(plan) = patch.plan.as_mut() else {
            return 0;
        };
        u32::from(match parameter {
            0 => plan.set_frequency(id, value),
            1 => plan.set_pulse_width(id, value),
            2 => plan.set_gain(id, value),
            3 if value == 0.0 || value == 1.0 => plan.set_muted(id, value == 1.0),
            4 => plan.set_constant(id, value),
            5 => plan.set_vca_level(id, value),
            6 => plan.set_filter_cutoff(id, value),
            7 => plan.set_filter_resonance(id, value),
            8..=10 => plan.set_sweep_control(id, parameter, value),
            11 => plan.set_stereo_width(id, value),
            12 => plan.set_wave_morph(id, value),
            13 => plan.set_fm_depth(id, value),
            14..=15 => plan.set_phase_control(id, parameter, value),
            16 => plan.set_partials(id, value),
            17..=19 | 98..=99 => plan.set_shaper_control(id, parameter, value),
            20 => plan.set_sub_octaves(id, value),
            21 => plan.set_reset_phase(id, value),
            22..=23 => plan.set_unison_control(id, parameter, value),
            24..=27 => plan.set_stereo_matrix(id, parameter, value),
            28..=31 => plan.set_random_control(id, parameter, value),
            32..=42 => plan.set_segment_envelope(id, parameter, value),
            43..=58 => plan.set_adsr_control(id, parameter, value),
            59..=63 => plan.set_detector_control(id, parameter, value),
            64..=66 => plan.set_cv_control(id, parameter, value),
            67..=69 => plan.set_ladder_control(id, parameter, value),
            70..=82 => plan.set_resonator_control(id, parameter, value),
            83 => plan.set_crossover(id, value),
            84..=94 => plan.set_multiband_control(id, parameter, value),
            95..=97 => plan.set_transient_shaper(id, parameter, value),
            100..=104 => plan.set_tape_control(id, parameter, value),
            105..=110 => plan.set_amp_control(id, parameter, value),
            111 => plan.set_convolution_mix(id, value),
            112..=116 => plan.set_cabinet_control(id, parameter, value),
            117..=119 => plan.set_rotary_control(id, parameter, value),
            120..=134 => plan.set_multi_tap_control(id, parameter, value),
            135..=138 => plan.set_reverse_control(id, parameter, value),
            139..=144 => plan.set_wow_control(id, parameter, value),
            145..=146 => plan.set_freeze_control(id, parameter, value),
            147..=149 => plan.set_pitch_shift_control(id, parameter, value),
            341..=343 | 346..=347 => plan.set_midi_route_control(id, parameter, value),
            344..=345 | 736..=737 => plan.set_midi_tuning_control(id, parameter, value),
            348..=349 => plan.set_midi_output_control(id, parameter, value),
            646..=653 => plan.set_coupled_strings_control(id, parameter, value),
            641 => plan.set_latency_align_control(id, parameter, value),
            639..=640 => plan.set_spectral_flux_control(id, parameter, value),
            630..=638 => plan.set_spectral_delay_control(id, parameter, value),
            628..=629 => plan.set_spectral_shift_control(id, parameter, value),
            624..=627 => plan.set_spectral_hold_control(id, parameter, value),
            617..=623 => plan.set_vocoder_control(id, parameter, value),
            614..=616 => plan.set_spectral_morph_control(id, parameter, value),
            609..=613 => plan.set_spectral_gate_control(id, parameter, value),
            604..=608 => plan.set_spectral_band_control(id, parameter, value),
            597..=603 => plan.set_sample_cloud_control(id, parameter, value),
            586..=591 => plan.set_sample_scrub_control(id, parameter, value),
            572..=579 => plan.set_stereo_agc_control(id, parameter, value),
            568..=571 => plan.set_frequency_width_control(id, parameter, value),
            564..=567 => plan.set_stereo_dc_removal_control(id, parameter, value),
            559..=563 => plan.set_stereo_waveshaper_control(id, parameter, value),
            554..=558 => plan.set_stereo_dual_shelf_control(id, parameter, value),
            550..=553 => plan.set_stereo_peaking_eq_control(id, parameter, value),
            546..=549 => plan.set_stereo_band_notch_control(id, parameter, value),
            539..=545 => plan.set_stereo_flanger_control(id, parameter, value),
            536..=538 => plan.set_stereo_precedence_control(id, parameter, value),
            532..=535 => plan.set_random_walk_control(id, parameter, value),
            526..=531 => plan.set_ahr_envelope_control(id, parameter, value),
            523..=525 => plan.set_sequential_switch_control(id, parameter, value),
            521..=522 => plan.set_voltage_selector_control(id, parameter, value),
            519..=520 => plan.set_pulse_measurement_control(id, parameter, value),
            518 => plan.set_trigger_delay_control(id, parameter, value),
            515..=517 => plan.set_trigger_burst_control(id, parameter, value),
            511..=514 => plan.set_stereo_peak_rms_control(id, parameter, value),
            508..=510 => plan.set_bipolar_logic_control(id, parameter, value),
            506..=507 => plan.set_clock_multiplier_control(id, parameter, value),
            502..=505 => plan.set_random_scale_step_control(id, parameter, value),
            499..=501 => plan.set_dual_sample_hold_control(id, parameter, value),
            497..=498 => plan.set_stereo_crossfade_control(id, parameter, value),
            494..=496 => plan.set_asymmetric_slew_control(id, parameter, value),
            491..=493 => plan.set_window_comparator_control(id, parameter, value),
            483..=490 => plan.set_stereo_rms_gate_control(id, parameter, value),
            477..=482 => plan.set_stereo_transient_shaper_control(id, parameter, value),
            474..=476 => plan.set_stereo_tilt_eq_control(id, parameter, value),
            469..=473 => plan.set_stereo_filter_morph_control(id, parameter, value),
            463..=468 => plan.set_stereo_phaser_control(id, parameter, value),
            458..=462 => plan.set_tuned_comb_control(id, parameter, value),
            452..=457 => plan.set_stereo_tremolo_pan_control(id, parameter, value),
            446..=451 => plan.set_stereo_chorus_control(id, parameter, value),
            438..=445 => plan.set_cross_feedback_delay_control(id, parameter, value),
            428..=437 => plan.set_ducking_stereo_delay_control(id, parameter, value),
            423..=427 => plan.set_analytic_morph_control(id, parameter, value),
            422 => plan.set_fm_offset(id, value),
            419..=421 => plan.set_quadrature_control(id, parameter, value),
            415..=418 => plan.set_subharmonic_divider_control(id, parameter, value),
            409..=414 => plan.set_crusher_control(id, parameter, value),
            403..=408 => plan.set_stereo_exciter_control(id, parameter, value),
            389..=402 => plan.set_modal_percussion_control(id, parameter, value),
            383..=388 | 645 => plan.set_driven_waveguide_control(id, parameter, value),
            378..=382 | 642..=644 => plan.set_plucked_string_control(id, parameter, value),
            374..=377 => plan.set_stereo_diffusion_control(id, parameter, value),
            367..=373 => plan.set_dynamic_eq_control(id, parameter, value),
            361..=366 => plan.set_stereo_deesser_control(id, parameter, value),
            354..=360 => plan.set_stereo_expander_control(id, parameter, value),
            350..=353 => plan.set_calibration_control(id, parameter, value),
            337..=340 => plan.set_midi_cc_control(id, parameter, value),
            326..=336 => plan.set_cellular_control(id, parameter, value),
            205..=325 | 700..=719 => plan.set_pattern_control(id, parameter, value),
            720..=723 => plan.set_clock_division_control(id, parameter, value),
            724 => plan.set_bar_control(id, parameter, value),
            725..=730 => plan.set_euclidean_gate_control(id, parameter, value),
            731 => plan.set_mono_priority(id, value),
            732..=734 => plan.set_poly_allocation_control(id, parameter, value),
            735 => plan.set_mono_glide(id, value),
            581 | 592..=596 | 200..=204 => plan.set_poly_sample_control(id, parameter, value),
            580 | 582..=585 | 194..=199 => plan.set_sample_player_control(id, parameter, value),
            191..=193 => plan.set_stereo_balance_control(id, parameter, value),
            185..=190 => plan.set_noise_gate_control(id, parameter, value),
            177..=184 => plan.set_multiband_limiter_control(id, parameter, value),
            171..=176 => plan.set_stereo_compressor_control(id, parameter, value),
            166..=169 => plan.set_spring_control(id, parameter, value),
            157..=165 | 170 => plan.set_reverb_control(id, parameter, value),
            152..=156 => plan.set_granular_control(id, parameter, value),
            150..=151 => plan.set_frequency_shift_control(id, parameter, value),
            _ => false,
        })
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_control_live(id: u32, parameter: u32, value: f64) -> u32 {
    let Some(id) = NodeId::from_raw(id) else {
        return 0;
    };
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|plan| plan.smooth_control(id, parameter, value)),
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_level(gain: f64) -> u32 {
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|v| v.set_monitor(gain)),
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_left() -> f32 {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        let [l, r] = p.plan.as_mut().map_or([0.0; 2], RenderPlan::sample_stereo);
        p.right = r;
        l
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_input_frame(left: f32, right: f32) -> f32 {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        let [l, r] = p
            .plan
            .as_mut()
            .map_or([0.0; 2], |plan| plan.sample_stereo_input([left, right]));
        p.right = r;
        l
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_right() -> f32 {
    PATCH.with(|p| p.borrow().right)
}

#[cfg(test)]
mod patch_tests {
    use super::*;
    #[test]
    fn real_rack_bridge_rejects_invalid_and_renders_stereo() {
        assert!(module_count() > 40);
        assert_eq!(patch_reset(48000), 1);
        let code = |k| ModuleKind::ALL.iter().position(|&v| v == k).unwrap() as u32;
        let sine = patch_add(code(ModuleKind::Sine));
        let out = patch_add(code(ModuleKind::StereoOutput));
        assert_eq!(patch_add(u32::MAX), 0);
        assert_eq!(patch_connect(sine, 0, out, 9), 0);
        assert_eq!(patch_connect(sine, 0, out, 0), 1);
        assert_eq!(patch_connect(sine, 0, out, 1), 1);
        assert_eq!(patch_compile(), 1);
        assert_eq!(patch_frequency(sine, 440.0), 1);
        assert_eq!(patch_left(), 0.0);
        assert_eq!(patch_level(0.1), 1);
        let mut peak = 0.0_f32;
        for _ in 0..4096 {
            let l = patch_left();
            assert_eq!(l, patch_right());
            peak = peak.max(l.abs());
        }
        assert!(peak > 0.08 && peak <= 0.1);
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_gain(
    source: u32,
    source_port: u32,
    dest: u32,
    dest_port: u32,
    gain: f64,
) -> u32 {
    let (Some(source), Some(dest), Ok(source_port), Ok(dest_port)) = (
        NodeId::from_raw(source),
        NodeId::from_raw(dest),
        u8::try_from(source_port),
        u8::try_from(dest_port),
    ) else {
        return 0;
    };
    let cable = Cable {
        source: Port {
            node: source,
            index: source_port,
        },
        destination: Port {
            node: dest,
            index: dest_port,
        },
    };
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        if p.rack.set_cable_gain(cable, gain).is_err() {
            return 0;
        }
        if let Some(plan) = p.plan.as_mut() {
            return u32::from(plan.set_cable_gain(cable, gain));
        }
        1
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn module_latency_frames(code: u32) -> u32 {
    kind(code).map_or(0, |k| k.fixed_latency_frames())
}
#[unsafe(no_mangle)]
pub extern "C" fn module_declared_latency_frames(code: u32, rate: u32) -> i32 {
    kind(code)
        .and_then(|k| k.declared_latency_frames(rate))
        .map_or(-1, |n| n as i32)
}
#[unsafe(no_mangle)]
pub extern "C" fn module_bypass_channels(code: u32) -> u32 {
    kind(code).map_or(0, |k| u32::from(k.bypass_channels()))
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_bypass(id: u32, enabled: u32) -> u32 {
    let Some(id) = NodeId::from_raw(id) else {
        return 0;
    };
    if enabled > 1 {
        return 0;
    }
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|plan| plan.set_bypass(id, enabled == 1)),
        )
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn module_stereo_inputs(code: u32) -> u32 {
    u32::from(kind(code).is_some_and(ModuleKind::stereo_inputs))
}
#[unsafe(no_mangle)]
pub extern "C" fn module_stereo_outputs(code: u32) -> u32 {
    u32::from(kind(code).is_some_and(ModuleKind::stereo_outputs))
}

use signalweft_dsp::spectrum::{
    FFT_BINS, FFT_SIZE, SpectralPeak, SpectralWindow, Spectrum, dominant_peak,
};
struct Analyzer {
    input: Box<[f32; FFT_SIZE]>,
    right: Box<[f32; FFT_SIZE]>,
    fft: Spectrum,
    peak: Option<SpectralPeak>,
    waveform: Option<signalweft_dsp::waveform::WaveformReading>,
}
thread_local! {
 static ANALYZER: RefCell<Analyzer> = RefCell::new(Analyzer{input:Box::new([0.0;FFT_SIZE]),right:Box::new([0.0;FFT_SIZE]),fft:Spectrum::default(),peak:None,waveform:None});
}
#[unsafe(no_mangle)]
pub extern "C" fn spectrum_input_ptr() -> usize {
    ANALYZER.with(|a| a.borrow_mut().input.as_mut_ptr() as usize)
}
#[unsafe(no_mangle)]
pub extern "C" fn spectrum_fft_size() -> usize {
    FFT_SIZE
}
#[unsafe(no_mangle)]
pub extern "C" fn spectrum_bins() -> usize {
    FFT_BINS
}
#[unsafe(no_mangle)]
pub extern "C" fn spectrum_window(code: u32) -> u32 {
    let Some(kind) = SpectralWindow::from_code(code) else {
        return 0;
    };
    ANALYZER.with(|a| a.borrow_mut().fft.set_window(kind));
    1
}
#[unsafe(no_mangle)]
pub extern "C" fn spectrum_analyze() -> usize {
    ANALYZER.with(|a| {
        let mut a = a.borrow_mut();
        let Analyzer {
            input, fft, peak, ..
        } = &mut *a;
        let Some(bins) = fft.analyze(input.as_slice()) else {
            return 0;
        };
        *peak = dominant_peak(bins);
        bins.as_ptr() as usize
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn waveform_right_ptr() -> usize {
    ANALYZER.with(|a| a.borrow_mut().right.as_mut_ptr() as usize)
}
#[unsafe(no_mangle)]
pub extern "C" fn waveform_correlation() -> f64 {
    ANALYZER.with(|a| {
        let a = a.borrow();
        signalweft_dsp::waveform::stereo_correlation(a.input.as_slice(), a.right.as_slice())
            .unwrap_or(2.)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn waveform_analyze(rate: u32) -> u32 {
    ANALYZER.with(|a| {
        let mut a = a.borrow_mut();
        a.waveform = signalweft_dsp::waveform::analyze_waveform(a.input.as_slice(), rate);
        u32::from(a.waveform.is_some())
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn waveform_metric(index: u32) -> f64 {
    ANALYZER.with(|a| {
        a.borrow().waveform.map_or(0., |r| match index {
            0 => r.minimum,
            1 => r.maximum,
            2 => r.mean,
            3 => r.rms,
            4 => r.peak,
            5 => r.frequency.unwrap_or(-1.),
            6 => f64::from(r.periods),
            _ => 0.,
        })
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn spectrum_peak_bin() -> f64 {
    ANALYZER.with(|a| a.borrow().peak.map_or(-1.0, |p| p.bin))
}
#[unsafe(no_mangle)]
pub extern "C" fn spectrum_peak_amplitude() -> f64 {
    ANALYZER.with(|a| a.borrow().peak.map_or(0.0, |p| p.amplitude))
}

#[unsafe(no_mangle)]
pub extern "C" fn patch_budget_metric(index: u32) -> f64 {
    PATCH.with(|p| {
        p.borrow()
            .plan
            .as_ref()
            .and_then(|plan| plan.graph_budget().fields().get(index as usize).copied())
            .unwrap_or(0) as f64
    })
}
/// Packed nonnegative earliest/latest u32 fields; negative codes distinguish
/// unknown, disconnected, and invalid node/plan. Explicit snapshot query only.
#[unsafe(no_mangle)]
pub extern "C" fn patch_declared_path_latency(id: u32) -> i64 {
    let Some(id) = NodeId::from_raw(id) else {
        return -3;
    };
    PATCH.with(|p| {
        p.borrow()
            .plan
            .as_ref()
            .and_then(|plan| plan.declared_path_latency(id))
            .map_or(-3, encode_path_latency)
    })
}
fn encode_path_latency(path: signalweft_dsp::plan::DeclaredPathLatency) -> i64 {
    path.packed()
}
/// Fresh bounded array of (stable engine ID, packed latency); the caller must
/// copy immediately. The next snapshot or reset may invalidate the pointer.
#[unsafe(no_mangle)]
pub extern "C" fn patch_latency_snapshot_ptr() -> usize {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        let snapshot = p
            .plan
            .as_ref()
            .map_or_else(Vec::new, |plan| plan.declared_latency_snapshot());
        p.latency_snapshot.clear();
        for (id, path) in snapshot {
            p.latency_snapshot.push(i64::from(id.get()));
            p.latency_snapshot.push(encode_path_latency(path));
        }
        p.latency_snapshot.as_ptr() as usize
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_latency_snapshot_count() -> usize {
    PATCH.with(|p| p.borrow().latency_snapshot.len() / 2)
}
/// Host block accounting. Negative duration denotes unavailable timing.
#[unsafe(no_mangle)]
pub extern "C" fn patch_processor_block(frames: u32, elapsed_ns: f64) -> u32 {
    let time = if elapsed_ns == -1.0 {
        None
    } else {
        if !elapsed_ns.is_finite()
            || !(0.0..=9_007_199_254_740_991.0).contains(&elapsed_ns)
            || elapsed_ns.fract() != 0.0
        {
            return 0;
        }
        Some(elapsed_ns as u64)
    };
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|plan| plan.observe_processor_block(frames, time)),
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_processor_metric(index: u32) -> f64 {
    PATCH.with(|p| {
        p.borrow()
            .plan
            .as_ref()
            .and_then(|plan| {
                plan.processor_reading()
                    .fields()
                    .get(index as usize)
                    .copied()
            })
            .unwrap_or(0) as f64
    })
}

/// Latest attenuation in dB; negative sentinel for unknown or wrong-kind IDs.
#[unsafe(no_mangle)]
pub extern "C" fn patch_deesser_reduction_db(id: u32) -> f64 {
    let Some(id) = NodeId::from_raw(id) else {
        return -1.;
    };
    PATCH.with(|p| {
        p.borrow()
            .plan
            .as_ref()
            .and_then(|plan| plan.deesser_reduction_db(id))
            .unwrap_or(-1.)
    })
}
/// Snapshot and reset the engine's pre-monitor measurement, independently of output volume.
#[unsafe(no_mangle)]
pub extern "C" fn patch_take_meter() -> f64 {
    PATCH.with(|p| {
        let mut p = p.borrow_mut();
        p.meter = p
            .plan
            .as_mut()
            .map_or(Default::default(), RenderPlan::take_meter);
        p.meter.frames as f64
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn patch_meter(channel: u32, kind: u32) -> f64 {
    if channel > 1 {
        return 0.0;
    }
    PATCH.with(|p| {
        let p = p.borrow();
        let i = channel as usize;
        match kind {
            0 => p.meter.peak[i],
            1 => p.meter.rms[i],
            2 => p.meter.clipped[i] as f64,
            _ => 0.0,
        }
    })
}

// Separate numerical preview state: never changes the compiled patch or playback.
use signalweft_dsp::tuning::Tuning;
thread_local! {
    static SCALE_PREVIEW: RefCell<(Vec<u8>, Option<Tuning>)> = const { RefCell::new((Vec::new(), None)) };
}
#[unsafe(no_mangle)]
pub extern "C" fn tuning_preview_begin(length: usize) -> usize {
    SCALE_PREVIEW.with(|state| {
        let mut state = state.borrow_mut();
        state.0.clear();
        state.1 = None;
        if !(1..=65536).contains(&length) {
            return 0;
        }
        state.0.resize(length, 0);
        state.0.as_mut_ptr() as usize
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn tuning_preview_commit() -> u32 {
    SCALE_PREVIEW.with(|state| {
        let mut state = state.borrow_mut();
        let bytes = std::mem::take(&mut state.0);
        state.1 = std::str::from_utf8(&bytes)
            .ok()
            .and_then(|text| Tuning::parse_scala(text).ok());
        state.1.as_ref().map_or(0, |t| t.degrees() as u32)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn tuning_preview_cv(note: u32) -> f64 {
    SCALE_PREVIEW.with(|state| {
        if note >= 128 {
            return f64::NAN;
        }
        state
            .borrow()
            .1
            .as_ref()
            .and_then(|t| t.octave_cv(note as u8))
            .unwrap_or(f64::NAN)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn tuning_preview_apply(id: u32) -> u32 {
    let (Some(id), Some(tuning)) = (
        NodeId::from_raw(id),
        SCALE_PREVIEW.with(|state| state.borrow().1.clone()),
    ) else {
        return 0;
    };
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|plan| plan.set_midi_tuning(id, tuning)),
        )
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn tuning_key_map_apply(id: u32) -> u32 {
    let bytes = SCALE_PREVIEW.with(|s| std::mem::take(&mut s.borrow_mut().0));
    let (Some(id), Ok(text)) = (NodeId::from_raw(id), std::str::from_utf8(&bytes)) else {
        return 0;
    };
    PATCH.with(|p| {
        u32::from(
            p.borrow_mut()
                .plan
                .as_mut()
                .is_some_and(|plan| plan.set_midi_key_map(id, text)),
        )
    })
}

thread_local! {static MAP_PREVIEW:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};}
#[unsafe(no_mangle)]
pub extern "C" fn tuning_map_preview_begin(length: usize) -> usize {
    MAP_PREVIEW.with(|state| {
        let mut state = state.borrow_mut();
        state.clear();
        if length == 0 || length > 1024 {
            return 0;
        }
        state.resize(length, 0);
        state.as_mut_ptr() as usize
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn tuning_map_preview_configure(note: u32, hz: f64) -> u32 {
    let bytes = MAP_PREVIEW.with(|s| std::mem::take(&mut *s.borrow_mut()));
    let (Ok(note), Ok(text)) = (u8::try_from(note), std::str::from_utf8(&bytes)) else {
        return 0;
    };
    SCALE_PREVIEW.with(|s| {
        let mut state = s.borrow_mut();
        let Some(mut candidate) = state.1.clone() else {
            return 0;
        };
        if !candidate.set_reference(note, hz) || !candidate.set_key_map(text) {
            state.1 = None;
            return 0;
        }
        state.1 = Some(candidate);
        1
    })
}

// Explicit local file staging, independent of the authored patch.
use signalweft_dsp::smf::{MAX_SMF_BYTES, TimedSmf, parse_smf};
struct SmfPreview {
    upload: Vec<u8>,
    timed: Option<TimedSmf>,
    format: u16,
    tracks: u16,
    ppq: u16,
    ignored: usize,
    lanes: [u32; 512],
}
impl Default for SmfPreview {
    fn default() -> Self {
        Self {
            upload: Vec::new(),
            timed: None,
            format: 0,
            tracks: 0,
            ppq: 0,
            ignored: 0,
            lanes: [0; 512],
        }
    }
}
thread_local! {static SMF_PREVIEW:RefCell<SmfPreview>=RefCell::new(SmfPreview::default());}
#[unsafe(no_mangle)]
pub extern "C" fn smf_preview_begin(length: usize) -> usize {
    SMF_PREVIEW.with(|state| {
        let mut state = state.borrow_mut();
        *state = SmfPreview::default();
        if !(1..=MAX_SMF_BYTES).contains(&length) {
            return 0;
        }
        state.upload.resize(length, 0);
        state.upload.as_mut_ptr() as usize
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn smf_preview_commit() -> u32 {
    SMF_PREVIEW.with(|state| {
        let mut state = state.borrow_mut();
        let bytes = std::mem::take(&mut state.upload);
        *state = SmfPreview::default();
        let Ok(file) = parse_smf(&bytes) else {
            return 0;
        };
        let Some(timed) = file.timed() else {
            return 0;
        };
        if timed.duration.micros().is_none_or(|us| us > 86_400_000_000) {
            return 0;
        }
        for e in &timed.packets {
            state.lanes[usize::from(e.packet.track) * 16 + usize::from(e.packet.status & 15)] += 1;
        }
        state.format = file.format;
        state.tracks = file.tracks;
        state.ppq = file.ppq;
        state.ignored = file.ignored;
        state.timed = Some(timed);
        1
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn smf_preview_info(index: u32) -> u64 {
    SMF_PREVIEW.with(|state| {
        let state = state.borrow();
        let Some(t) = &state.timed else {
            return 0;
        };
        match index {
            0 => u64::from(state.format),
            1 => u64::from(state.tracks),
            2 => u64::from(state.ppq),
            3 => t.packets.len() as u64,
            4 => state.ignored as u64,
            5 => t.duration.micros().unwrap_or(0),
            _ => 0,
        }
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn smf_preview_lane_count(track: u32, channel: u32) -> u32 {
    SMF_PREVIEW.with(|state| {
        let state = state.borrow();
        if track >= u32::from(state.tracks) || channel >= 16 {
            return 0;
        }
        state.lanes[track as usize * 16 + channel as usize]
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn smf_preview_packet(index: u32, field: u32) -> u64 {
    SMF_PREVIEW.with(|state| {
        let state = state.borrow();
        let Some(e) = state
            .timed
            .as_ref()
            .and_then(|t| t.packets.get(index as usize))
        else {
            return 0;
        };
        match field {
            0 => u64::from(e.packet.track),
            1 => u64::from(e.packet.status),
            2 => u64::from(e.packet.a),
            3 => u64::from(e.packet.b),
            4 => u64::from(e.packet.length),
            5 => u64::try_from(e.time.numerator()).unwrap_or(0),
            6 => u64::from(e.time.denominator()),
            _ => 0,
        }
    })
}

thread_local! {static SMF_EXPORT:RefCell<(Vec<u8>,Vec<u8>)>=const{RefCell::new((Vec::new(),Vec::new()))};}
#[unsafe(no_mangle)]
pub extern "C" fn smf_export_begin(count: usize) -> usize {
    SMF_EXPORT.with(|s| {
        let mut s = s.borrow_mut();
        s.0.clear();
        s.1.clear();
        if !(1..=signalweft_dsp::smf::MAX_EXPORT_PACKETS).contains(&count) {
            return 0;
        }
        s.0.resize(count * 16, 0);
        s.0.as_mut_ptr() as usize
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn smf_export_commit() -> usize {
    use signalweft_dsp::smf::{Packet, SmfTime, TimedPacket, export_smf_type0};
    SMF_EXPORT.with(|s| {
        let mut s = s.borrow_mut();
        let bytes = std::mem::take(&mut s.0);
        s.1.clear();
        let (packets, remainder) = bytes.as_chunks::<16>();
        if !remainder.is_empty() {
            return 0;
        }
        let mut events = Vec::with_capacity(packets.len());
        for b in packets {
            let Some(time) = SmfTime::from_micros_ratio(
                u64::from_le_bytes(b[0..8].try_into().unwrap()),
                u16::from_le_bytes(b[8..10].try_into().unwrap()),
            ) else {
                return 0;
            };
            if b[14] != 0 || b[15] != 0 {
                return 0;
            }
            events.push(TimedPacket {
                packet: Packet {
                    track: 0,
                    tick: 0,
                    status: b[10],
                    a: b[11],
                    b: b[12],
                    length: b[13],
                },
                time,
            });
        }
        let Some(output) = export_smf_type0(&events) else {
            return 0;
        };
        s.1 = output;
        s.1.len()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn smf_export_ptr() -> usize {
    SMF_EXPORT.with(|s| {
        let s = s.borrow();
        if s.1.is_empty() {
            0
        } else {
            s.1.as_ptr() as usize
        }
    })
}
