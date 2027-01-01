//! Bounded in-memory PCM WAV import and deterministic one-shot playback.
//! File selection and reads belong to the caller, never the render callback.
use std::sync::Arc;

pub const MAX_WAV_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_SAMPLE_FRAMES: usize = 262_144;

#[derive(Debug, Clone)]
pub struct SampleBuffer {
    rate: u32,
    frames: Arc<[[f32; 2]]>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveError {
    Size,
    Format,
    Rate,
    Empty,
}
fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        data.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}
fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        data.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SampleEncoding {
    Pcm8,
    Pcm16,
    Pcm24,
    Pcm32,
    Float32,
}
impl SampleEncoding {
    fn bytes(self) -> usize {
        match self {
            Self::Pcm8 => 1,
            Self::Pcm16 => 2,
            Self::Pcm24 => 3,
            Self::Pcm32 | Self::Float32 => 4,
        }
    }
    fn decode(self, bytes: &[u8]) -> Option<f32> {
        let value = match self {
            Self::Pcm8 => (f32::from(bytes[0]) - 128.) / 128.,
            Self::Pcm16 => f32::from(i16::from_le_bytes([bytes[0], bytes[1]])) / 32768.,
            Self::Pcm24 => {
                let signed = i32::from_le_bytes([0, bytes[0], bytes[1], bytes[2]]) >> 8;
                signed as f32 / 8388608.
            }
            Self::Pcm32 => {
                i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f32 / 2147483648.
            }
            Self::Float32 => f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        };
        if (-1. ..=1.).contains(&value) {
            Some(value)
        } else {
            None
        }
    }
}

