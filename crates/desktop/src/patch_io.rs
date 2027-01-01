//! Explicit local patch inspection. No device or window initialization.
use signalweft_dsp::plan::RenderPlan;
use signalweft_patch_format::{MAX_PATCH_BYTES, ValidatedPatch, decode};
use std::{
    ffi::OsString,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub fn inspect_argument(args: &[OsString]) -> Result<Option<PathBuf>> {
    if !args.iter().skip(1).any(|a| a == "--inspect-patch") {
        return Ok(None);
    }
    if args.len() != 3 || args[1] != "--inspect-patch" || args[2].is_empty() {
        return Err("Usage: signalweft-desktop --inspect-patch PATH (exclusive)".into());
    }
    Ok(Some(PathBuf::from(&args[2])))
}
pub fn read_patch(path: &Path) -> Result<ValidatedPatch> {
    if !std::fs::symlink_metadata(path)?.file_type().is_file() {
        return Err("Patch must be a regular, nonsymlink file".into());
    }
    let file = File::open(path)?;
    let info = file.metadata()?;
    if !info.is_file() || info.len() > MAX_PATCH_BYTES as u64 {
        return Err("Patch must be a regular file no larger than 512 KiB".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_PATCH_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_PATCH_BYTES {
        return Err("Patch exceeds size limit".into());
    }
    let text = std::str::from_utf8(&bytes)?;
    Ok(decode(text)?)
}
pub fn inspect(doc: &ValidatedPatch) -> Result<String> {
    let features = doc.features();
    let topology = doc
        .build_topology(256, &features)
        .map_err(|e| format!("Invalid topology: {e:?}"))?;
    let plan = RenderPlan::compile(&topology.rack, 48000)
        .map_err(|e| format!("Default-control topology resource check failed: {e:?}"))?;
    let budget = plan.graph_budget();
    let supported = if features.is_empty() && doc.nodes().len() <= 16 {
        "topology-only editor candidate"
    } else {
        "not yet fully supported by native editor"
    };
    Ok(format!(
        "Local patch inspection: {} modules, {} cables, {} bounded bytes (default controls, 48 kHz). Features: {:?}. {}. No devices opened.",
        budget.nodes, budget.cables, budget.bounded_state_bytes, features, supported
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclusive_inspection_arguments_reject_conflicting_modes() {
        let args = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
        assert_eq!(inspect_argument(&args(&["app"])).unwrap(), None);
        assert_eq!(
            inspect_argument(&args(&["app", "--inspect-patch", "path with spaces.json"])).unwrap(),
            Some(PathBuf::from("path with spaces.json"))
        );
        for bad in [
            &["app", "--inspect-patch"][..],
            &["app", "--inspect-patch", ""][..],
            &["app", "--inspect-patch", "p", "--list-midi"][..],
            &["app", "--list-midi", "--inspect-patch", "p"][..],
        ] {
            assert!(inspect_argument(&args(bad)).is_err());
        }
    }
    #[test]
    fn bounded_local_reader_never_accepts_invalid_patch_or_directory() {
        let folder =
            std::env::temp_dir().join(format!("signalweft-patch-io-test-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let test = (|| -> Result<()> {
            let path = folder.join("test.json");
            std::fs::write(&path, vec![0; MAX_PATCH_BYTES + 1])?;
            assert!(read_patch(&path).is_err());
            std::fs::write(&path, "invalid")?;
            assert!(read_patch(&path).is_err());
            assert!(read_patch(&folder).is_err());
            let source = r#"{"schema":"signalweft.patch","version":1,"metadata":{"name":"Numeric","tags":[]},"patch":{"next":1,"nodes":[],"cables":[],"macros":[{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]}],"automation":[]}}"#;
            std::fs::write(&path, source)?;
            let d = read_patch(&path)?;
            assert_eq!(d.nodes().len(), 0);
            assert!(inspect(&d)?.contains("No devices opened."));
            Ok(())
        })();
        std::fs::remove_dir_all(folder).unwrap();
        test.unwrap();
    }
}

pub fn verify_argument(args: &[OsString]) -> Result<Option<(PathBuf, u32)>> {
    if !args.iter().skip(1).any(|a| a == "--verify-patch") {
        return Ok(None);
    }
    if args.len() != 4 || args[1] != "--verify-patch" || args[2].is_empty() {
        return Err("Usage: signalweft-desktop --verify-patch PATH RATE (exclusive)".into());
    }
    let rate = args[3]
        .to_str()
        .ok_or("Invalid sample rate")?
        .parse::<u32>()
        .map_err(|_| "Invalid sample rate")?;
    if !(8000..=384000).contains(&rate) {
        return Err("Sample rate must be 8000–384000 Hz".into());
    }
    Ok(Some((PathBuf::from(&args[2]), rate)))
}
pub fn verify(doc: &ValidatedPatch, rate: u32) -> Result<String> {
    let prepared = doc
        .build_topology(16, &[])
        .map_err(|e| format!("Native patch capability check: {e:?}"))?;
    let mut a =
        RenderPlan::compile(&prepared.rack, rate).map_err(|e| format!("Patch compile: {e:?}"))?;
    let mut b = a.clone();
    if !a.set_monitor(0.1) || !b.set_monitor(0.1) {
        return Err("Numerical verification monitor setting rejected".into());
    }
    let mut checksum = 0xcbf29ce484222325u64;
    let mut block = [[0f32; 2]; 128];
    for _ in 0..32 {
        a.render_stereo(&mut block);
        for frame in block {
            if frame != b.sample_stereo() || frame.iter().any(|v| !v.is_finite()) {
                return Err("Deterministic numerical replay mismatch".into());
            }
            for value in frame {
                checksum = (checksum ^ u64::from(value.to_bits())).wrapping_mul(0x100000001b3);
            }
        }
    }
    let budget = a.graph_budget();
    Ok(format!(
        "Verified local topology: {} modules, {} cables, {} bounded bytes, {} Hz, 4096 frames, checksum {checksum:016x}. Numerical memory only; no devices opened.",
        budget.nodes, budget.cables, budget.bounded_state_bytes, rate
    ))
}
#[cfg(test)]
mod verification_tests {
    use super::*;
    use signalweft_dsp::rack::ModuleKind;
    #[test]
    fn explicit_verify_arguments_and_deterministic_topology_replay() {
        let args = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
        assert_eq!(
            verify_argument(&args(&["app", "--verify-patch", "p", "48000"])).unwrap(),
            Some((PathBuf::from("p"), 48000))
        );
        assert!(verify_argument(&args(&["app", "--verify-patch", "p", "7999"])).is_err());
        assert!(
            verify_argument(&args(&[
                "app",
                "--verify-patch",
                "p",
                "96000",
                "--list-midi"
            ]))
            .is_err()
        );
        let osc = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::Sine)
            .unwrap();
        let sink = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::StereoOutput)
            .unwrap();
        let mut raw = serde_json::json!({"schema":"signalweft.patch","version":1,"metadata":{"name":"Numeric","tags":[]},"patch":{"next":3,"nodes":[{"id":1,"code":osc,"x":1,"y":2},{"id":2,"code":sink,"x":3,"y":4}],"cables":[{"from":1,"out":0,"to":2,"in":0,"gain":0.5}],"macros":[{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]}],"automation":[]}});
        let d = decode(&raw.to_string()).unwrap();
        let one = verify(&d, 48000).unwrap();
        assert_eq!(one, verify(&d, 48000).unwrap());
        assert!(one.contains("4096 frames"));
        assert_ne!(one, verify(&d, 96000).unwrap());
        raw["patch"]["nodes"][0]["hz"] = serde_json::json!(440.);
        assert!(verify(&decode(&raw.to_string()).unwrap(), 48000).is_err());
    }
}

pub fn open_argument(args: &[OsString]) -> Result<Option<PathBuf>> {
    if !args.iter().skip(1).any(|a| a == "--open-patch") {
        return Ok(None);
    }
    if args.len() != 3 || args[1] != "--open-patch" || args[2].is_empty() {
        return Err("Usage: signalweft-desktop --open-patch PATH (exclusive)".into());
    }
    Ok(Some(PathBuf::from(&args[2])))
}
