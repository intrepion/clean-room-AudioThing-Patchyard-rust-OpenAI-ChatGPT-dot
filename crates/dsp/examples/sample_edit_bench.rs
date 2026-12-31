//! Uninstrumented deterministic local media import/edit benchmark.
//! No external recordings, devices, or filesystem reads.
use signalweft_dsp::sample::{SampleBuffer, aiff_to_wav};
use std::{hint::black_box, time::Instant};
const FRAMES: usize = 32768;
const REPEATS: usize = 31;
fn scalar(i: usize) -> i32 {
    ((i as u32).wrapping_mul(1664525).wrapping_add(1013904223) >> 8) as i32 - 8388608
}
fn wav(bits: u16, float: bool, rate: u32) -> Vec<u8> {
    let size = (FRAMES * 2 * usize::from(bits / 8)) as u32;
    let align = 2 * (bits / 8);
    let mut v = Vec::with_capacity(44 + size as usize);
    v.extend(b"RIFF");
    v.extend((36 + size).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16_u32.to_le_bytes());
    v.extend((if float { 3_u16 } else { 1_u16 }).to_le_bytes());
    v.extend(2_u16.to_le_bytes());
    v.extend(rate.to_le_bytes());
    v.extend((rate * u32::from(align)).to_le_bytes());
    v.extend(align.to_le_bytes());
    v.extend(bits.to_le_bytes());
    v.extend(b"data");
    v.extend(size.to_le_bytes());
    for i in 0..FRAMES * 2 {
        let x = scalar(i);
        match (bits, float) {
            (8, false) => v.push(((x >> 16) + 128) as u8),
            (16, false) => v.extend(((x >> 8) as i16).to_le_bytes()),
            (24, false) => v.extend(&x.to_le_bytes()[..3]),
            (32, false) => v.extend((x << 8).to_le_bytes()),
            (32, true) => v.extend((x as f32 / 8388608.).to_le_bytes()),
            _ => unreachable!(),
        }
    }
    v
}
fn aiff16() -> Vec<u8> {
    let size = (FRAMES * 4) as u32;
    let mut v = Vec::new();
    v.extend(b"FORM");
    v.extend((46 + size).to_be_bytes());
    v.extend(b"AIFFCOMM");
    v.extend(18_u32.to_be_bytes());
    v.extend(2_u16.to_be_bytes());
    v.extend((FRAMES as u32).to_be_bytes());
    v.extend(16_u16.to_be_bytes());
    // Extended precision 48000 = 1.46484375 * 2^15.
    v.extend([0x40, 0x0e, 0xbb, 0x80, 0, 0, 0, 0, 0, 0]);
    v.extend(b"SSND");
    v.extend((8 + size).to_be_bytes());
    v.extend([0; 8]);
    for i in 0..FRAMES * 2 {
        v.extend(((scalar(i) >> 8) as i16).to_be_bytes());
    }
    v
}
fn measure(mut work: impl FnMut() -> usize) -> (u128, u128, usize) {
    for _ in 0..3 {
        black_box(work());
    }
    let mut times = [0; REPEATS];
    let mut digest = 0usize;
    for t in &mut times {
        let start = Instant::now();
        digest = digest.wrapping_add(black_box(work()));
        *t = start.elapsed().as_nanos();
    }
    times.sort_unstable();
    (times[REPEATS / 2], times[REPEATS - 1], digest)
}
fn report(label: &str, work: impl FnMut() -> usize) {
    let (p50, p99, check) = measure(work);
    println!("{label},{p50},{p99},{check}");
}
fn main() {
    println!("workload,p50_ns,p99_ns,checksum");
    for rate in [48000, 96000] {
        for (bits, float) in [
            (8, false),
            (16, false),
            (24, false),
            (32, false),
            (32, true),
        ] {
            let bytes = wav(bits, float, rate);
            report(
                &format!(
                    "decode_{bits}_{}_{rate}",
                    if float { "float" } else { "pcm" }
                ),
                || {
                    let b = SampleBuffer::from_wav(black_box(&bytes)).unwrap();
                    black_box(b.range_peak(0, FRAMES)).unwrap().to_bits() as usize
                },
            );
            let b = SampleBuffer::from_wav(&bytes).unwrap();
            report(
                &format!(
                    "edit_dc_seam_resample_{bits}_{}_{rate}",
                    if float { "float" } else { "pcm" }
                ),
                || {
                    let (copy, _, _) = b.dc_corrected([0, FRAMES], 0).unwrap();
                    let seam = copy.seam_copy([0, FRAMES], 0, false, 1024).unwrap();
                    let out = seam
                        .resample_copy([0, seam.frames()], 0, false, 44100)
                        .unwrap();
                    let result = out
                        .edited_wav_channels([0, out.frames()], true, [16, 16], false, 0)
                        .unwrap();
                    result.len().wrapping_add(result[44] as usize)
                },
            );
        }
    }
    let aiff = aiff16();
    report("convert_aiff16_48000", || {
        let wav = aiff_to_wav(black_box(&aiff)).unwrap();
        let b = SampleBuffer::from_wav(&wav).unwrap();
        b.frames() + wav.len()
    });
}