fn be_u16(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(
        data.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}
fn be_u32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        data.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}
/// AIFF encodes a source rate in a ten-byte extended number. The supported
/// subset requires the exact representation of a positive integral rate.
fn aiff_rate(bytes: &[u8]) -> Option<u32> {
    let exponent = i32::from(be_u16(bytes, 0)?) - 16383;
    if !(0..=31).contains(&exponent) {
        return None;
    }
    let mantissa = u64::from_be_bytes(bytes.get(2..10)?.try_into().ok()?);
    let shift = (63 - exponent) as u32;
    if mantissa & (1u64 << 63) == 0 || mantissa & ((1u64 << shift) - 1) != 0 {
        return None;
    }
    let rate = u32::try_from(mantissa >> shift).ok()?;
    (8000..=192000).contains(&rate).then_some(rate)
}
/// Explicit local conversion of a bounded, uncompressed 16- or 24-bit AIFF
/// source into same-bit-depth integer PCM WAV. The caller retains the source.
/// No compressed AIFF-C, external codecs or inferred trailing samples.
pub fn aiff_to_wav(data: &[u8]) -> Result<Vec<u8>, WaveError> {
    if data.len() < 12 || data.len() > MAX_WAV_BYTES {
        return Err(WaveError::Size);
    }
    if &data[..4] != b"FORM"
        || &data[8..12] != b"AIFF"
        || be_u32(data, 4)
            .and_then(|v| v.checked_add(8))
            .map(|v| v as usize)
            != Some(data.len())
    {
        return Err(WaveError::Format);
    }
    let mut pos = 12usize;
    let mut common = None;
    let mut sound = None;
    while pos < data.len() {
        let header = data
            .get(pos..pos.checked_add(8).ok_or(WaveError::Format)?)
            .ok_or(WaveError::Format)?;
        let size = be_u32(header, 4).ok_or(WaveError::Format)? as usize;
        let start = pos + 8;
        let end = start.checked_add(size).ok_or(WaveError::Format)?;
        let chunk = data.get(start..end).ok_or(WaveError::Format)?;
        match &header[..4] {
            b"COMM" => {
                if common.is_some() || chunk.len() != 18 {
                    return Err(WaveError::Format);
                }
                let channels = be_u16(chunk, 0).ok_or(WaveError::Format)?;
                let frames = be_u32(chunk, 2).ok_or(WaveError::Format)? as usize;
                let bits = be_u16(chunk, 6).ok_or(WaveError::Format)?;
                let rate = aiff_rate(&chunk[8..]).ok_or(WaveError::Rate)?;
                if !(1..=2).contains(&channels) || !matches!(bits, 16 | 24) {
                    return Err(WaveError::Format);
                }
                if frames == 0 {
                    return Err(WaveError::Empty);
                }
                if frames > MAX_SAMPLE_FRAMES {
                    return Err(WaveError::Size);
                }
                common = Some((channels, frames, bits, rate));
            }
            b"SSND" => {
                if sound.is_some() || be_u32(chunk, 4) != Some(0) {
                    return Err(WaveError::Format);
                }
                let offset = be_u32(chunk, 0).ok_or(WaveError::Format)? as usize;
                let audio = chunk
                    .get(8usize.checked_add(offset).ok_or(WaveError::Format)?..)
                    .ok_or(WaveError::Format)?;
                sound = Some(audio);
            }
            _ => {}
        }
        pos = end.checked_add(size % 2).ok_or(WaveError::Format)?;
        if pos > data.len() {
            return Err(WaveError::Format);
        }
    }
    let (channels, frames, bits, rate) = common.ok_or(WaveError::Format)?;
    let audio = sound.ok_or(WaveError::Format)?;
    let sample_bytes = usize::from(bits / 8);
    let stride = usize::from(channels) * sample_bytes;
    if frames.checked_mul(stride) != Some(audio.len()) {
        return Err(WaveError::Format);
    }
    let size = u32::try_from(audio.len()).map_err(|_| WaveError::Size)?;
    let length = 44usize + audio.len() + audio.len() % 2;
    if length > MAX_WAV_BYTES {
        return Err(WaveError::Size);
    }
    let mut out = Vec::with_capacity(length);
    out.extend(b"RIFF");
    out.extend((36 + size + size % 2).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(channels.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * stride as u32).to_le_bytes());
    out.extend((stride as u16).to_le_bytes());
    out.extend(bits.to_le_bytes());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    for sample in audio.chunks_exact(sample_bytes) {
        out.extend(sample.iter().rev().copied());
    }
    if !size.is_multiple_of(2) {
        out.push(0);
    }
    Ok(out)
}
/// Convert an explicitly exported canonical stereo PCM16/24 WAV to AIFF.
/// The strict canonical layout avoids guessing ancillary chunk semantics.
pub fn canonical_wav_to_aiff(wav: &[u8]) -> Result<Vec<u8>, WaveError> {
    let b = SampleBuffer::from_wav(wav)?;
    if wav.len() < 44
        || &wav[12..16] != b"fmt "
        || u32_at(wav, 16) != Some(16)
        || u16_at(wav, 20) != Some(1)
        || u16_at(wav, 22) != Some(2)
        || &wav[36..40] != b"data"
    {
        return Err(WaveError::Format);
    }
    let bits = u16_at(wav, 34).ok_or(WaveError::Format)?;
    if !matches!(bits, 16 | 24) {
        return Err(WaveError::Format);
    }
    let audio = &wav[44..];
    let size = audio.len() as u32;
    if u32_at(wav, 40) != Some(size) || audio.len() != b.frames() * usize::from(bits / 4) {
        return Err(WaveError::Format);
    }
    let len = 54 + audio.len();
    if len > MAX_WAV_BYTES {
        return Err(WaveError::Size);
    }
    let rate = b.rate();
    let exponent = 31 - rate.leading_zeros();
    let mantissa = u64::from(rate) << (63 - exponent);
    let mut out = Vec::with_capacity(len);
    out.extend(b"FORM");
    out.extend((len as u32 - 8).to_be_bytes());
    out.extend(b"AIFFCOMM");
    out.extend(18u32.to_be_bytes());
    out.extend(2u16.to_be_bytes());
    out.extend((b.frames() as u32).to_be_bytes());
    out.extend(bits.to_be_bytes());
    out.extend((16383u16 + exponent as u16).to_be_bytes());
    out.extend(mantissa.to_be_bytes());
    out.extend(b"SSND");
    out.extend((size + 8).to_be_bytes());
    out.extend([0u8; 8]);
    for sample in audio.chunks_exact(usize::from(bits / 8)) {
        out.extend(sample.iter().rev().copied());
    }
    Ok(out)
}
impl SampleBuffer {
    pub fn from_wav(data: &[u8]) -> Result<Self, WaveError> {
        if data.len() > MAX_WAV_BYTES || data.len() < 12 {
            return Err(WaveError::Size);
        }
        if &data[..4] != b"RIFF"
            || &data[8..12] != b"WAVE"
            || u32_at(data, 4)
                .and_then(|n| n.checked_add(8))
                .map(|n| n as usize)
                != Some(data.len())
        {
            return Err(WaveError::Format);
        }
        let mut pos = 12usize;
        let mut format = None;
        let mut samples = None;
        let mut fact = None;
        let mut duplicate_fact = false;
        while pos < data.len() {
            let header = data
                .get(pos..pos.checked_add(8).ok_or(WaveError::Format)?)
                .ok_or(WaveError::Format)?;
            let size = u32_at(header, 4).ok_or(WaveError::Format)? as usize;
            let start = pos + 8;
            let end = start.checked_add(size).ok_or(WaveError::Format)?;
            let chunk = data.get(start..end).ok_or(WaveError::Format)?;
            if &header[..4] == b"fmt " {
                if format.is_some() {
                    return Err(WaveError::Format);
                }
                let original_tag = u16_at(chunk, 0).ok_or(WaveError::Format)?;
                let bits = u16_at(chunk, 14).ok_or(WaveError::Format)?;
                let channels = u16_at(chunk, 2).ok_or(WaveError::Format)? as usize;
                let extensible = original_tag == 0xfffe;
                let tag = if extensible {
                    // Fixed-size mono/stereo subset. Do not silently decode
                    // a precision/container mismatch or noncanonical speaker order.
                    if chunk.len() != 40
                        || u16_at(chunk, 16) != Some(22)
                        || u16_at(chunk, 18) != Some(bits)
                        || chunk[26..40]
                            != [0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]
                    {
                        return Err(WaveError::Format);
                    }
                    let mask = u32_at(chunk, 20).ok_or(WaveError::Format)?;
                    if !matches!((channels, mask), (1, 0 | 1 | 4) | (2, 0 | 3)) {
                        return Err(WaveError::Format);
                    }
                    u16_at(chunk, 24).ok_or(WaveError::Format)?
                } else {
                    original_tag
                };
                let pcm = extensible || chunk.len() == 16;
                let float = extensible
                    || chunk.len() == 16
                    || (chunk.len() == 18 && u16_at(chunk, 16) == Some(0));
                let encoding = match (tag, bits) {
                    (1, 8) if pcm => SampleEncoding::Pcm8,
                    (1, 16) if pcm => SampleEncoding::Pcm16,
                    (1, 24) if pcm => SampleEncoding::Pcm24,
                    (1, 32) if pcm => SampleEncoding::Pcm32,
                    (3, 32) if float => SampleEncoding::Float32,
                    _ => return Err(WaveError::Format),
                };
                let rate = u32_at(chunk, 4).ok_or(WaveError::Format)?;
                if !(8000..=192000).contains(&rate) {
                    return Err(WaveError::Rate);
                }
                if !(1..=2).contains(&channels)
                    || u16_at(chunk, 12) != Some((channels * encoding.bytes()) as u16)
                    || u32_at(chunk, 8) != Some(rate * (channels * encoding.bytes()) as u32)
                {
                    return Err(WaveError::Format);
                }
                format = Some((channels, rate, encoding));
            } else if &header[..4] == b"data" && samples.replace(chunk).is_some() {
                return Err(WaveError::Format);
            } else if &header[..4] == b"fact" {
                duplicate_fact |= fact.replace(chunk).is_some();
            }
            pos = end.checked_add(size % 2).ok_or(WaveError::Format)?;
            if pos > data.len() {
                return Err(WaveError::Format);
            }
        }
        let (channels, rate, encoding) = format.ok_or(WaveError::Format)?;
        let samples = samples.ok_or(WaveError::Format)?;
        let bytes = encoding.bytes();
        let stride = channels * bytes;
        if !samples.len().is_multiple_of(stride) {
            return Err(WaveError::Format);
        }
        let frames = samples.len() / stride;
        if frames == 0 {
            return Err(WaveError::Empty);
        }
        if frames > MAX_SAMPLE_FRAMES {
            return Err(WaveError::Size);
        }
        if encoding == SampleEncoding::Float32
            && (duplicate_fact
                || fact.is_some_and(|chunk| {
                    chunk.len() != 4 || u32_at(chunk, 0) != Some(frames as u32)
                }))
        {
            return Err(WaveError::Format);
        }
        let decoded: Vec<_> = samples
            .chunks_exact(stride)
            .map(|frame| {
                let left = encoding.decode(&frame[..bytes])?;
                let right = if channels == 2 {
                    encoding.decode(&frame[bytes..])?
                } else {
                    left
                };
                Some([left, right])
            })
            .collect::<Option<Vec<_>>>()
            .ok_or(WaveError::Format)?;
        Ok(Self {
            rate,
            frames: decoded.into(),
        })
    }
    /// Offline edit helpers: frame ranges are half-open, with no render-side allocation.
    pub fn range_peak(&self, start: usize, end: usize) -> Option<f32> {
        let frames = self.frames.get(start..end).filter(|f| !f.is_empty())?;
        Some(frames.iter().flatten().fold(0.0_f32, |m, x| m.max(x.abs())))
    }
    pub fn range_bounds(&self, start: usize, end: usize, channel: usize) -> Option<[f32; 2]> {
        if channel >= 2 {
            return None;
        }
        let frames = self.frames.get(start..end).filter(|f| !f.is_empty())?;
        Some(
            frames
                .iter()
                .map(|x| x[channel])
                .fold([1., -1.], |[lo, hi], x| [lo.min(x), hi.max(x)]),
        )
    }
    fn fade_valid(&self, start: usize, end: usize, fade_in: usize, fade_out: usize) -> bool {
        start < end
            && end <= self.frames.len()
            && fade_in
                .checked_add(fade_out)
                .is_some_and(|n| n <= end - start)
    }
    fn fade_weight(i: usize, len: usize, fade_in: usize, fade_out: usize) -> f32 {
        if i < fade_in {
            if fade_in == 1 {
                0.
            } else {
                i as f32 / (fade_in - 1) as f32
            }
        } else if i >= len - fade_out {
            if fade_out == 1 {
                0.
            } else {
                (len - 1 - i) as f32 / (fade_out - 1) as f32
            }
        } else {
            1.
        }
    }
    fn transform_frame(
        &self,
        start: usize,
        end: usize,
        index: usize,
        reverse: bool,
        channel_mode: u32,
    ) -> [f32; 2] {
        let [l, r] = self.frames[if reverse {
            end - 1 - index
        } else {
            start + index
        }];
        match channel_mode {
            1 => [r, l],
            2 => [l, l],
            3 => [r, r],
            4 => [(l + r) * 0.5; 2],
            _ => [l, r],
        }
    }
    /// Bounded, deterministic offline source onset suggestions. Compare
    /// consecutive nonoverlapping window RMS, then locate a frame above the
    /// rise threshold within that window. No recording or render allocation.
    pub fn suggest_onsets(
        &self,
        window: usize,
        threshold: f64,
        min_gap: usize,
    ) -> Option<Vec<usize>> {
        if !(32..=2048).contains(&window)
            || !(0.001..=1.).contains(&threshold)
            || !(1..=MAX_SAMPLE_FRAMES).contains(&min_gap)
        {
            return None;
        }
        let mut result = Vec::with_capacity(32);
        let mut previous = 0.0_f64;
        for (block, frames) in self.frames.chunks(window).enumerate() {
            let rms = (frames
                .iter()
                .map(|[l, r]| {
                    let l = f64::from(*l);
                    let r = f64::from(*r);
                    (l * l + r * r) * 0.5
                })
                .sum::<f64>()
                / frames.len() as f64)
                .sqrt();
            if rms - previous >= threshold {
                let cut = previous + threshold;
                let offset = frames
                    .iter()
                    .position(|[l, r]| f64::from(l.abs().max(r.abs())) >= cut)
                    .unwrap_or(0);
                let frame = block * window + offset;
                if result.last().is_none_or(|last| frame - *last >= min_gap) {
                    result.push(frame);
                    if result.len() == 32 {
                        break;
                    }
                }
            }
            previous = rms;
        }
        Some(result)
    }
    /// Measure the selected transformed channels without altering source data.
    pub fn range_dc(&self, range: [usize; 2], mode: u32) -> Option<[f32; 2]> {
        let [start, end] = range;
        if mode > 4 || start >= end || end > self.frames.len() {
            return None;
        }
        let mut sum = [0.0_f64; 2];
        for i in 0..end - start {
            let x = self.transform_frame(start, end, i, false, mode);
            sum[0] += f64::from(x[0]);
            sum[1] += f64::from(x[1]);
        }
        Some(sum.map(|x| (x / (end - start) as f64) as f32))
    }
    /// Make a bounded, float-precision selected copy before playback-order edits.
    /// A single common attenuation prevents clipping without changing balance.
    pub fn dc_corrected(&self, range: [usize; 2], mode: u32) -> Option<(Self, [f32; 2], f32)> {
        let mean = self.range_dc(range, mode)?;
        let [start, end] = range;
        let mut frames: Vec<_> = (0..end - start)
            .map(|i| {
                let x = self.transform_frame(start, end, i, false, mode);
                [x[0] - mean[0], x[1] - mean[1]]
            })
            .collect();
        let peak = frames.iter().flatten().fold(0.0_f32, |m, x| m.max(x.abs()));
        let scale = if peak > 1.0 { 1.0 / peak } else { 1.0 };
        if scale < 1.0 {
            for x in frames.iter_mut().flatten() {
                *x *= scale;
            }
        }
        Some((
            Self {
                rate: self.rate,
                frames: frames.into(),
            },
            mean,
            scale,
        ))
    }
    /// Overlap the tail with the head, then begin at the first unblended
    /// head frame. The resulting loop is shorter by exactly the overlap.
    /// Linear weights preserve constant signals and never overshoot either input.
    pub fn seam_copy(
        &self,
        range: [usize; 2],
        mode: u32,
        reverse: bool,
        overlap: usize,
    ) -> Option<Self> {
        let [start, end] = range;
        if mode > 4
            || start >= end
            || end > self.frames.len()
            || overlap == 0
            || overlap > (end - start) / 2
        {
            return None;
        }
        let n = end - start;
        let mut frames = Vec::with_capacity(n - overlap);
        for i in overlap..n - overlap {
            frames.push(self.transform_frame(start, end, i, reverse, mode));
        }
        for i in 0..overlap {
            let head = self.transform_frame(start, end, i, reverse, mode);
            let tail = self.transform_frame(start, end, n - overlap + i, reverse, mode);
            let t = if overlap == 1 {
                1.
            } else {
                i as f32 / (overlap - 1) as f32
            };
            frames.push([
                tail[0] * (1. - t) + head[0] * t,
                tail[1] * (1. - t) + head[1] * t,
            ]);
        }
        Some(Self {
            rate: self.rate,
            frames: frames.into(),
        })
    }
    /// Deterministic offline rate conversion, never in the render callback.
    /// Upsampling uses linear interpolation; reduction averages exact source
    /// frame overlap (a box low-pass, not a mastering-grade bandlimited filter).
    pub fn resample_copy(
        &self,
        range: [usize; 2],
        mode: u32,
        reverse: bool,
        target: u32,
    ) -> Option<Self> {
        let [start, end] = range;
        if mode > 4 || start >= end || end > self.frames.len() || !(8000..=192000).contains(&target)
        {
            return None;
        }
        let n = (end - start) as u64;
        let src = u64::from(self.rate);
        let dst = u64::from(target);
        let count = ((n * dst + src / 2) / src).max(1);
        if count > MAX_SAMPLE_FRAMES as u64 {
            return None;
        }
        let frame = |i: u64| self.transform_frame(start, end, i.min(n - 1) as usize, reverse, mode);
        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            let left = i * src;
            if dst >= src {
                let index = left / dst;
                let frac = (left % dst) as f64 / dst as f64;
                let a = frame(index);
                let b = frame(index + 1);
                out.push(std::array::from_fn(|c| {
                    (f64::from(a[c]) * (1. - frac) + f64::from(b[c]) * frac) as f32
                }));
            } else {
                let right = ((i + 1) * src).min(n * dst);
                let mut sum = [0.0_f64; 2];
                for j in left / dst..right.div_ceil(dst) {
                    let weight = right.min((j + 1) * dst) - left.max(j * dst);
                    let x = frame(j);
                    for c in 0..2 {
                        sum[c] += f64::from(x[c]) * weight as f64;
                    }
                }
                out.push(sum.map(|x| (x / (right - left) as f64) as f32));
            }
        }
        Some(Self {
            rate: target,
            frames: out.into(),
        })
    }
    pub fn range_peak_fades(
        &self,
        start: usize,
        end: usize,
        fade_in: usize,
        fade_out: usize,
    ) -> Option<f32> {
        self.range_peak_transform([start, end], [fade_in, fade_out], false)
    }
    pub fn range_peak_transform(
        &self,
        range: [usize; 2],
        fades: [usize; 2],
        reverse: bool,
    ) -> Option<f32> {
        self.range_peak_channels(range, fades, reverse, 0)
    }
    pub fn range_peak_channels(
        &self,
        range: [usize; 2],
        fades: [usize; 2],
        reverse: bool,
        mode: u32,
    ) -> Option<f32> {
        let [start, end] = range;
        let [fade_in, fade_out] = fades;
        if mode > 4 || !self.fade_valid(start, end, fade_in, fade_out) {
            return None;
        }
        Some((0..end - start).fold(0.0_f32, |peak, i| {
            let x = self.transform_frame(start, end, i, reverse, mode);
            peak.max(
                x[0].abs().max(x[1].abs()) * Self::fade_weight(i, end - start, fade_in, fade_out),
            )
        }))
    }
    pub fn range_bounds_fades(
        &self,
        range: [usize; 2],
        bin: [usize; 2],
        channel: usize,
        fades: [usize; 2],
    ) -> Option<[f32; 2]> {
        self.range_bounds_transform(range, bin, channel, fades, false)
    }
    pub fn range_bounds_transform(
        &self,
        range: [usize; 2],
        bin: [usize; 2],
        channel: usize,
        fades: [usize; 2],
        reverse: bool,
    ) -> Option<[f32; 2]> {
        self.range_bounds_channels(range, bin, channel, fades, reverse, 0)
    }
    pub fn range_bounds_channels(
        &self,
        range: [usize; 2],
        bin: [usize; 2],
        channel: usize,
        fades: [usize; 2],
        reverse: bool,
        mode: u32,
    ) -> Option<[f32; 2]> {
        let [start, end] = range;
        let [bin_start, bin_end] = bin;
        let [fade_in, fade_out] = fades;
        if mode > 4
            || !self.fade_valid(start, end, fade_in, fade_out)
            || channel >= 2
            || !(start <= bin_start && bin_start < bin_end && bin_end <= end)
        {
            return None;
        }
        Some((bin_start..bin_end).fold([1., -1.], |[lo, hi], i| {
            let x = self.transform_frame(start, end, i - start, reverse, mode)[channel]
                * Self::fade_weight(i - start, end - start, fade_in, fade_out);
            [lo.min(x), hi.max(x)]
        }))
    }
    /// Canonical stereo PCM16 at the original source rate; explicit edit only.
    /// Normalization uses a single shared gain to preserve stereo balance.
    pub fn edited_wav(&self, start: usize, end: usize, normalize: bool) -> Option<Vec<u8>> {
        self.edited_wav_fades(start, end, normalize, 0, 0)
    }
    pub fn edited_wav_fades(
        &self,
        start: usize,
        end: usize,
        normalize: bool,
        fade_in: usize,
        fade_out: usize,
    ) -> Option<Vec<u8>> {
        self.edited_wav_transform([start, end], normalize, [fade_in, fade_out], false)
    }
    pub fn edited_wav_transform(
        &self,
        range: [usize; 2],
        normalize: bool,
        fades: [usize; 2],
        reverse: bool,
    ) -> Option<Vec<u8>> {
        self.edited_wav_channels(range, normalize, fades, reverse, 0)
    }
    pub fn edited_wav_channels(
        &self,
        range: [usize; 2],
        normalize: bool,
        fades: [usize; 2],
        reverse: bool,
        mode: u32,
    ) -> Option<Vec<u8>> {
        self.edited_wav_precision(range, normalize, fades, reverse, mode, 16)
    }
    /// Explicit stereo PCM or normalized float32 export. Old calls retain PCM16.
    pub fn edited_wav_precision(
        &self,
        range: [usize; 2],
        normalize: bool,
        fades: [usize; 2],
        reverse: bool,
        mode: u32,
        bits: u16,
    ) -> Option<Vec<u8>> {
        if !matches!(bits, 16 | 24 | 32) {
            return None;
        }
        let [start, end] = range;
        let [fade_in, fade_out] = fades;
        let peak = f64::from(self.range_peak_channels(range, fades, reverse, mode)?);
        let gain = if normalize && peak > 0. {
            if bits == 16 {
                (32767.0 / 32768.0) / peak
            } else if bits == 24 {
                (8388607.0 / 8388608.0) / peak
            } else {
                1.0 / peak
            }
        } else {
            1.
        };
        let frames = &self.frames[start..end];
        let align = bits / 4;
        let bytes = (frames.len() * usize::from(align)) as u32;
        let header = if bits == 32 { 58 } else { 44 };
        if header + bytes as usize > MAX_WAV_BYTES {
            return None;
        }
        let mut out = Vec::with_capacity(header + bytes as usize);
        out.extend(b"RIFF");
        out.extend((header as u32 - 8 + bytes).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend((if bits == 32 { 18_u32 } else { 16_u32 }).to_le_bytes());
        out.extend((if bits == 32 { 3_u16 } else { 1_u16 }).to_le_bytes());
        out.extend(2_u16.to_le_bytes());
        out.extend(self.rate.to_le_bytes());
        out.extend((self.rate * u32::from(align)).to_le_bytes());
        out.extend(align.to_le_bytes());
        out.extend(bits.to_le_bytes());
        if bits == 32 {
            out.extend(0_u16.to_le_bytes());
            out.extend(b"fact");
            out.extend(4_u32.to_le_bytes());
            out.extend((frames.len() as u32).to_le_bytes());
        }
        out.extend(b"data");
        out.extend(bytes.to_le_bytes());
        for i in 0..frames.len() {
            let frame = self.transform_frame(start, end, i, reverse, mode);
            let fade = Self::fade_weight(i, frames.len(), fade_in, fade_out);
            for x in frame {
                if bits == 16 {
                    let pcm = (f64::from(x * fade) * gain * 32768.)
                        .round()
                        .clamp(-32768., 32767.) as i16;
                    out.extend(pcm.to_le_bytes());
                } else if bits == 24 {
                    let pcm = (f64::from(x * fade) * gain * 8388608.)
                        .round()
                        .clamp(-8388608., 8388607.) as i32;
                    out.extend(&pcm.to_le_bytes()[..3]);
                } else {
                    let value = (f64::from(x * fade) * gain).clamp(-1., 1.) as f32;
                    if !value.is_finite() {
                        return None;
                    }
                    out.extend(value.to_le_bytes());
                }
            }
        }
        Some(out)
    }
    pub(crate) fn frame(&self, index: usize) -> Option<[f32; 2]> {
        self.frames.get(index).copied()
    }
    pub fn frames(&self) -> usize {
        self.frames.len()
    }
    pub fn rate(&self) -> u32 {
        self.rate
    }
}

