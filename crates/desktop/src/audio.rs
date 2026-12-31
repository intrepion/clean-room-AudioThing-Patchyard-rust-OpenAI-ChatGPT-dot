//! Output-only device adapter. Never opens a device until explicitly requested.
use cpal::{
    FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use signalweft_dsp::{plan::RenderPlan, rack::Rack};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub struct AudioOutput {
    _stream: Stream,
    failed: Arc<AtomicBool>,
}
impl AudioOutput {
    pub fn start(rack: &Rack) -> Result<Self> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("No default audio output")?;
        let supported = device.default_output_config()?;
        let format = supported.sample_format();
        let config: StreamConfig = supported.into();
        if config.channels == 0 {
            return Err("Invalid output channel count".into());
        }
        let mut plan = RenderPlan::compile(rack, config.sample_rate)
            .map_err(|e| format!("Audio graph: {e:?}"))?;
        plan.set_monitor(0.05);
        let failed = Arc::new(AtomicBool::new(false));
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, config, plan, failed.clone()),
            SampleFormat::F64 => build::<f64>(&device, config, plan, failed.clone()),
            SampleFormat::I8 => build::<i8>(&device, config, plan, failed.clone()),
            SampleFormat::I16 => build::<i16>(&device, config, plan, failed.clone()),
            SampleFormat::I24 => build::<cpal::I24>(&device, config, plan, failed.clone()),
            SampleFormat::I32 => build::<i32>(&device, config, plan, failed.clone()),
            SampleFormat::I64 => build::<i64>(&device, config, plan, failed.clone()),
            SampleFormat::U8 => build::<u8>(&device, config, plan, failed.clone()),
            SampleFormat::U16 => build::<u16>(&device, config, plan, failed.clone()),
            SampleFormat::U32 => build::<u32>(&device, config, plan, failed.clone()),
            SampleFormat::U64 => build::<u64>(&device, config, plan, failed.clone()),
            _ => return Err(format!("Unsupported output format {format:?}").into()),
        }?;
        stream.play()?;
        Ok(Self {
            _stream: stream,
            failed,
        })
    }
    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }
}
fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    mut plan: RenderPlan,
    failed: Arc<AtomicBool>,
) -> std::result::Result<Stream, cpal::Error> {
    let channels = config.channels as usize;
    let error_flag = failed.clone();
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            if failed.load(Ordering::Relaxed) {
                data.fill(T::from_sample(0.0));
                return;
            }
            write_frames(data, channels, || plan.sample_stereo());
        },
        move |_error| {
            error_flag.store(true, Ordering::Relaxed);
        },
        None,
    )
}
fn write_frames<T: Sample + FromSample<f32>>(
    output: &mut [T],
    channels: usize,
    mut frame: impl FnMut() -> [f32; 2],
) {
    if channels == 0 {
        output.fill(T::from_sample(0.0));
        return;
    }
    let mut chunks = output.chunks_exact_mut(channels);
    for device_frame in &mut chunks {
        let [l, r] = frame();
        if channels == 1 {
            device_frame[0] = T::from_sample((l + r) * 0.5);
        } else {
            device_frame[0] = T::from_sample(l);
            device_frame[1] = T::from_sample(r);
            device_frame[2..].fill(T::from_sample(0.0));
        }
    }
    chunks.into_remainder().fill(T::from_sample(0.0));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_callback_mapping_mono_stereo_and_surround() {
        let mut surround = [1.0_f32; 9];
        let mut frames = 0;
        write_frames(&mut surround, 4, || {
            frames += 1;
            [0.25, -0.5]
        });
        assert_eq!(surround, [0.25, -0.5, 0.0, 0.0, 0.25, -0.5, 0.0, 0.0, 0.0]);
        assert_eq!(frames, 2);
        let mut mono = [0.0_f32; 2];
        write_frames(&mut mono, 1, || [0.25, -0.5]);
        assert_eq!(mono, [-0.125; 2]);
        let mut stereo = [0_i16; 4];
        write_frames(&mut stereo, 2, || [0.25, -0.5]);
        assert_eq!(
            stereo,
            [
                i16::from_sample(0.25_f32),
                i16::from_sample(-0.5_f32),
                i16::from_sample(0.25_f32),
                i16::from_sample(-0.5_f32)
            ]
        );
    }
    #[test]
    fn callback_uses_shared_engine_and_stays_bounded() {
        let mut plan = RenderPlan::compile(&crate::starter_rack(), 48000).unwrap();
        plan.set_monitor(0.05);
        let mut buffer = [0.0_f32; 777 * 2];
        write_frames(&mut buffer, 2, || plan.sample_stereo());
        assert!(buffer.iter().all(|x| x.abs() <= 0.05));
        assert!(buffer.iter().any(|x| x.abs() > 0.01));
        assert!(buffer.as_chunks::<2>().0.iter().all(|x| x[0] == x[1]));
    }
}
