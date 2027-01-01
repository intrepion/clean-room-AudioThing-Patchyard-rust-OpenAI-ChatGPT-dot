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