/// Graph-only, explicitly armed in-memory capture. No device, file, or network
/// access; storage is allocated at compilation, not during a render.
#[derive(Debug, Clone)]
pub(crate) struct GraphRecorder {
    frames: Box<[[f32; 2]]>,
    count: usize,
    limit: usize,
    active: bool,
}
impl GraphRecorder {
    fn capacity(rate: u32) -> usize {
        (rate as usize * 5).min(MAX_SAMPLE_FRAMES)
    }
    pub(crate) fn storage_bytes(rate: u32) -> usize {
        Self::capacity(rate) * std::mem::size_of::<[f32; 2]>()
    }
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            frames: vec![[0.; 2]; Self::capacity(rate)].into_boxed_slice(),
            count: 0,
            limit: 0,
            active: false,
        }
    }
    pub(crate) fn arm(&mut self, frames: usize) -> bool {
        if self.active || !(1..=self.frames.len()).contains(&frames) {
            return false;
        }
        self.clear();
        self.limit = frames;
        self.active = true;
        true
    }
    pub(crate) fn stop(&mut self) -> bool {
        let active = self.active;
        self.active = false;
        active
    }
    pub(crate) fn clear(&mut self) {
        self.active = false;
        self.frames[..self.count].fill([0.; 2]);
        self.count = 0;
        self.limit = 0;
    }
    pub(crate) fn count(&self) -> usize {
        if self.active { 0 } else { self.count }
    }
    pub(crate) fn frame(&self, i: usize) -> Option<[f32; 2]> {
        (i < self.count()).then(|| self.frames[i])
    }
    pub(crate) fn sample(&mut self, x: [f64; 2]) -> [f64; 2] {
        if self.active {
            self.frames[self.count] = x.map(|v| v.clamp(-16., 16.) as f32);
            self.count += 1;
            if self.count == self.limit {
                self.active = false;
            }
        }
        x
    }
}
#[cfg(test)]
mod recorder_tests {
    use super::*;
    #[test]
    fn explicit_arm_cap_stop_clear_and_clone_without_allocation() {
        let mut r = GraphRecorder::new(8000);
        assert_eq!(r.frames.len(), 40000);
        assert_eq!(r.sample([0.5, -0.5]), [0.5, -0.5]);
        assert_eq!(r.count(), 0);
        assert!(!r.arm(40001));
        assert!(!r.arm(0));
        assert!(r.arm(3));
        assert!(!r.arm(2));
        assert_eq!(r.frame(0), None);
        let mut clone = r.clone();
        assert_eq!(clone.frames.len(), 40000);
        for i in 0..3 {
            let x = [f64::from(i) * 0.25, -0.5];
            assert_eq!(r.sample(x), clone.sample(x));
        }
        assert_eq!(r.count(), 3);
        assert_eq!(r.frame(1), Some([0.25, -0.5]));
        r.sample([1., 1.]);
        assert_eq!(r.frame(2), Some([0.5, -0.5]));
        assert_eq!(r.frame(3), None);
        assert!(!r.stop());
        assert!(r.arm(10));
        r.sample([0.125, 0.25]);
        assert!(r.stop());
        assert_eq!(r.count(), 1);
        r.clear();
        assert_eq!(r.frame(0), None);
        assert_eq!(r.frames[0], [0.; 2]);
        assert_eq!(GraphRecorder::new(384000).frames.len(), MAX_SAMPLE_FRAMES);
    }
}
#[derive(Debug, Clone)]
struct LoopSettings {
    enabled: bool,
    a: f64,
    b: f64,
    fade: f64,
    reverse: bool,
    retrigger: u8,
}
impl Default for LoopSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            a: 0.,
            b: 1.,
            fade: 0.,
            reverse: false,
            retrigger: 0,
        }
    }
}
/// Shape-preserving cubic Hermite interpolation, with harmonic mean slopes.
/// A zero or sign-changing slope becomes zero, preventing overshoot.
fn cubic_sample(p: [f32; 2], a: [f32; 2], b: [f32; 2], q: [f32; 2], t: f64) -> [f64; 2] {
    let slope = |a: f64, b: f64| if a * b > 0. { 2. * a * b / (a + b) } else { 0. };
    let t2 = t * t;
    let t3 = t2 * t;
    std::array::from_fn(|c| {
        let [p, a, b, q] = [p[c], a[c], b[c], q[c]].map(f64::from);
        let m = slope(a - p, b - a);
        let n = slope(b - a, q - b);
        ((2. * t3 - 3. * t2 + 1.) * a
            + (t3 - 2. * t2 + t) * m
            + (-2. * t3 + 3. * t2) * b
            + (t3 - t2) * n)
            .clamp(a.min(b), a.max(b))
    })
}
#[derive(Debug, Clone, Default)]
pub(crate) struct Player {
    buffer: Option<SampleBuffer>,
    position: u64,
    active: bool,
    held: bool,
    started: bool,
    settings: LoopSettings,
    start: usize,
    end: usize,
    overlap: usize,
    cubic: bool,
    pitch: f64,
    advance: u64,
    ping_pong: bool,
    gated_release: bool,
    release_ms: f64,
    release_total: u64,
    release_left: u64,
}
impl Player {
    pub(crate) fn load(&mut self, buffer: SampleBuffer) {
        self.buffer = Some(buffer);
        self.update_advance();
        self.reset_voice();
        self.update_region();
    }
    fn update_advance(&mut self) {
        self.advance = self.buffer.as_ref().map_or(0, |b| {
            (f64::from(b.rate) * PITCH_UNITS as f64 * (self.pitch / 12.).exp2())
                .round()
                .max(1.) as u64
        });
    }
    fn reset_voice(&mut self) {
        self.position = 0;
        self.active = false;
        self.held = false;
        self.started = false;
        self.release_total = 0;
        self.release_left = 0;
    }
    fn update_region(&mut self) {
        let n = self.frames();
        if n == 0 {
            self.start = 0;
            self.end = 0;
            self.overlap = 0;
            return;
        }
        if self.settings.enabled {
            // A/B markers are sorted, so crossing them never creates an invalid
            // patch. Coincident markers select one source frame.
            self.start =
                ((self.settings.a.min(self.settings.b) * n as f64).floor() as usize).min(n - 1);
            self.end = ((self.settings.a.max(self.settings.b) * n as f64).ceil() as usize)
                .clamp(self.start + 1, n);
            self.overlap = if self.ping_pong {
                0
            } else {
                ((self.end - self.start) as f64 * self.settings.fade).floor() as usize
            };
        } else {
            self.start = 0;
            self.end = n;
            self.overlap = 0;
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            584 if value == 0. || value == 1. => self.gated_release = value == 1.,
            585 if (0.0..=2000.).contains(&value) => self.release_ms = value,
            583 if value == 0. || value == 1. => self.ping_pong = value == 1.,
            582 if (-24.0..=24.0).contains(&value) => {
                self.pitch = value;
                self.update_advance();
            }
            580 if value == 0. || value == 1. => self.cubic = value == 1.,
            194 if value == 0. || value == 1. => self.settings.enabled = value == 1.,
            195 if (0.0..=1.0).contains(&value) => self.settings.a = value,
            196 if (0.0..=1.0).contains(&value) => self.settings.b = value,
            197 if (0.0..=0.25).contains(&value) => self.settings.fade = value,
            198 if value == 0. || value == 1. => self.settings.reverse = value == 1.,
            199 if (0.0..=2.0).contains(&value) && value.fract() == 0. => {
                self.settings.retrigger = value as u8
            }
            _ => return false,
        }
        self.reset_voice();
        self.update_region();
        true
    }
    pub(crate) fn frames(&self) -> usize {
        self.buffer.as_ref().map_or(0, SampleBuffer::frames)
    }
    fn read_region(&self, buffer: &SampleBuffer, position: u64, den: u64) -> [f64; 2] {
        let index = (position / den) as usize;
        let f = (position % den) as f64 / den as f64;
        let source = |i| {
            if self.settings.reverse {
                self.end - 1 - i
            } else {
                self.start + i
            }
        };
        let a = buffer.frames[source(index)];
        let b = if index + 1 < self.end - self.start {
            buffer.frames[source(index + 1)]
        } else if self.settings.enabled && self.overlap == 0 && !self.ping_pong {
            buffer.frames[source(0)]
        } else if self.settings.enabled {
            a
        } else {
            [0.; 2]
        };
        if self.cubic && f != 0. {
            let len = (self.end - self.start) as i64;
            let read = |i: i64| {
                if self.settings.enabled && self.ping_pong {
                    if len == 1 {
                        buffer.frames[source(0)]
                    } else {
                        let span = len - 1;
                        let period = span * 2;
                        let pos = i.rem_euclid(period);
                        buffer.frames[source(pos.min(period - pos) as usize)]
                    }
                } else if self.settings.enabled && self.overlap == 0 {
                    buffer.frames[source(i.rem_euclid(len) as usize)]
                } else if i < 0 {
                    buffer.frames[source(0)]
                } else if i < len {
                    buffer.frames[source(i as usize)]
                } else if self.settings.enabled {
                    buffer.frames[source((len - 1) as usize)]
                } else {
                    [0.; 2]
                }
            };
            cubic_sample(read(index as i64 - 1), a, b, read(index as i64 + 2), f)
        } else {
            [0, 1].map(|c| f64::from(a[c]) + (f64::from(b[c]) - f64::from(a[c])) * f)
        }
    }
    fn apply_release(&mut self, value: [f64; 2]) -> [f64; 2] {
        if self.release_left == 0 {
            return value;
        }
        self.release_left -= 1;
        let gain = self.release_left as f64 / self.release_total as f64;
        if self.release_left == 0 {
            self.active = false;
            self.release_total = 0;
        }
        value.map(|x| x * gain)
    }
    pub(crate) fn sample(&mut self, gate: f64, connected: bool, rate: u32) -> [f64; 2] {
        let Some(buffer) = self.buffer.as_ref() else {
            return [0.0; 2];
        };
        let den = u64::from(rate) * PITCH_UNITS;
        let length = (self.end - self.start) as u64 * den;
        let overlap = self.overlap as u64 * den;
        if !self.settings.enabled && self.position >= length {
            self.active = false;
        }
        let high = gate.is_finite() && gate >= 0.5;
        if (connected && high && !self.held) || (!connected && !self.started) {
            match (self.settings.retrigger, self.active) {
                (1, true) => {}
                (2, true) => self.active = false,
                _ => {
                    self.active = true;
                    self.position = 0;
                    self.started = true;
                    self.release_left = 0;
                    self.release_total = 0;
                }
            }
        }
        if connected
            && self.gated_release
            && self.held
            && !high
            && self.active
            && self.release_left == 0
        {
            self.release_total = (self.release_ms * f64::from(rate) / 1000.).round() as u64;
            self.release_left = self.release_total;
            if self.release_total == 0 {
                self.active = false;
            }
        }
        self.held = high;
        if !self.active {
            return [0.; 2];
        }
        if self.settings.enabled && self.ping_pong {
            let span = length - den;
            if span == 0 {
                let value = self.read_region(buffer, 0, den);
                return self.apply_release(value);
            }
            let period = span * 2;
            self.position %= period;
            let reflected = self.position.min(period - self.position);
            let value = self.read_region(buffer, reflected, den);
            self.position += self.advance;
            return self.apply_release(value);
        }
        if self.position >= length {
            self.position = overlap + (self.position - length) % (length - overlap);
        }
        let mut value = self.read_region(buffer, self.position, den);
        if overlap > 0 && self.position >= length - overlap {
            let head = self.position - (length - overlap);
            let f = head as f64 / overlap as f64;
            let next = self.read_region(buffer, head, den);
            value = [0, 1].map(|c| value[c] * (1. - f) + next[c] * f);
        }
        self.position += self.advance;
        self.apply_release(value)
    }
}

