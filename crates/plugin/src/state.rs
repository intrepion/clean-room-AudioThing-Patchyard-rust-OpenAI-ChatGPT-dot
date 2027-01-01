//! Fixed, bounded first-party state. Only the authored parameter is persisted;
//! no host timeline, audio, device state, or render history.
use crate::{GAIN_ID, parameter};
pub const STATE_BYTES: usize = 20;
fn checksum(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}
pub fn encode(gain: f64) -> Option<[u8; STATE_BYTES]> {
    if !parameter::descriptor(GAIN_ID)?.accepts(gain) {
        return None;
    }
    let mut bytes = [0u8; STATE_BYTES];
    bytes[..4].copy_from_slice(b"SWST");
    bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
    bytes[8..16].copy_from_slice(&gain.to_bits().to_le_bytes());
    let crc = checksum(&bytes[..16]);
    bytes[16..].copy_from_slice(&crc.to_le_bytes());
    Some(bytes)
}
pub fn decode(bytes: &[u8]) -> Option<f64> {
    if bytes.len() != STATE_BYTES
        || &bytes[..4] != b"SWST"
        || u32::from_le_bytes(bytes[4..8].try_into().ok()?) != 1
        || checksum(&bytes[..16]) != u32::from_le_bytes(bytes[16..].try_into().ok()?)
    {
        return None;
    }
    let gain = f64::from_bits(u64::from_le_bytes(bytes[8..16].try_into().ok()?));
    parameter::descriptor(GAIN_ID)?
        .accepts(gain)
        .then_some(gain)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_effect_state_matches_explicit_portable_parameter_conversion() {
        use signalweft_dsp::rack::ModuleKind;
        let source = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::StereoInput)
            .unwrap();
        let sink = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::StereoOutput)
            .unwrap();
        let gain = 0.123456789;
        let raw=serde_json::json!({"schema":"signalweft.patch","version":1,
          "metadata":{"name":"Numerical fixed effect","tags":[]},"patch":{"next":3,
          "nodes":[{"id":1,"code":source,"x":0,"y":0},{"id":2,"code":sink,"x":128,"y":0}],
          "cables":[{"from":1,"out":0,"to":2,"in":0,"gain":gain},{"from":1,"out":1,"to":2,"in":1,"gain":gain}],
          "macros":[{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]}],"automation":[]}}).to_string();
        let doc = signalweft_patch_format::decode(&raw).unwrap();
        let value = signalweft_patch_format::fixed_stereo_gain(&doc).unwrap();
        assert_eq!(decode(&encode(value).unwrap()), Some(gain));
        assert_eq!(encode(value), encode(gain));
    }
    #[test]
    fn fixed_state_roundtrip_rejects_corruption_and_nonfinite_even_with_valid_checksum() {
        let state = encode(0.123456789).unwrap();
        assert_eq!(decode(&state), Some(0.123456789));
        assert_eq!(state, encode(0.123456789).unwrap());
        for i in 0..state.len() {
            let mut bad = state;
            bad[i] ^= 1;
            assert_eq!(decode(&bad), None);
        }
        assert!(decode(&state[..19]).is_none());
        assert!(decode(&[state.as_slice(), &[0]].concat()).is_none());
        for gain in [f64::NAN, f64::INFINITY, -0.1, 0.21] {
            assert!(encode(gain).is_none());
            let mut invalid = state;
            invalid[8..16].copy_from_slice(&gain.to_bits().to_le_bytes());
            let crc = checksum(&invalid[..16]);
            invalid[16..].copy_from_slice(&crc.to_le_bytes());
            assert!(decode(&invalid).is_none());
        }
    }
}