const MAX_SAMPLE_VOICES: usize = 16;
const PITCH_UNITS: u64 = 65536;
#[derive(Debug, Clone, Copy, Default)]
struct SampleVoice {
    active: bool,
    position: u64,
    born: u64,
    start: usize,
    end: usize,
    advance: u64,
    age: u64,
    velocity: f64,
    pan_gains: [f64; 2],
}
/// One immutable shared source, a fixed voice pool, deterministic oldest-voice stealing.
#[derive(Debug, Clone)]
pub(crate) struct PolySample {
    buffer: Option<SampleBuffer>,
    voices: [SampleVoice; MAX_SAMPLE_VOICES],
    limit: usize,
    epoch: u64,
    held: bool,
    started: bool,
    rate: f64,
    level: crate::ramp::Ramp,
    slices: usize,
    pitch: f64,
    slice_bias: f64,
    cubic: bool,
    attack_frames: u64,
    release_frames: u64,
    velocity_curve: f64,
    center_pan: f64,
    spread: f64,
}
impl PolySample {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            buffer: None,
            voices: [SampleVoice::default(); MAX_SAMPLE_VOICES],
            limit: 4,
            epoch: 0,
            held: false,
            started: false,
            rate: f64::from(rate),
            level: crate::ramp::Ramp::new(1.),
            slices: 1,
            pitch: 0.,
            slice_bias: 0.,
            cubic: false,
            attack_frames: 0,
            release_frames: 0,
            velocity_curve: 1.,
            center_pan: 0.,
            spread: 0.,
        }
    }
    fn reset(&mut self) {
        self.voices.fill(SampleVoice::default());
        self.epoch = 0;
        self.held = false;
        self.started = false;
    }
    pub(crate) fn load(&mut self, buffer: SampleBuffer) {
        self.buffer = Some(buffer);
        self.reset();
    }
    pub(crate) fn frames(&self) -> usize {
        self.buffer.as_ref().map_or(0, SampleBuffer::frames)
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            595 if !live && (-1.0..=1.).contains(&value) => {
                self.center_pan = value;
                self.reset();
                true
            }
            596 if !live && (0.0..=1.).contains(&value) => {
                self.spread = value;
                self.reset();
                true
            }
            594 if !live && (0.25..=4.).contains(&value) => {
                self.velocity_curve = value;
                self.reset();
                true
            }
            592 | 593 if !live && (0.0..=2000.).contains(&value) => {
                let frames = (value * self.rate / 1000.).round() as u64;
                if id == 592 {
                    self.attack_frames = frames;
                } else {
                    self.release_frames = frames;
                }
                self.reset();
                true
            }
            581 if !live && (value == 0. || value == 1.) => {
                self.cubic = value == 1.;
                self.reset();
                true
            }
            200 if !live && (1.0..=16.0).contains(&value) && value.fract() == 0. => {
                self.limit = value as usize;
                self.reset();
                true
            }
            201 if (0.0..=1.0).contains(&value) => {
                if live {
                    self.level.target(value, self.rate);
                } else {
                    self.level.set_now(value);
                }
                true
            }
            202 if !live && (1.0..=64.0).contains(&value) && value.fract() == 0. => {
                self.slices = value as usize;
                true
            }
            203 if (-24.0..=24.0).contains(&value) => {
                self.pitch = value;
                true
            }
            204 if (0.0..=1.0).contains(&value) => {
                self.slice_bias = value;
                true
            }
            _ => false,
        }
    }
    #[cfg(test)]
    pub(crate) fn sample(&mut self, input: [f64; 3], connected: bool, rate: u32) -> [f64; 2] {
        self.sample_with_velocity(input, connected, rate, 1.)
    }
    pub(crate) fn sample_with_velocity(
        &mut self,
        [gate, pitch, slice]: [f64; 3],
        connected: bool,
        rate: u32,
        velocity: f64,
    ) -> [f64; 2] {
        let Some(buffer) = self.buffer.as_ref() else {
            return [0.; 2];
        };
        let den = u64::from(rate) * PITCH_UNITS;
        for voice in &mut self.voices[..self.limit] {
            if voice.position >= (voice.end - voice.start) as u64 * den {
                voice.active = false;
            }
        }
        let high = gate.is_finite() && gate >= 0.5;
        if (connected && high && !self.held) || (!connected && !self.started) {
            let index = self.voices[..self.limit]
                .iter()
                .position(|v| !v.active)
                .unwrap_or_else(|| {
                    self.voices[..self.limit]
                        .iter()
                        .enumerate()
                        .max_by_key(|(_, v)| self.epoch.wrapping_sub(v.born))
                        .map_or(0, |(i, _)| i)
                });
            let n = buffer.frames.len();
            let count = self.slices.min(n);
            let cv = if slice.is_finite() { slice } else { 0. };
            let selected = (((self.slice_bias + cv).clamp(0., 1.) * count as f64).floor() as usize)
                .min(count - 1);
            let start = selected * n / count;
            let end = (selected + 1) * n / count;
            let cv_pitch = if pitch.is_finite() {
                pitch.clamp(-4., 4.)
            } else {
                0.
            };
            let octaves = (self.pitch / 12. + cv_pitch).clamp(-4., 4.);
            let advance = (f64::from(buffer.rate) * PITCH_UNITS as f64 * octaves.exp2())
                .round()
                .max(1.) as u64;
            // Stable slot positions are symmetric; oldest steals reuse a slot.
            // Stereo balance attenuates the far channel without cross-mixing.
            let slot = if self.limit > 1 {
                2. * index as f64 / (self.limit - 1) as f64 - 1.
            } else {
                0.
            };
            let pan = (self.center_pan + self.spread * slot).clamp(-1., 1.);
            let pan_gains = [(1. - pan.max(0.)).sqrt(), (1. + pan.min(0.)).sqrt()];
            self.voices[index] = SampleVoice {
                active: true,
                position: 0,
                born: self.epoch,
                start,
                end,
                advance,
                age: 0,
                pan_gains,
                velocity: if velocity.is_finite() {
                    velocity.clamp(0., 1.).powf(self.velocity_curve)
                } else {
                    0.
                },
            };
            self.epoch = self.epoch.wrapping_add(1);
            self.started = true;
        }
        self.held = high;
        let mut sum = [0.; 2];
        for voice in &mut self.voices[..self.limit] {
            if !voice.active {
                continue;
            }
            let index = voice.start + (voice.position / den) as usize;
            let fraction = (voice.position % den) as f64 / den as f64;
            let a = buffer.frames[index];
            let b = if index + 1 < voice.end {
                buffer.frames[index + 1]
            } else {
                [0.; 2]
            };
            let value = if self.cubic && fraction != 0. {
                let p = buffer.frames[index.saturating_sub(1).max(voice.start)];
                let q = if index + 2 < voice.end {
                    buffer.frames[index + 2]
                } else {
                    [0.; 2]
                };
                cubic_sample(p, a, b, q, fraction)
            } else {
                std::array::from_fn(|c| {
                    f64::from(a[c]) + (f64::from(b[c]) - f64::from(a[c])) * fraction
                })
            };
            let mut envelope = 1.0_f64;
            if self.attack_frames > 0 && voice.age < self.attack_frames {
                envelope = voice.age as f64 / self.attack_frames as f64;
            }
            if self.release_frames > 0 {
                let remaining = (voice.end - voice.start) as u64 * den - voice.position;
                let frames_after = remaining.div_ceil(voice.advance).saturating_sub(1);
                if frames_after < self.release_frames {
                    envelope = envelope.min(frames_after as f64 / self.release_frames as f64);
                }
            }
            for c in 0..2 {
                sum[c] += value[c] * envelope * voice.velocity * voice.pan_gains[c];
            }
            voice.age += 1;
            voice.position += voice.advance;
        }
        let gain = self.level.tick() / self.limit as f64;
        sum.map(|x| x * gain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wave(channels: u16, rate: u32, samples: &[i16]) -> Vec<u8> {
        let mut out = Vec::new();
        let data_size = (samples.len() * 2) as u32;
        out.extend(b"RIFF");
        out.extend((36 + data_size).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * u32::from(channels) * 2).to_le_bytes());
        out.extend((channels * 2).to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(b"data");
        out.extend(data_size.to_le_bytes());
        for v in samples {
            out.extend(v.to_le_bytes());
        }
        out
    }
    #[test]
    fn non_destructive_trim_bounds_normalization_and_silence() {
        let source = SampleBuffer::from_wav(&wave(
            2,
            44100,
            &[100, -100, 8192, -4096, -16384, 8192, 0, 0],
        ))
        .unwrap();
        assert_eq!(source.range_peak(1, 3), Some(0.5));
        assert_eq!(source.range_bounds(1, 3, 0), Some([-0.5, 0.25]));
        assert_eq!(source.range_bounds(1, 3, 1), Some([-0.125, 0.25]));
        assert_eq!(source.range_bounds(0, 4, 2), None);
        assert_eq!(source.range_peak(2, 2), None);
        assert!(source.edited_wav(0, 5, false).is_none());
        let edited = SampleBuffer::from_wav(&source.edited_wav(1, 3, false).unwrap()).unwrap();
        assert_eq!(edited.frames.as_ref(), &source.frames[1..3]);
        assert_eq!(edited.rate(), 44100);
        let normalized = SampleBuffer::from_wav(&source.edited_wav(1, 3, true).unwrap()).unwrap();
        assert_eq!(normalized.frames(), 2);
        assert_eq!(normalized.frames[1][0], -32767. / 32768.);
        assert!((normalized.frames[1][1] - 0.5).abs() < 1. / 32768.);
        let silent = SampleBuffer::from_wav(&source.edited_wav(3, 4, true).unwrap()).unwrap();
        assert_eq!(silent.frames[0], [0.; 2]);
        assert_eq!(source.frames(), 4);
    }
    #[test]
    fn polyphonic_sampler_overlaps_voices_and_steals_oldest_at_limit() {
        let data = wave(1, 8000, &[8192, 16384, 24576, 16384, 8192, 0, 0, 0]);
        let mut p = PolySample::new(8000);
        assert!(p.control(200, 2., false));
        p.load(SampleBuffer::from_wav(&data).unwrap());
        assert_eq!(p.frames(), 8);
        for (gate, expected) in [
            (0., 0.),
            (1., 0.125),
            (0., 0.25),
            (1., 0.5),
            (0., 0.5),
            (1., 0.5),
            (0., 0.5),
        ] {
            assert_eq!(p.sample([gate, 0., 0.], true, 8000), [expected; 2]);
        }
        assert_eq!(p.voices[..2].iter().filter(|v| v.active).count(), 2);
        assert_eq!(p.voices[0].born, 2);
        assert_eq!(p.voices[1].born, 1);
        assert!(!p.control(200, 17., false));
        assert!(!p.control(200, 2., true));
        assert!(p.control(201, 0., true));
        for _ in 0..40 {
            p.sample([1., 0., 0.], true, 8000);
        }
        assert_eq!(p.sample([1., 0., 0.], true, 8000), [0.; 2]);
        assert!(p.control(200, 1., false));
        assert!(p.control(201, 1., false));
        p.load(SampleBuffer::from_wav(&data).unwrap());
        assert_eq!(p.sample([0.; 3], false, 16000), [0.25; 2]);
        assert_eq!(p.sample([0.; 3], false, 16000), [0.375; 2]);
    }
    #[test]
    fn slice_selection_and_pitch_are_latched_per_trigger_and_never_read_adjacent_slice() {
        let mut p = PolySample::new(8000);
        assert!(p.control(200, 1., false));
        assert!(p.control(202, 2., false));
        let data = wave(1, 8000, &[0, 4096, 8192, 12288, 16384, 20480, 24576, 28672]);
        p.load(SampleBuffer::from_wav(&data).unwrap());
        assert_eq!(p.sample([1., 1., 0.75], true, 8000), [0.5; 2]);
        assert_eq!(p.sample([1., -1., 0.], true, 8000), [0.75; 2]);
        assert_eq!(p.sample([0., 0., 0.], true, 8000), [0.; 2]);
        assert_eq!(p.sample([1., 0., 0.], true, 16000), [0.; 2]);
        for expected in [0.0625, 0.125, 0.1875, 0.25, 0.3125, 0.375, 0.1875, 0.] {
            assert_eq!(p.sample([1., 4., 1.], true, 16000), [expected; 2]);
        }
        assert!(p.control(203, 12., true));
        assert!(p.control(204, 1., true));
        p.sample([0.; 3], true, 8000);
        assert_eq!(p.sample([1., 0., 0.], true, 8000), [0.5; 2]);
        assert_eq!(p.sample([1., 0., 0.], true, 8000), [0.75; 2]);
        assert!(!p.control(202, 65., false));
        assert!(!p.control(202, 2.5, false));
    }
    #[test]
    fn strict_pcm_decode_and_bounded_chunks() {
        let data = wave(2, 48000, &[16384, -16384, 0, 32767]);
        let sample = SampleBuffer::from_wav(&data).unwrap();
        assert_eq!(sample.frames(), 2);
        assert_eq!(sample.rate(), 48000);
        assert_eq!(sample.frames[0], [0.5, -0.5]);
        for n in 0..data.len() {
            assert!(SampleBuffer::from_wav(&data[..n]).is_err());
        }
        assert!(SampleBuffer::from_wav(&wave(0, 48000, &[])).is_err());
        assert!(SampleBuffer::from_wav(&wave(1, 7999, &[1])).is_err());
        assert!(SampleBuffer::from_wav(&wave(2, 48000, &[1])).is_err());
        assert!(SampleBuffer::from_wav(&wave(1, 48000, &[])).is_err());
        let mut corrupt = data.clone();
        corrupt[20] = 3;
        assert!(SampleBuffer::from_wav(&corrupt).is_err());
        assert!(SampleBuffer::from_wav(&wave(1, 48000, &vec![0; MAX_SAMPLE_FRAMES + 1])).is_err());
    }
    #[test]
    fn loop_markers_crossfade_and_resampling_have_exact_boundaries() {
        let buffer = SampleBuffer::from_wav(&wave(1, 8000, &[0, 8192, 16384, 24576])).unwrap();
        let mut p = Player::default();
        for (id, value) in [(194, 1.), (195, 0.75), (196, 0.25)] {
            assert!(p.control(id, value));
        }
        p.load(buffer);
        for expected in [0.25, 0.375, 0.5, 0.375, 0.25, 0.375, 0.5, 0.375] {
            assert_eq!(p.sample(0., false, 16000), [expected; 2]);
        }
        assert!(p.control(195, 0.5));
        assert!(p.control(196, 0.5));
        for _ in 0..10 {
            assert_eq!(p.sample(0., false, 8000), [0.5; 2]);
        }
        let buffer =
            SampleBuffer::from_wav(&wave(1, 8000, &[0, 0, 0, 0, 0, 16384, 16384, 16384])).unwrap();
        assert!(p.control(195, 0.));
        assert!(p.control(196, 1.));
        assert!(p.control(197, 0.25));
        p.load(buffer);
        assert!(!p.control(197, 0.26));
        for expected in [
            0., 0., 0., 0., 0., 0.5, 0.5, 0.25, 0., 0., 0., 0.5, 0.5, 0.25, 0.,
        ] {
            assert_eq!(p.sample(0., false, 8000), [expected; 2]);
        }
    }
    #[test]
    fn reverse_interpolation_loop_and_explicit_retrigger_policies() {
        let buffer = SampleBuffer::from_wav(&wave(1, 8000, &[0, 8192, 16384, 24576])).unwrap();
        let mut p = Player::default();
        assert!(p.control(198, 1.));
        p.load(buffer.clone());
        for expected in [0.75, 0.625, 0.5, 0.375, 0.25, 0.125, 0., 0., 0.] {
            assert_eq!(p.sample(0., false, 16000), [expected; 2]);
        }
        assert!(p.control(194, 1.));
        assert!(p.control(195, 0.25));
        assert!(p.control(196, 0.75));
        for expected in [0.5, 0.25, 0.5, 0.25] {
            assert_eq!(p.sample(0., false, 8000), [expected; 2]);
        }
        assert!(p.control(194, 0.));
        assert!(p.control(199, 1.));
        p.load(buffer.clone());
        for (gate, expected) in [(1., 0.75), (0., 0.5), (1., 0.25), (0., 0.), (1., 0.75)] {
            assert_eq!(p.sample(gate, true, 8000), [expected; 2]);
        }
        assert!(p.control(199, 2.));
        p.load(buffer);
        for (gate, expected) in [
            (1., 0.75),
            (0., 0.5),
            (1., 0.),
            (1., 0.),
            (0., 0.),
            (1., 0.75),
        ] {
            assert_eq!(p.sample(gate, true, 8000), [expected; 2]);
        }
        assert!(!p.control(199, 1.5));
        assert!(!p.control(198, 0.1));
    }
    #[test]
    fn mono_interpolation_one_shot_and_edge_retrigger() {
        let buffer = SampleBuffer::from_wav(&wave(1, 24000, &[16384, 0, -16384])).unwrap();
        let mut p = Player::default();
        p.load(buffer.clone());
        let expected = [0.5, 0.25, 0.0, -0.25, -0.5, -0.25, 0.0, 0.0];
        for v in expected {
            assert_eq!(p.sample(0.0, false, 48000), [v; 2]);
        }
        p.load(buffer);
        assert_eq!(p.sample(0.0, true, 48000), [0.0; 2]);
        assert_eq!(p.sample(1.0, true, 48000), [0.5; 2]);
        assert_eq!(p.sample(1.0, true, 48000), [0.25; 2]);
        assert_eq!(p.sample(0.0, true, 48000), [0.0; 2]);
        assert_eq!(p.sample(1.0, true, 48000), [0.5; 2]);
    }
}

#[cfg(test)]
mod pcm24_tests {
    use super::*;
    fn wave24(channels: u16, rate: u32, samples: &[i32]) -> Vec<u8> {
        let size = (samples.len() * 3) as u32;
        let stride = channels * 3;
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((36 + size + size % 2).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * u32::from(stride)).to_le_bytes());
        out.extend(stride.to_le_bytes());
        out.extend(24u16.to_le_bytes());
        out.extend(b"data");
        out.extend(size.to_le_bytes());
        for v in samples {
            out.extend(&v.to_le_bytes()[..3]);
        }
        if !size.is_multiple_of(2) {
            out.push(0);
        }
        out
    }
    #[test]
    fn pcm24_signed_extrema_precision_mono_padding_and_validated_stride() {
        let data = wave24(1, 48000, &[-8388608, 1, 8388607]);
        let b = SampleBuffer::from_wav(&data).unwrap();
        assert_eq!(b.frames(), 3);
        assert_eq!(b.rate(), 48000);
        for (i, v) in [-1., 1. / 8388608., 8388607. / 8388608.]
            .into_iter()
            .enumerate()
        {
            assert_eq!(b.frame(i), Some([v, v]));
        }
        assert_eq!(b.range_bounds(0, 3, 0), Some([-1., 8388607. / 8388608.]));
        let stereo = wave24(2, 44100, &[-1, 1, -4194304, 4194304]);
        let s = SampleBuffer::from_wav(&stereo).unwrap();
        assert_eq!(s.frame(0), Some([-1. / 8388608., 1. / 8388608.]));
        assert_eq!(s.frame(1), Some([-0.5, 0.5]));
        let edit = s.edited_wav(0, 2, false).unwrap();
        assert_eq!(u16_at(&edit, 34), Some(16));
        assert_eq!(
            SampleBuffer::from_wav(&edit).unwrap().frame(1),
            Some([-0.5, 0.5])
        );
        for n in 0..data.len() {
            assert!(SampleBuffer::from_wav(&data[..n]).is_err());
        }
        let mut unpadded = data[..data.len() - 1].to_vec();
        let len = (unpadded.len() - 8) as u32;
        unpadded[4..8].copy_from_slice(&len.to_le_bytes());
        assert_eq!(
            SampleBuffer::from_wav(&unpadded).unwrap_err(),
            WaveError::Format
        );
        let mut wrong = data.clone();
        wrong[32] = 2;
        assert_eq!(
            SampleBuffer::from_wav(&wrong).unwrap_err(),
            WaveError::Format
        );
        let mut wrong = stereo.clone();
        wrong[28] ^= 1;
        assert_eq!(
            SampleBuffer::from_wav(&wrong).unwrap_err(),
            WaveError::Format
        );
        assert_eq!(
            SampleBuffer::from_wav(&wave24(2, 48000, &[1])).unwrap_err(),
            WaveError::Format
        );
        assert_eq!(
            SampleBuffer::from_wav(&wave24(1, 48000, &vec![0; MAX_SAMPLE_FRAMES + 1])).unwrap_err(),
            WaveError::Size
        );
    }
}

#[cfg(test)]
mod pcm32_tests {
    use super::*;
    fn wave32(channels: u16, rate: u32, samples: &[i32]) -> Vec<u8> {
        let size = (samples.len() * 4) as u32;
        let stride = channels * 4;
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((36 + size).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * u32::from(stride)).to_le_bytes());
        out.extend(stride.to_le_bytes());
        out.extend(32u16.to_le_bytes());
        out.extend(b"data");
        out.extend(size.to_le_bytes());
        for v in samples {
            out.extend(v.to_le_bytes());
        }
        out
    }
    #[test]
    fn signed_pcm32_normalizes_small_values_and_extrema_with_f32_rounding() {
        let data = wave32(
            2,
            48000,
            &[i32::MIN, i32::MAX, -1, 1, -1073741824, 1073741824],
        );
        let b = SampleBuffer::from_wav(&data).unwrap();
        assert_eq!(b.frames(), 3);
        assert_eq!(b.frame(0), Some([-1., 1.]));
        assert_eq!(b.frame(1), Some([-1. / 2147483648., 1. / 2147483648.]));
        assert_eq!(b.frame(2), Some([-0.5, 0.5]));
        let mono = SampleBuffer::from_wav(&wave32(1, 192000, &[i32::MIN, 1])).unwrap();
        assert_eq!(mono.frame(0), Some([-1., -1.]));
        assert_eq!(mono.frame(1), Some([1. / 2147483648.; 2]));
        let mut bad = data.clone();
        bad[32] = 4;
        assert_eq!(SampleBuffer::from_wav(&bad).unwrap_err(), WaveError::Format);
        let mut wrong = data.clone();
        wrong[28] ^= 1;
        assert_eq!(
            SampleBuffer::from_wav(&wrong).unwrap_err(),
            WaveError::Format
        );
        assert_eq!(
            SampleBuffer::from_wav(&wave32(2, 48000, &[1])).unwrap_err(),
            WaveError::Format
        );
        assert_eq!(
            SampleBuffer::from_wav(&wave32(2, 48000, &vec![0; MAX_SAMPLE_FRAMES * 2])).unwrap_err(),
            WaveError::Size
        );
    }
}

#[cfg(test)]
mod pcm8_tests {
    use super::*;
    fn wave8(channels: u16, rate: u32, samples: &[u8]) -> Vec<u8> {
        let size = samples.len() as u32;
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((36 + size + size % 2).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * u32::from(channels)).to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(8u16.to_le_bytes());
        out.extend(b"data");
        out.extend(size.to_le_bytes());
        out.extend(samples);
        if !size.is_multiple_of(2) {
            out.push(0);
        }
        out
    }
    #[test]
    fn unsigned_pcm8_exact_midpoint_mono_stereo_and_padding() {
        let data = wave8(1, 8000, &[0, 127, 128, 129, 255]);
        let b = SampleBuffer::from_wav(&data).unwrap();
        assert_eq!(b.frames(), 5);
        for (i, v) in [-1., -1. / 128., 0., 1. / 128., 127. / 128.]
            .into_iter()
            .enumerate()
        {
            assert_eq!(b.frame(i), Some([v, v]));
        }
        let stereo =
            SampleBuffer::from_wav(&wave8(2, 48000, &[0, 255, 128, 128, 64, 192])).unwrap();
        assert_eq!(stereo.frame(0), Some([-1., 127. / 128.]));
        assert_eq!(stereo.frame(1), Some([0., 0.]));
        assert_eq!(stereo.frame(2), Some([-0.5, 0.5]));
        let mut no_pad = data[..data.len() - 1].to_vec();
        let size = (no_pad.len() - 8) as u32;
        no_pad[4..8].copy_from_slice(&size.to_le_bytes());
        assert_eq!(
            SampleBuffer::from_wav(&no_pad).unwrap_err(),
            WaveError::Format
        );
        let mut bad = data.clone();
        bad[32] = 2;
        assert_eq!(SampleBuffer::from_wav(&bad).unwrap_err(), WaveError::Format);
        assert_eq!(
            SampleBuffer::from_wav(&wave8(2, 48000, &[128])).unwrap_err(),
            WaveError::Format
        );
        assert_eq!(
            SampleBuffer::from_wav(&wave8(1, 8000, &[])).unwrap_err(),
            WaveError::Empty
        );
    }
}

#[cfg(test)]
mod float32_wav_tests {
    use super::*;
    fn float_wave(
        channels: u16,
        rate: u32,
        values: &[f32],
        extended: bool,
        fact: Option<u32>,
    ) -> Vec<u8> {
        let size = (values.len() * 4) as u32;
        let stride = channels * 4;
        let fmt = if extended { 18u32 } else { 16 };
        let fact_bytes = if fact.is_some() { 12 } else { 0 };
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((20 + fmt + fact_bytes + size).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(fmt.to_le_bytes());
        out.extend(3u16.to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * u32::from(stride)).to_le_bytes());
        out.extend(stride.to_le_bytes());
        out.extend(32u16.to_le_bytes());
        if extended {
            out.extend(0u16.to_le_bytes());
        }
        if let Some(frames) = fact {
            out.extend(b"fact");
            out.extend(4u32.to_le_bytes());
            out.extend(frames.to_le_bytes());
        }
        out.extend(b"data");
        out.extend(size.to_le_bytes());
        for v in values {
            out.extend(v.to_le_bytes());
        }
        out
    }
    #[test]
    fn finite_normalized_float32_formats_and_atomic_invalid_rejection() {
        for extended in [false, true] {
            let data = float_wave(
                2,
                48000,
                &[-1., 1., -0., 0.125, -0.33333334, 0.0000001],
                extended,
                Some(3),
            );
            let s = SampleBuffer::from_wav(&data).unwrap();
            assert_eq!(s.frame(0), Some([-1., 1.]));
            assert_eq!(s.frame(1).unwrap()[0].to_bits(), (-0_f32).to_bits());
            assert_eq!(s.frame(2), Some([-0.33333334, 0.0000001]));
            for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.01, -1.01] {
                assert_eq!(
                    SampleBuffer::from_wav(&float_wave(1, 48000, &[0.25, bad], extended, None))
                        .unwrap_err(),
                    WaveError::Format
                );
            }
            assert_eq!(
                SampleBuffer::from_wav(&float_wave(1, 48000, &[0.25, 0.], extended, Some(3)))
                    .unwrap_err(),
                WaveError::Format
            );
            assert_eq!(
                SampleBuffer::from_wav(&float_wave(1, 48000, &[0.25], extended, None))
                    .unwrap()
                    .frame(0),
                Some([0.25, 0.25])
            );
        }
        let mut data = float_wave(1, 48000, &[0.25], true, None);
        data[36] = 1;
        assert_eq!(
            SampleBuffer::from_wav(&data).unwrap_err(),
            WaveError::Format
        );
    }
}

#[cfg(test)]
mod extensible_wav_tests {
    use super::*;
    fn wave_ext(channels: u16, bits: u16, subformat: u16, mask: u32, data: &[u8]) -> Vec<u8> {
        let size = data.len() as u32;
        let stride = channels * (bits / 8);
        let rate = 48000u32;
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((60 + size + size % 2).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(40u32.to_le_bytes());
        out.extend(0xfffeu16.to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * u32::from(stride)).to_le_bytes());
        out.extend(stride.to_le_bytes());
        out.extend(bits.to_le_bytes());
        out.extend(22u16.to_le_bytes());
        out.extend(bits.to_le_bytes());
        out.extend(mask.to_le_bytes());
        out.extend(subformat.to_le_bytes());
        out.extend([0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]);
        out.extend(b"data");
        out.extend(size.to_le_bytes());
        out.extend(data);
        if !size.is_multiple_of(2) {
            out.push(0);
        }
        out
    }
    #[test]
    fn extensible_supported_subformats_exact_guid_mask_and_precision() {
        for mask in [0, 1, 4] {
            let data = wave_ext(1, 24, 1, mask, &[0, 0, 128]);
            let s = SampleBuffer::from_wav(&data).unwrap();
            assert_eq!(s.frame(0), Some([-1., -1.]));
        }
        let mut values = Vec::new();
        values.extend(0.25f32.to_le_bytes());
        values.extend((-0.5f32).to_le_bytes());
        for mask in [0, 3] {
            let data = wave_ext(2, 32, 3, mask, &values);
            assert_eq!(
                SampleBuffer::from_wav(&data).unwrap().frame(0),
                Some([0.25, -0.5])
            );
        }
        let data = wave_ext(2, 32, 3, 3, &values);
        for offset in [36usize, 38, 40, 44, 50, 59] {
            let mut bad = data.clone();
            bad[offset] ^= 1;
            assert_eq!(
                SampleBuffer::from_wav(&bad).unwrap_err(),
                WaveError::Format,
                "{offset}"
            );
        }
        assert_eq!(
            SampleBuffer::from_wav(&wave_ext(1, 24, 1, 3, &[0, 0, 0])).unwrap_err(),
            WaveError::Format
        );
        assert_eq!(
            SampleBuffer::from_wav(&wave_ext(2, 32, 3, 4, &values)).unwrap_err(),
            WaveError::Format
        );
        assert_eq!(
            SampleBuffer::from_wav(&wave_ext(2, 32, 6, 3, &values)).unwrap_err(),
            WaveError::Format
        );
    }
}

#[cfg(test)]
mod aiff_conversion_tests {
    use super::*;
    fn aiff(
        channels: u16,
        bits: u16,
        frames: u32,
        rate: u32,
        offset: usize,
        samples: &[u8],
    ) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend(b"AIFFCOMM");
        body.extend(18u32.to_be_bytes());
        body.extend(channels.to_be_bytes());
        body.extend(frames.to_be_bytes());
        body.extend(bits.to_be_bytes());
        let exponent = 31 - rate.leading_zeros();
        body.extend((16383 + exponent as u16).to_be_bytes());
        body.extend((u64::from(rate) << (63 - exponent)).to_be_bytes());
        let size = 8 + offset + samples.len();
        body.extend(b"SSND");
        body.extend((size as u32).to_be_bytes());
        body.extend((offset as u32).to_be_bytes());
        body.extend(0u32.to_be_bytes());
        body.resize(body.len() + offset, 0);
        body.extend(samples);
        if !size.is_multiple_of(2) {
            body.push(0);
        }
        let mut out = Vec::new();
        out.extend(b"FORM");
        out.extend((body.len() as u32).to_be_bytes());
        out.extend(body);
        out
    }
    #[test]
    fn explicit_aiff_16_24_conversion_preserves_bytes_rate_channels_and_odd_padding() {
        let raw = aiff(1, 24, 3, 44100, 0, &[128, 0, 0, 0, 0, 1, 127, 255, 255]);
        let wav = aiff_to_wav(&raw).unwrap();
        assert_eq!(u16_at(&wav, 34), Some(24));
        assert_eq!(u16_at(&wav, 22), Some(1));
        assert_eq!(u32_at(&wav, 24), Some(44100));
        assert_eq!(&wav[44..], &[0, 0, 128, 1, 0, 0, 255, 255, 127, 0]);
        let s = SampleBuffer::from_wav(&wav).unwrap();
        assert_eq!(s.frame(0), Some([-1., -1.]));
        assert_eq!(s.frame(1), Some([1. / 8388608.; 2]));
        assert_eq!(s.frames(), 3);
        let raw = aiff(2, 16, 1, 48000, 3, &[0x40, 0, 0xc0, 0]);
        let wav = aiff_to_wav(&raw).unwrap();
        assert_eq!(&wav[44..], &[0, 0x40, 0, 0xc0]);
        assert_eq!(
            SampleBuffer::from_wav(&wav).unwrap().frame(0),
            Some([0.5, -0.5])
        );
        for n in 0..raw.len() {
            assert!(aiff_to_wav(&raw[..n]).is_err());
        }
        let mut bad = raw.clone();
        bad[28] ^= 0x80;
        assert_eq!(aiff_to_wav(&bad), Err(WaveError::Rate));
        let mut bad = raw.clone();
        bad[53] ^= 1;
        assert_eq!(aiff_to_wav(&bad), Err(WaveError::Format));
        assert_eq!(
            aiff_to_wav(&aiff(1, 16, 2, 48000, 0, &[0, 0])),
            Err(WaveError::Format)
        );
        assert_eq!(
            aiff_to_wav(&aiff(1, 16, 0, 48000, 0, &[])),
            Err(WaveError::Empty)
        );
    }
}

#[cfg(test)]
mod sample_fade_tests {
    use super::*;
    #[test]
    fn sample_fade_boundaries_preview_and_post_fade_normalization() {
        let sample = SampleBuffer {
            rate: 48000,
            frames: vec![[0.5, -0.25]; 6].into(),
        };
        let edited =
            SampleBuffer::from_wav(&sample.edited_wav_fades(0, 6, false, 3, 3).unwrap()).unwrap();
        for (i, want) in [0., 0.25, 0.5, 0.5, 0.25, 0.].into_iter().enumerate() {
            assert_eq!(edited.frame(i), Some([want, -want * 0.5]));
        }
        assert_eq!(
            sample.range_bounds_fades([0, 6], [0, 3], 0, [3, 3]),
            Some([0., 0.5])
        );
        assert_eq!(
            sample.range_bounds_fades([0, 6], [3, 6], 1, [3, 3]),
            Some([-0.25, 0.])
        );
        assert_eq!(
            sample.edited_wav_fades(0, 6, false, 0, 0),
            sample.edited_wav(0, 6, false)
        );
        let s = SampleBuffer {
            rate: 48000,
            frames: vec![[1., -1.], [0.25, -0.125], [0.5, -0.25], [1., -1.]].into(),
        };
        assert_eq!(s.range_peak_fades(0, 4, 1, 1), Some(0.5));
        let normalized =
            SampleBuffer::from_wav(&s.edited_wav_fades(0, 4, true, 1, 1).unwrap()).unwrap();
        assert_eq!(normalized.frame(0), Some([0., 0.]));
        assert_eq!(normalized.frame(2).unwrap()[0], 32767. / 32768.);
        assert_eq!(s.frame(0), Some([1., -1.]));
        let tiny = f32::from_bits(1);
        let sub = SampleBuffer {
            rate: 48000,
            frames: vec![[tiny, -tiny], [tiny, -tiny]].into(),
        };
        let normalized_sub =
            SampleBuffer::from_wav(&sub.edited_wav_fades(0, 2, true, 1, 0).unwrap()).unwrap();
        assert_eq!(normalized_sub.frame(0), Some([0., 0.]));
        assert_eq!(
            normalized_sub.frame(1),
            Some([32767. / 32768., -32767. / 32768.])
        );
        assert!(s.edited_wav_fades(0, 4, false, 3, 2).is_none());
        assert!(s.range_bounds_fades([0, 4], [2, 5], 0, [0, 0]).is_none());
        assert!(s.range_peak_fades(0, 0, 0, 0).is_none());
    }
}

#[cfg(test)]
mod sample_reverse_tests {
    use super::*;
    #[test]
    fn reversed_range_preview_and_edit_apply_fades_in_playback_order() {
        let s = SampleBuffer {
            rate: 48000,
            frames: vec![[0.125, -0.125], [0.25, -0.125], [0.5, -0.25], [0.75, -0.5]].into(),
        };
        let reverse =
            SampleBuffer::from_wav(&s.edited_wav_transform([0, 4], false, [1, 0], true).unwrap())
                .unwrap();
        assert_eq!(reverse.frame(0), Some([0., 0.]));
        assert_eq!(reverse.frame(1), Some([0.5, -0.25]));
        assert_eq!(reverse.frame(2), Some([0.25, -0.125]));
        assert_eq!(reverse.frame(3), Some([0.125, -0.125]));
        assert_eq!(s.range_peak_transform([0, 4], [1, 0], true), Some(0.5));
        assert_eq!(
            s.range_bounds_transform([0, 4], [1, 3], 0, [1, 0], true),
            Some([0.25, 0.5])
        );
        assert_eq!(
            s.range_bounds_transform([0, 4], [0, 1], 1, [1, 0], true),
            Some([0., 0.])
        );
        assert_eq!(s.frame(0), Some([0.125, -0.125]));
        assert_eq!(s.frame(3), Some([0.75, -0.5]));
        assert_eq!(
            s.edited_wav_transform([0, 4], false, [1, 0], false),
            s.edited_wav_fades(0, 4, false, 1, 0)
        );
    }
}

#[cfg(test)]
mod sample_channels_tests {
    use super::*;
    #[test]
    fn channel_modes_reverse_and_fade_order_and_exact_mono_peak() {
        let s = SampleBuffer {
            rate: 48000,
            frames: vec![[0.25, -0.125], [0.5, -0.5]].into(),
        };
        for (mode, want) in [
            (0, [0.25, -0.125]),
            (1, [-0.125, 0.25]),
            (2, [0.25, 0.25]),
            (3, [-0.125, -0.125]),
            (4, [0.0625, 0.0625]),
        ] {
            let wav = s
                .edited_wav_channels([0, 2], false, [0, 0], false, mode)
                .unwrap();
            assert_eq!(SampleBuffer::from_wav(&wav).unwrap().frame(0), Some(want));
            assert_eq!(
                s.range_bounds_channels([0, 2], [0, 1], 1, [0, 0], false, mode),
                Some([want[1]; 2])
            );
        }
        let mono = s
            .edited_wav_channels([0, 2], false, [1, 0], true, 4)
            .unwrap();
        let decoded = SampleBuffer::from_wav(&mono).unwrap();
        assert_eq!(decoded.frame(0), Some([0., 0.]));
        assert_eq!(decoded.frame(1), Some([0.0625; 2]));
        assert_eq!(s.range_peak_channels([0, 2], [1, 0], true, 4), Some(0.0625));
        assert!(
            s.edited_wav_channels([0, 2], false, [0, 0], false, 5)
                .is_none()
        );
        assert_eq!(s.frame(0), Some([0.25, -0.125]));
    }
}

#[cfg(test)]
mod sample_dc_tests {
    use super::*;
    #[test]
    fn selected_dc_removal_preserves_source_and_stereo_balance() {
        let s = SampleBuffer {
            rate: 48000,
            frames: vec![[1., 1.], [0.25, -0.5], [0.75, 0.], [1., 1.]].into(),
        };
        assert_eq!(s.range_dc([1, 3], 0), Some([0.5, -0.25]));
        let (copy, mean, scale) = s.dc_corrected([1, 3], 0).unwrap();
        assert_eq!(mean, [0.5, -0.25]);
        assert_eq!(scale, 1.);
        assert_eq!(copy.frame(0), Some([-0.25, -0.25]));
        assert_eq!(copy.frame(1), Some([0.25, 0.25]));
        assert_eq!(copy.range_dc([0, 2], 0), Some([0., 0.]));
        assert_eq!(s.frame(1), Some([0.25, -0.5]));
        assert_eq!(s.range_dc([1, 3], 4), Some([0.125; 2]));
        assert!(s.range_dc([2, 2], 0).is_none());
        assert!(s.range_dc([0, 5], 0).is_none());
        assert!(s.range_dc([0, 1], 5).is_none());
        let extreme = SampleBuffer {
            rate: 48000,
            frames: vec![[-1., 0.], [1., 0.5], [1., 0.5]].into(),
        };
        let (copy, _, scale) = extreme.dc_corrected([0, 3], 0).unwrap();
        assert!((scale - 0.75).abs() < 1e-6);
        assert!((copy.frame(0).unwrap()[0] + 1.).abs() < 1e-6);
        assert!((copy.frame(0).unwrap()[1] + 0.25).abs() < 1e-6);
        assert!(
            copy.range_dc([0, 3], 0)
                .unwrap()
                .iter()
                .all(|m| m.abs() < 1e-6)
        );
    }
}

#[cfg(test)]
mod sample_seam_tests {
    use super::*;
    #[test]
    fn overlap_preserves_exact_boundary_and_shortens_only_copy() {
        let s = SampleBuffer {
            rate: 48000,
            frames: vec![
                [0., 0.],
                [0.25, -0.25],
                [0.5, -0.5],
                [0.75, -0.75],
                [1., -1.],
                [0.5, -0.5],
            ]
            .into(),
        };
        let out = s.seam_copy([0, 6], 0, false, 2).unwrap();
        assert_eq!(out.frames(), 4);
        assert_eq!(out.frame(0), s.frame(2));
        assert_eq!(out.frame(1), s.frame(3));
        assert_eq!(out.frame(2), s.frame(4));
        assert_eq!(out.frame(3), s.frame(1));
        let rev = s.seam_copy([0, 6], 1, true, 3).unwrap();
        assert_eq!(rev.frame(0), Some([-0.5, 0.5]));
        assert_eq!(rev.frame(1), Some([-0.625, 0.625]));
        assert_eq!(rev.frame(2), Some([-0.75, 0.75]));
        let one = s.seam_copy([0, 2], 0, false, 1).unwrap();
        assert_eq!(one.frame(0), s.frame(0));
        assert!(s.seam_copy([0, 6], 0, false, 0).is_none());
        assert!(s.seam_copy([0, 6], 0, false, 4).is_none());
        assert_eq!(s.frames(), 6);
    }
}

#[cfg(test)]
mod sample_resample_tests {
    use super::*;
    #[test]
    fn exact_linear_upsampling_area_reduction_and_boundaries() {
        let s = SampleBuffer {
            rate: 48000,
            frames: vec![[0., 0.], [0.5, -0.5], [1., -1.], [0.5, -0.5]].into(),
        };
        let up = s.resample_copy([0, 4], 0, false, 96000).unwrap();
        assert_eq!(up.rate(), 96000);
        assert_eq!(up.frames(), 8);
        assert_eq!(up.frame(1), Some([0.25, -0.25]));
        assert_eq!(up.frame(3), Some([0.75, -0.75]));
        assert_eq!(up.frame(7), Some([0.5, -0.5]));
        let down = s.resample_copy([0, 4], 0, false, 24000).unwrap();
        assert_eq!(down.frames(), 2);
        assert_eq!(down.frame(0), Some([0.25, -0.25]));
        assert_eq!(down.frame(1), Some([0.75, -0.75]));
        let fractional = s.resample_copy([0, 3], 0, false, 32000).unwrap();
        assert!((fractional.frame(0).unwrap()[0] - 1. / 6.).abs() < 1e-6);
        assert!((fractional.frame(1).unwrap()[0] - 5. / 6.).abs() < 1e-6);
        let tiny = s.resample_copy([1, 2], 1, true, 8000).unwrap();
        assert_eq!(tiny.frames(), 1);
        assert_eq!(tiny.frame(0), Some([-0.5, 0.5]));
        assert!(s.resample_copy([0, 4], 0, false, 7999).is_none());
        let large = SampleBuffer {
            rate: 8000,
            frames: vec![[0.; 2]; MAX_SAMPLE_FRAMES].into(),
        };
        assert!(
            large
                .resample_copy([0, MAX_SAMPLE_FRAMES], 0, false, 192000)
                .is_none()
        );
        assert_eq!(s.frames(), 4);
        assert_eq!(s.rate(), 48000);
    }
}

#[cfg(test)]
mod cubic_playback_tests {
    use super::*;
    #[test]
    fn bounded_shape_preserving_cubic_and_default_linear() {
        let buffer = SampleBuffer {
            rate: 12000,
            frames: vec![[0.; 2], [0.; 2], [0.5, -0.5], [0.5, -0.5]].into(),
        };
        let mut linear = Player::default();
        let mut cubic = Player::default();
        linear.load(buffer.clone());
        cubic.load(buffer.clone());
        assert!(cubic.control(580, 1.));
        assert!(!cubic.control(580, 0.5));
        for _ in 0..5 {
            assert_eq!(linear.sample(0., false, 48000), [0.; 2]);
            assert_eq!(cubic.sample(0., false, 48000), [0.; 2]);
        }
        assert_eq!(linear.sample(0., false, 48000), [0.125, -0.125]);
        assert_eq!(cubic.sample(0., false, 48000), [0.078125, -0.078125]);
        let mut poly = PolySample::new(48000);
        poly.load(buffer.clone());
        assert!(poly.control(200, 1., false));
        assert!(poly.control(581, 1., false));
        assert!(!poly.control(581, 0., true));
        for _ in 0..5 {
            assert_eq!(poly.sample([0.; 3], false, 48000), [0.; 2]);
        }
        assert_eq!(poly.sample([0.; 3], false, 48000), [0.078125, -0.078125]);
        assert!(cubic.control(194, 1.));
        assert!(cubic.control(198, 1.));
        for i in 0usize..64 {
            let x = cubic.sample(0., false, 48000);
            assert!((0.0..=0.5).contains(&x[0]));
            assert_eq!(x[0], -x[1]);
            if i.is_multiple_of(4) {
                assert_eq!(x, buffer.frames[3 - i / 4 % 4].map(f64::from));
            }
        }
        let mut sliced = PolySample::new(48000);
        sliced.load(buffer);
        assert!(sliced.control(200, 1., false));
        assert!(sliced.control(202, 2., false));
        assert!(sliced.control(581, 1., false));
        for _ in 0..12 {
            assert_eq!(sliced.sample([0.; 3], false, 48000), [0.; 2]);
        }
    }
}

#[cfg(test)]
mod pitched_player_tests {
    use super::*;
    #[test]
    fn semitone_pitch_uses_exact_source_phase_and_preserves_default() {
        let buffer = SampleBuffer {
            rate: 24000,
            frames: vec![[0.; 2], [0.25, -0.25], [0.5, -0.5], [0.75, -0.75]].into(),
        };
        let mut p = Player::default();
        p.load(buffer.clone());
        assert_eq!(p.advance, 24000 * PITCH_UNITS);
        assert_eq!(p.sample(0., false, 48000), [0.; 2]);
        assert_eq!(p.sample(0., false, 48000), [0.125, -0.125]);
        assert!(p.control(582, 12.));
        assert_eq!(p.advance, 48000 * PITCH_UNITS);
        for x in [0., 0.25, 0.5, 0.75, 0.] {
            assert_eq!(p.sample(0., false, 48000), [x, -x]);
        }
        assert!(p.control(582, -12.));
        assert_eq!(p.advance, 12000 * PITCH_UNITS);
        assert_eq!(p.sample(0., false, 48000), [0.; 2]);
        assert_eq!(p.sample(0., false, 48000), [0.0625, -0.0625]);
        assert!(!p.control(582, 25.));
        assert!(!p.control(582, f64::NAN));
        assert!(p.control(582, 0.25));
        p.load(buffer);
        assert_eq!(
            p.advance,
            (24000. * PITCH_UNITS as f64 * 2_f64.powf(0.25 / 12.)).round() as u64
        );
        assert!(p.control(194, 1.));
        assert!(p.control(198, 1.));
        assert!(p.control(582, 24.));
        assert_eq!(p.sample(0., false, 48000), [0.75, -0.75]);
        assert_eq!(p.sample(0., false, 48000), [0.25, -0.25]);
        assert_eq!(p.sample(0., false, 48000), [0.75, -0.75]);
    }
}

#[cfg(test)]
mod ping_pong_tests {
    use super::*;
    #[test]
    fn ping_pong_reflects_endpoints_without_duplicates_or_adjacent_reads() {
        let b = SampleBuffer {
            rate: 48000,
            frames: vec![[1.; 2], [0., 0.], [0.25, -0.25], [0.5, -0.5], [1.; 2]].into(),
        };
        let mut p = Player::default();
        p.load(b.clone());
        assert!(p.control(194, 1.));
        assert!(p.control(195, 0.2));
        assert!(p.control(196, 0.8));
        assert!(p.control(583, 1.));
        // Markers multiply by the source length, selecting frames 1 through 3.
        for x in [0., 0.25, 0.5, 0.25, 0., 0.25, 0.5, 0.25] {
            assert_eq!(p.sample(0., false, 48000), [x, -x]);
        }
        assert!(p.control(198, 1.));
        for x in [0.5, 0.25, 0., 0.25, 0.5] {
            assert_eq!(p.sample(0., false, 48000), [x, -x]);
        }
        assert!(p.control(198, 0.));
        assert!(p.control(580, 1.));
        assert!(p.control(582, -12.));
        for _ in 0..40 {
            let x = p.sample(0., false, 48000);
            assert!((0.0..=0.5).contains(&x[0]));
            assert_eq!(x[0], -x[1]);
        }
        assert!(p.control(195, 0.4));
        assert!(p.control(196, 0.4));
        for _ in 0..8 {
            assert_eq!(p.sample(0., false, 48000), [0.25, -0.25]);
        }
        assert!(!p.control(583, 0.5));
        assert!(p.control(583, 0.));
        assert_eq!(p.frames(), 5);
    }
}

#[cfg(test)]
mod sample_gate_release_tests {
    use super::*;
    #[test]
    fn falling_gate_applies_exact_release_and_retrigger_cancels_it() {
        let b = SampleBuffer {
            rate: 8000,
            frames: vec![[0.5, -0.25]; 16].into(),
        };
        let mut p = Player::default();
        p.load(b.clone());
        assert!(p.control(194, 1.));
        assert!(p.control(584, 1.));
        assert!(p.control(585, 0.5));
        assert_eq!(p.sample(1., true, 8000), [0.5, -0.25]);
        for gain in [0.75, 0.5, 0.25, 0., 0.] {
            assert_eq!(p.sample(0., true, 8000), [0.5 * gain, -0.25 * gain]);
        }
        assert_eq!(p.sample(1., true, 8000), [0.5, -0.25]);
        assert_eq!(p.sample(0., true, 8000), [0.375, -0.1875]);
        assert_eq!(p.sample(1., true, 8000), [0.5, -0.25]);
        assert!(p.control(199, 1.));
        assert_eq!(p.sample(1., true, 8000), [0.5, -0.25]);
        assert_eq!(p.sample(0., true, 8000), [0.375, -0.1875]);
        assert_eq!(p.sample(1., true, 8000), [0.25, -0.125]);
        assert_eq!(p.sample(0., true, 8000), [0.125, -0.0625]);
        assert!(p.control(199, 0.));
        assert!(p.control(583, 1.));
        assert_eq!(p.sample(1., true, 8000), [0.5, -0.25]);
        assert_eq!(p.sample(0., true, 8000), [0.375, -0.1875]);
        assert!(p.control(585, 0.));
        assert_eq!(p.sample(1., true, 8000), [0.5, -0.25]);
        assert_eq!(p.sample(0., true, 8000), [0.; 2]);
        p.load(b);
        assert_eq!(p.sample(0., false, 8000), [0.5, -0.25]);
        assert_eq!(p.sample(0., false, 8000), [0.5, -0.25]);
        assert!(!p.control(584, 0.5));
        assert!(!p.control(585, 2001.));
    }
}

/// Explicitly attached sample, addressable with a normalized control position.
/// No phase accumulator, no allocation in the callback, and optional gate.
#[derive(Debug, Clone)]
pub(crate) struct SampleScrub {
    buffer: Option<SampleBuffer>,
    rate: f64,
    position: crate::ramp::Ramp,
    depth: crate::ramp::Ramp,
    level: crate::ramp::Ramp,
    markers: [f64; 2],
    region: [usize; 2],
    cubic: bool,
}
impl SampleScrub {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            buffer: None,
            rate: f64::from(rate),
            position: crate::ramp::Ramp::new(0.),
            depth: crate::ramp::Ramp::new(1.),
            level: crate::ramp::Ramp::new(1.),
            markers: [0., 1.],
            region: [0, 0],
            cubic: false,
        }
    }
    pub(crate) fn frames(&self) -> usize {
        self.buffer.as_ref().map_or(0, SampleBuffer::frames)
    }
    fn update_region(&mut self) {
        let n = self.frames();
        if n == 0 {
            return;
        }
        let a = (self.markers[0].min(self.markers[1]) * n as f64).floor() as usize;
        let b = (self.markers[0].max(self.markers[1]) * n as f64).ceil() as usize;
        let start = a.min(n - 1);
        self.region = [start, b.clamp(start + 1, n)];
    }
    pub(crate) fn load(&mut self, buffer: SampleBuffer) {
        self.buffer = Some(buffer);
        self.update_region();
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            586 | 590 if (0.0..=1.).contains(&value) => {
                let r = if id == 586 {
                    &mut self.position
                } else {
                    &mut self.level
                };
                if live {
                    r.target(value, self.rate);
                } else {
                    r.set_now(value);
                }
                true
            }
            587 if (-1.0..=1.).contains(&value) => {
                if live {
                    self.depth.target(value, self.rate);
                } else {
                    self.depth.set_now(value);
                }
                true
            }
            588 | 589 if !live && (0.0..=1.).contains(&value) => {
                self.markers[(id - 588) as usize] = value;
                self.update_region();
                true
            }
            591 if !live && (value == 0. || value == 1.) => {
                self.cubic = value == 1.;
                true
            }
            _ => false,
        }
    }
    pub(crate) fn sample(&mut self, cv: f64, gate: f64, connected: bool) -> [f64; 2] {
        let position = self.position.tick();
        let depth = self.depth.tick();
        let level = self.level.tick();
        let Some(b) = self.buffer.as_ref() else {
            return [0.; 2];
        };
        if connected && (!gate.is_finite() || gate < 0.5) {
            return [0.; 2];
        }
        let [start, end] = self.region;
        let x = (position
            + if cv.is_finite() {
                cv.clamp(-1., 1.) * depth
            } else {
                0.
            })
        .clamp(0., 1.)
            * (end - start - 1) as f64;
        let i = start + x.floor() as usize;
        let f = x.fract();
        let a = b.frames[i];
        let next = b.frames[(i + 1).min(end - 1)];
        let v = if self.cubic && f != 0. {
            cubic_sample(
                b.frames[i.saturating_sub(1).max(start)],
                a,
                next,
                b.frames[(i + 2).min(end - 1)],
                f,
            )
        } else {
            std::array::from_fn(|c| f64::from(a[c]) + (f64::from(next[c]) - f64::from(a[c])) * f)
        };
        v.map(|x| x * level)
    }
}
#[cfg(test)]
mod sample_scrub_tests {
    use super::*;
    #[test]
    fn region_cv_gate_and_interpolation_are_bounded() {
        let mut s = SampleScrub::new(48000);
        assert_eq!(s.sample(1., 1., false), [0.; 2]);
        s.load(SampleBuffer {
            rate: 48000,
            frames: vec![[1.; 2], [0.; 2], [0.5, -0.5], [1.; 2]].into(),
        });
        assert!(s.control(588, 0.25, false));
        assert!(s.control(589, 0.75, false));
        assert_eq!(s.sample(0., 0., false), [0.; 2]);
        assert_eq!(s.sample(0.5, 1., false), [0.25, -0.25]);
        assert_eq!(s.sample(1., 1., false), [0.5, -0.5]);
        assert_eq!(s.sample(1., 0., true), [0.; 2]);
        assert_eq!(s.sample(1., 1., true), [0.5, -0.5]);
        assert!(s.control(591, 1., false));
        assert_eq!(s.sample(0.25, 1., true), [0.078125, -0.078125]);
        assert!(s.control(586, 0.5, false));
        assert!(s.control(587, -1., false));
        assert_eq!(s.sample(1., 1., false), [0.; 2]);
        assert!(!s.control(591, 0.5, false));
        assert!(!s.control(588, 0.2, true));
        assert!(!s.control(590, f64::NAN, true));
        assert!(s.control(589, 0.25, false));
        assert_eq!(s.sample(1., 1., false), [0.; 2]);
        assert_eq!(s.frames(), 4);
    }
}

#[cfg(test)]
mod poly_envelope_tests {
    use super::*;
    #[test]
    fn voice_attack_release_exact_at_native_and_transposed_rates() {
        let buffer = SampleBuffer {
            rate: 8000,
            frames: vec![[0.5, -0.25]; 8].into(),
        };
        let mut p = PolySample::new(8000);
        p.load(buffer.clone());
        assert!(p.control(200, 1., false));
        assert!(p.control(592, 0.5, false));
        assert!(p.control(593, 0.5, false));
        for g in [0., 0.25, 0.5, 0.75, 0.75, 0.5, 0.25, 0., 0.] {
            assert_eq!(p.sample([0.; 3], false, 8000), [0.5 * g, -0.25 * g]);
        }
        assert!(p.control(203, 12., false));
        p.load(buffer);
        for g in [0., 0.25, 0.25, 0., 0.] {
            assert_eq!(p.sample([0.; 3], false, 8000), [0.5 * g, -0.25 * g]);
        }
        assert!(p.control(592, 0., false));
        assert!(p.control(593, 0., false));
        assert_eq!(p.sample([0.; 3], false, 8000), [0.5, -0.25]);
        assert!(!p.control(592, 2001., false));
        assert!(!p.control(593, 1., true));
        assert!(!p.control(592, f64::NAN, false));
    }
}

#[cfg(test)]
mod sample_velocity_tests {
    use super::*;
    #[test]
    fn velocity_is_latched_per_voice_and_defaults_to_unity() {
        let b = SampleBuffer {
            rate: 8000,
            frames: vec![[0.5, -0.25]; 8].into(),
        };
        let mut p = PolySample::new(8000);
        p.load(b.clone());
        assert!(p.control(200, 2., false));
        assert!(p.control(594, 2., false));
        assert_eq!(
            p.sample_with_velocity([1., 0., 0.], true, 8000, 0.5),
            [0.0625, -0.03125]
        );
        assert_eq!(
            p.sample_with_velocity([0.; 3], true, 8000, 1.),
            [0.0625, -0.03125]
        );
        assert_eq!(
            p.sample_with_velocity([1., 0., 0.], true, 8000, 1.),
            [0.3125, -0.15625]
        );
        assert!(!p.control(594, 0., false));
        assert!(!p.control(594, 2., true));
        assert!(p.control(200, 1., false));
        p.load(b);
        assert_eq!(p.sample([0.; 3], false, 8000), [0.5, -0.25]);
        p.reset();
        assert_eq!(
            p.sample_with_velocity([1., 0., 0.], true, 8000, f64::NAN),
            [0.; 2]
        );
    }
}

#[cfg(test)]
mod poly_pan_tests {
    use super::*;
    #[test]
    fn stable_voice_spread_attenuates_far_channel_without_mixing() {
        let b = SampleBuffer {
            rate: 8000,
            frames: vec![[0.5, -0.25]; 8].into(),
        };
        let mut p = PolySample::new(8000);
        p.load(b.clone());
        assert!(p.control(200, 2., false));
        assert!(p.control(596, 1., false));
        assert_eq!(p.sample([1., 0., 0.], true, 8000), [0.25, 0.]);
        assert_eq!(p.sample([0.; 3], true, 8000), [0.25, 0.]);
        assert_eq!(p.sample([1., 0., 0.], true, 8000), [0.25, -0.125]);
        assert_eq!(p.sample([0.; 3], true, 8000), [0.25, -0.125]);
        assert_eq!(p.sample([1., 0., 0.], true, 8000), [0.25, -0.125]); // Oldest steal retains slot.
        assert!(p.control(200, 1., false));
        assert!(p.control(595, 0.75, false));
        assert_eq!(p.sample([0.; 3], false, 8000), [0.25, -0.25]);
        assert!(p.control(595, 0., false));
        assert_eq!(p.sample([0.; 3], false, 8000), [0.5, -0.25]);
        assert!(!p.control(595, -1.1, false));
        assert!(!p.control(596, 1.1, false));
        assert!(!p.control(596, 0., true));
    }
}

const CLOUD_GRAINS: usize = 16;
#[derive(Debug, Clone, Copy, Default)]
struct CloudGrain {
    active: bool,
    position: u64,
    advance: u64,
    age: u32,
    length: u32,
    born: u64,
}
/// Fixed polyphonic windowed grains from a user-selected local buffer.
#[derive(Debug, Clone)]
pub(crate) struct SampleCloud {
    buffer: Option<SampleBuffer>,
    grains: [CloudGrain; CLOUD_GRAINS],
    rate: u32,
    density: f64,
    length_ms: f64,
    position: crate::ramp::Ramp,
    variation: f64,
    pitch: f64,
    level: crate::ramp::Ramp,
    seed: u32,
    rng: u32,
    phase: f64,
    epoch: u64,
}
impl SampleCloud {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            buffer: None,
            grains: [CloudGrain::default(); CLOUD_GRAINS],
            rate,
            density: 20.,
            length_ms: 80.,
            position: crate::ramp::Ramp::new(0.),
            variation: 0.1,
            pitch: 0.,
            level: crate::ramp::Ramp::new(1.),
            seed: 1,
            rng: 1,
            phase: 1.,
            epoch: 0,
        }
    }
    pub(crate) fn frames(&self) -> usize {
        self.buffer.as_ref().map_or(0, SampleBuffer::frames)
    }
    fn reset(&mut self) {
        self.grains.fill(CloudGrain::default());
        self.rng = self.seed;
        self.phase = 1.;
        self.epoch = 0;
    }
    pub(crate) fn load(&mut self, b: SampleBuffer) {
        self.buffer = Some(b);
        self.reset();
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            599 | 602 if (0.0..=1.).contains(&value) => {
                let ramp = if id == 599 {
                    &mut self.position
                } else {
                    &mut self.level
                };
                if live {
                    ramp.target(value, f64::from(self.rate));
                } else {
                    ramp.set_now(value);
                }
                return true;
            }
            597 if !live && (1.0..=100.).contains(&value) => self.density = value,
            598 if !live && (10.0..=250.).contains(&value) => self.length_ms = value,
            600 if !live && (0.0..=1.).contains(&value) => self.variation = value,
            601 if !live && (-24.0..=24.).contains(&value) => self.pitch = value,
            603 if !live && (0.0..=65535.).contains(&value) && value.fract() == 0. => {
                self.seed = value as u32
            }
            _ => return false,
        }
        self.reset();
        true
    }
    pub(crate) fn sample(&mut self, cv: f64, gate: f64, connected: bool) -> [f64; 2] {
        let pos = self.position.tick();
        let level = self.level.tick();
        let Some(b) = self.buffer.as_ref() else {
            return [0.; 2];
        };
        let den = u64::from(self.rate) * PITCH_UNITS;
        let allowed = !connected || (gate.is_finite() && gate >= 0.5);
        if allowed && self.phase >= 1. {
            self.phase -= 1.;
            self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
            let jitter = (f64::from(self.rng) / f64::from(u32::MAX) * 2. - 1.) * self.variation;
            let cv = if cv.is_finite() {
                cv.clamp(-1., 1.)
            } else {
                0.
            };
            let start =
                ((pos + cv + jitter).clamp(0., 1.) * (b.frames() - 1) as f64).round() as u64;
            let index = self
                .grains
                .iter()
                .position(|g| !g.active)
                .unwrap_or_else(|| {
                    self.grains
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, g)| g.born)
                        .unwrap()
                        .0
                });
            let advance = (f64::from(b.rate) * PITCH_UNITS as f64 * (self.pitch / 12.).exp2())
                .round()
                .max(1.) as u64;
            let length = (self.length_ms * f64::from(self.rate) / 1000.)
                .round()
                .max(2.) as u32;
            self.grains[index] = CloudGrain {
                active: true,
                position: start * den,
                advance,
                age: 0,
                length,
                born: self.epoch,
            };
            self.epoch = self.epoch.wrapping_add(1);
        }
        if allowed {
            self.phase += self.density / f64::from(self.rate);
        } else {
            self.phase = 1.;
        }
        let mut sum = [0.; 2];
        for g in &mut self.grains {
            if !g.active {
                continue;
            }
            let i = (g.position / den) as usize;
            if g.age >= g.length || i >= b.frames() {
                g.active = false;
                continue;
            }
            let frac = (g.position % den) as f64 / den as f64;
            let a = b.frames[i];
            let next = b.frame(i + 1).unwrap_or([0.; 2]);
            let window = 1. - (2. * f64::from(g.age) / f64::from(g.length - 1) - 1.).abs();
            for c in 0..2 {
                sum[c] +=
                    (f64::from(a[c]) + (f64::from(next[c]) - f64::from(a[c])) * frac) * window;
            }
            g.position += g.advance;
            g.age += 1;
        }
        sum.map(|x| x * level / CLOUD_GRAINS as f64)
    }
}
#[cfg(test)]
mod sample_cloud_tests {
    use super::*;
    #[test]
    fn cloud_is_seeded_bounded_and_gate_releases_existing_grains() {
        let b = SampleBuffer {
            rate: 8000,
            frames: vec![[0.5, -0.25]; 1024].into(),
        };
        let mut a = SampleCloud::new(8000);
        let mut z = SampleCloud::new(8000);
        for p in [&mut a, &mut z] {
            p.load(b.clone());
            assert!(p.control(597, 1., false));
            assert!(p.control(598, 10., false));
            assert!(p.control(600, 0., false));
            assert!(p.control(603, 42., false));
        }
        assert_eq!(a.sample(0., 0., true), [0.; 2]);
        assert_eq!(a.epoch, 0);
        assert_eq!(a.sample(0., 1., true), [0.; 2]);
        assert_eq!(z.sample(0., 1., true), [0.; 2]);
        for i in 1..80 {
            let x = a.sample(0., 0., true);
            let y = z.sample(0., 0., true);
            assert_eq!(x, y);
            let w = 1. - (2. * f64::from(i) / 79. - 1.).abs();
            assert!((x[0] - 0.5 * w / 16.).abs() < 1e-12);
            assert_eq!(x[1], -x[0] * 0.5);
        }
        assert_eq!(a.sample(0., 0., true), [0.; 2]);
        assert_eq!(a.epoch, 1);
        for p in [&mut a, &mut z] {
            assert!(p.control(600, 0.1, false));
            assert!(p.control(597, 100., false));
            assert!(p.control(598, 250., false));
            p.load(b.clone());
        }
        for _ in 0..4000 {
            let x = a.sample(0., 1., true);
            assert_eq!(x, z.sample(0., 1., true));
            assert!(x.iter().all(|v| v.abs() <= 1.));
        }
        assert_eq!(a.frames(), 1024);
        assert!(a.epoch > 16);
        assert!(!a.control(603, 1.5, false));
        assert!(!a.control(598, 1., false));
        assert!(!a.control(597, 10., true));
    }
}

#[cfg(test)]
mod sample_precision_tests {
    use super::*;
    #[test]
    fn pcm24_copy_preserves_exact_small_values_and_extrema() {
        let b = SampleBuffer {
            rate: 48000,
            frames: vec![
                [-1., 8388607. / 8388608.],
                [1. / 8388608., -1. / 8388608.],
                [0.5, -0.25],
            ]
            .into(),
        };
        let bytes = b
            .edited_wav_precision([0, 3], false, [0, 0], false, 0, 24)
            .unwrap();
        assert_eq!(u16_at(&bytes, 34), Some(24));
        assert_eq!(u16_at(&bytes, 32), Some(6));
        assert_eq!(u32_at(&bytes, 28), Some(288000));
        assert_eq!(bytes.len(), 62);
        let decoded = SampleBuffer::from_wav(&bytes).unwrap();
        for i in 0..3 {
            assert_eq!(b.frame(i), decoded.frame(i));
        }
        let norm = b
            .edited_wav_precision([2, 3], true, [0, 0], false, 0, 24)
            .unwrap();
        assert_eq!(
            SampleBuffer::from_wav(&norm).unwrap().frame(0).unwrap()[0],
            8388607. / 8388608.
        );
        assert_eq!(
            b.edited_wav_channels([0, 3], false, [0, 0], false, 0),
            b.edited_wav_precision([0, 3], false, [0, 0], false, 0, 16)
        );
        assert!(
            b.edited_wav_precision([0, 3], false, [0, 0], false, 0, 64)
                .is_none()
        );
    }
}

#[cfg(test)]
mod sample_float_export_tests {
    use super::*;
    #[test]
    fn float_export_has_exact_fact_rate_and_unquantized_values() {
        let b = SampleBuffer {
            rate: 44100,
            frames: vec![[1e-8, -1e-8], [0.5, -0.25]].into(),
        };
        let bytes = b
            .edited_wav_precision([0, 2], false, [0, 0], false, 0, 32)
            .unwrap();
        assert_eq!(bytes.len(), 74);
        assert_eq!(u16_at(&bytes, 20), Some(3));
        assert_eq!(u16_at(&bytes, 34), Some(32));
        assert_eq!(u16_at(&bytes, 36), Some(0));
        assert_eq!(&bytes[38..42], b"fact");
        assert_eq!(u32_at(&bytes, 46), Some(2));
        assert_eq!(&bytes[50..54], b"data");
        let copy = SampleBuffer::from_wav(&bytes).unwrap();
        assert_eq!(copy.frame(0), b.frame(0));
        assert_eq!(copy.frame(1), b.frame(1));
        let norm = b
            .edited_wav_precision([1, 2], true, [0, 0], false, 0, 32)
            .unwrap();
        assert_eq!(
            SampleBuffer::from_wav(&norm).unwrap().frame(0),
            Some([1., -0.5])
        );
        let large = SampleBuffer {
            rate: 48000,
            frames: vec![[0.; 2]; MAX_SAMPLE_FRAMES].into(),
        };
        assert!(
            large
                .edited_wav_precision([0, MAX_SAMPLE_FRAMES], false, [0, 0], false, 0, 32)
                .is_none()
        );
    }
}

#[cfg(test)]
mod aiff_export_tests {
    use super::*;
    #[test]
    fn canonical_stereo_pcm_roundtrips_exact_bytes_through_aiff() {
        for rate in [8000, 44100, 48000, 96000, 192000] {
            let b = SampleBuffer {
                rate,
                frames: vec![[-1., 0.5], [1. / 8388608., -1. / 8388608.]].into(),
            };
            for bits in [16, 24] {
                let wav = b
                    .edited_wav_precision([0, 2], false, [0, 0], false, 0, bits)
                    .unwrap();
                let aiff = canonical_wav_to_aiff(&wav).unwrap();
                assert_eq!(be_u16(&aiff, 20), Some(2));
                assert_eq!(be_u16(&aiff, 26), Some(bits));
                assert_eq!(aiff_rate(&aiff[28..38]), Some(rate));
                assert_eq!(be_u32(&aiff, 22), Some(2));
                assert_eq!(aiff_to_wav(&aiff).unwrap(), wav);
            }
            assert!(
                canonical_wav_to_aiff(
                    &b.edited_wav_precision([0, 2], false, [0, 0], false, 0, 32)
                        .unwrap()
                )
                .is_err()
            );
        }
    }
}

#[cfg(test)]
mod sample_onset_tests {
    use super::*;
    #[test]
    fn onsets_are_ordered_bounded_and_find_rise_inside_window() {
        let mut f = vec![[0.; 2]; 256];
        for x in &mut f[40..64] {
            *x = [0.5, -0.5];
        }
        for x in &mut f[130..160] {
            *x = [0.75, -0.75];
        }
        let b = SampleBuffer {
            rate: 48000,
            frames: f.into(),
        };
        assert_eq!(b.suggest_onsets(32, 0.2, 1), Some(vec![40, 130]));
        assert_eq!(b.suggest_onsets(32, 0.2, 100), Some(vec![40]));
        assert_eq!(b.suggest_onsets(32, 0.9, 1), Some(vec![]));
        assert!(b.suggest_onsets(31, 0.2, 1).is_none());
        assert!(b.suggest_onsets(32, f64::NAN, 1).is_none());
        assert!(b.suggest_onsets(32, 0.2, 0).is_none());
        let f = (0usize..4096)
            .map(|i| {
                if (i / 32).is_multiple_of(2) {
                    [0.; 2]
                } else {
                    [1., -1.]
                }
            })
            .collect::<Vec<_>>();
        let b = SampleBuffer {
            rate: 48000,
            frames: f.into(),
        };
        let out = b.suggest_onsets(32, 0.5, 1).unwrap();
        assert_eq!(out.len(), 32);
        assert_eq!(out[0], 32);
        assert_eq!(out[31], 2016);
    }
}
