//! Explicit local patch inspection. No device or window initialization.
use signalweft_dsp::plan::RenderPlan;
use signalweft_patch_format::{MAX_PATCH_BYTES, ValidatedPatch, compile_timeline, decode};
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
    let supported = if doc.nodes().len() <= crate::editor::MAX_NATIVE_NODES
        && crate::editor::Editor::from_patch(doc).is_ok()
    {
        "supported native authored patch candidate at 48 kHz"
    } else {
        "not fully supported by native editor"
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
        .build_topology(
            crate::editor::MAX_NATIVE_NODES,
            signalweft_patch_format::NATIVE_PORTABLE_FEATURES,
        )
        .map_err(|e| format!("Native patch capability check: {e:?}"))?;
    let settings = doc.scalar_settings(&prepared.ids)?;
    let mut a = compile_timeline(
        &prepared.rack,
        &settings,
        &prepared.ids,
        &doc.timeline(),
        rate,
    )?;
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
        assert!(verify(&decode(&raw.to_string()).unwrap(), 48000).is_ok());
    }
}

pub fn open_argument(args: &[OsString]) -> Result<Option<(PathBuf, Option<PathBuf>)>> {
    if !args.iter().skip(1).any(|a| a == "--open-patch") {
        return Ok(None);
    }
    if args.len() == 3 && args[1] == "--open-patch" && !args[2].is_empty() {
        return Ok(Some((PathBuf::from(&args[2]), None)));
    }
    if args.len() == 5
        && args[1] == "--open-patch"
        && !args[2].is_empty()
        && args[3] == "--output-patch"
        && !args[4].is_empty()
    {
        return Ok(Some((
            PathBuf::from(&args[2]),
            Some(PathBuf::from(&args[4])),
        )));
    }
    Err("Usage: signalweft-desktop --open-patch PATH [--output-patch NEW_PATH]".into())
}

/// Write exclusively to a caller-selected new destination. A completed file
/// is linked atomically into place; environments without same-directory hard
/// links reject rather than exposing a partial or overwriting a file.
pub fn save_new(path: &Path, editor: &crate::editor::Editor) -> Result<()> {
    save_new_after_stage(path, editor, |_| Ok(()))
}
fn save_new_after_stage(
    path: &Path,
    editor: &crate::editor::Editor,
    before_publish: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<()> {
    use std::{
        fs::OpenOptions,
        io::Write,
        sync::atomic::{AtomicU64, Ordering},
    };
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let text = encode_editor(editor)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if path.file_name().is_none() {
        return Err("Choose a new file destination".into());
    }
    // Create exactly one private temporary file in the destination directory.
    for _ in 0..16 {
        let temp = parent.join(format!(
            ".signalweft-{}-{}.tmp",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        };
        let result = (|| -> std::io::Result<()> {
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            drop(file);
            before_publish(&temp)?;
            std::fs::hard_link(&temp, path)
        })();
        let _ = std::fs::remove_file(&temp);
        return Ok(result?);
    }
    Err("Temporary save path unavailable".into())
}
pub fn save_argument(args: &[OsString]) -> Result<Option<(PathBuf, PathBuf)>> {
    if !args.iter().skip(1).any(|a| a == "--save-patch") {
        return Ok(None);
    }
    if args.len() != 4 || args[1] != "--save-patch" || args[2].is_empty() || args[3].is_empty() {
        return Err("Usage: signalweft-desktop --save-patch INPUT NEW_OUTPUT (exclusive)".into());
    }
    Ok(Some((PathBuf::from(&args[2]), PathBuf::from(&args[3]))))
}
#[cfg(test)]
mod save_tests {
    use super::*;
    #[test]
    fn destination_created_after_staging_is_never_overwritten() {
        let folder = std::env::temp_dir().join(format!(
            "signalweft-save-after-stage-{}",
            std::process::id()
        ));
        std::fs::create_dir(&folder).unwrap();
        let test = (|| -> Result<()> {
            let editor = crate::editor::Editor::default();
            let path = folder.join("contested.json");
            let winner = b"independent numeric sentinel";
            let result = save_new_after_stage(&path, &editor, |stage| {
                assert_eq!(read_patch(stage).unwrap().nodes().len(), 2);
                assert!(!path.exists());
                std::fs::write(&path, winner)
            });
            assert!(result.is_err());
            assert_eq!(std::fs::read(&path)?, winner);
            assert_eq!(std::fs::read_dir(&folder)?.count(), 1);
            Ok(())
        })();
        std::fs::remove_dir_all(folder).unwrap();
        test.unwrap();
    }
    #[test]
    fn explicit_save_is_complete_non_overwriting_and_preserves_identity() {
        let folder =
            std::env::temp_dir().join(format!("signalweft-save-test-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let test = (|| -> Result<()> {
            let editor = crate::editor::Editor::default();
            let path = folder.join("new.json");
            save_new(&path, &editor)?;
            let original = std::fs::read(&path)?;
            let doc = read_patch(&path)?;
            assert_eq!(doc.nodes().len(), 2);
            assert!(save_new(&path, &editor).is_err());
            assert_eq!(std::fs::read(&path)?, original);
            assert_eq!(std::fs::read_dir(&folder)?.count(), 1);
            Ok(())
        })();
        std::fs::remove_dir_all(folder).unwrap();
        test.unwrap();
    }
}

#[cfg(test)]
mod native_portable_roundtrip_tests {
    use super::*;
    use signalweft_dsp::rack::ModuleKind;
    fn code(kind: ModuleKind) -> usize {
        ModuleKind::ALL.iter().position(|k| *k == kind).unwrap()
    }
    fn fixture() -> serde_json::Value {
        serde_json::json!({"schema":"signalweft.patch","version":1,"metadata":{"name":"Numerical roundtrip","tags":["local"]},"patch":{"next":100,"nodes":[
   {"id":11,"code":code(ModuleKind::Constant),"x":0,"y":0,"controls":{"4":0.5}},
   {"id":19,"code":code(ModuleKind::Gain),"x":100,"y":90,"controls":{"2":0.5},"bypassed":false},
   {"id":31,"code":code(ModuleKind::MidiMono),"x":8192,"y":200,"controls":{"736":60,"737":440},"tuning":"Numeric\n3\n200.0\n700.0\n2","keyMap":"0 x 2"},
   {"id":77,"code":code(ModuleKind::StereoOutput),"x":600,"y":8192}],
   "cables":[{"from":11,"out":0,"to":19,"in":0,"gain":-0.5,"color":"mint","label":"Numeric route"},{"from":19,"out":0,"to":77,"in":0},{"from":31,"out":1,"to":77,"in":1}],
   "macros":[{"value":0.5,"mappings":[{"id":19,"parameter":2,"from":0.0,"to":1.0,"curve":"linear","invert":false}]},{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]}],
   "automation":[{"slot":0,"seconds":0.001,"value":0.25}],
   "transport":{"bpm":120,"playing":true,"changes":[{"ms":2,"bpm":180}]},
   "midi":[{"id":31,"ms":1,"status":144,"a":60,"b":100,"length":3,"time":{"numerator":500000,"ppq":480}},{"id":31,"ms":1,"status":128,"a":60,"b":0,"length":3,"time":{"numerator":520000,"ppq":480}}]}})
    }
    #[test]
    fn supported_native_portable_patch_reexports_exact_canonical_state_and_replays_identically() {
        let folder = std::env::temp_dir().join(format!(
            "signalweft-native-roundtrip-{}",
            std::process::id()
        ));
        std::fs::create_dir(&folder).unwrap();
        let test = (|| -> Result<()> {
            let source = fixture();
            let original = decode(&source.to_string())?;
            let editor = crate::editor::Editor::from_patch(&original)?;
            let first = folder.join("first.json");
            save_new(&first, &editor)?;
            let reopened = read_patch(&first)?;
            assert_eq!(reopened.features(), original.features());
            assert_eq!(reopened.timeline(), original.timeline());
            assert_eq!(reopened.metadata(), original.metadata());
            assert_eq!(reopened.next(), 100);
            assert_eq!(
                reopened
                    .nodes()
                    .iter()
                    .find(|n| n.id == 31)
                    .unwrap()
                    .key_map
                    .as_deref(),
                Some("0 x 2")
            );
            assert!(
                reopened
                    .cables()
                    .iter()
                    .any(|e| e.label.as_deref() == Some("Numeric route") && e.gain == Some(-0.5))
            );
            let second = folder.join("second.json");
            save_new(&second, &crate::editor::Editor::from_patch(&reopened)?)?;
            assert_eq!(std::fs::read(first)?, std::fs::read(second)?);
            for rate in [44100, 48000, 96000] {
                assert_eq!(verify(&original, rate)?, verify(&reopened, rate)?);
            }
            Ok(())
        })();
        std::fs::remove_dir_all(folder).unwrap();
        test.unwrap();
    }
    #[test]
    fn asset_and_group_fields_are_reported_but_never_silently_discarded() {
        let mut source = fixture();
        source["patch"]["nodes"].as_array_mut().unwrap().push(serde_json::json!({"id":80,"code":code(ModuleKind::SamplePlayer),"x":12,"y":12,"asset":{"sha256":"0".repeat(64),"bytes":44}}));
        let doc = decode(&source.to_string()).unwrap();
        assert!(inspect(&doc).unwrap().contains("Asset"));
        assert!(crate::editor::Editor::from_patch(&doc).is_err());
        assert!(verify(&doc, 48000).is_err());
        let mut source = fixture();
        source["patch"]["groups"] =
            serde_json::json!([{"name":"Group","nodes":[11,19],"collapsed":false}]);
        let doc = decode(&source.to_string()).unwrap();
        assert!(crate::editor::Editor::from_patch(&doc).is_err());
    }
}

pub fn encode_editor(editor: &crate::editor::Editor) -> Result<String> {
    let identity = &editor.portable;
    let text = signalweft_patch_format::encode_timeline(
        &editor.rack,
        &identity.coordinates,
        &identity.ids,
        identity.next,
        &identity.metadata,
        &identity.scalars,
        &identity.timeline,
    )?;
    Ok(signalweft_patch_format::encode_presentation(
        &text,
        &identity.ids,
        &identity.presentation,
    )?)
}
/// Explicit alternate filename under the caller-selected output directory.
/// Each attempt remains atomic/non-overwriting, even if another process races.
pub fn save_revision(base: &Path, editor: &crate::editor::Editor) -> Result<PathBuf> {
    let stem = base.file_stem().ok_or("Choose a filename")?;
    for n in 1..=99 {
        let mut name = stem.to_os_string();
        name.push(format!("-{n}"));
        if let Some(ext) = base.extension() {
            name.push(".");
            name.push(ext);
        }
        let path = base.with_file_name(name);
        match save_new(&path, editor) {
            Ok(()) => return Ok(path),
            Err(e)
                if e.downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::AlreadyExists) =>
            {
                continue;
            }
            Err(e) => return Err(e),
        }
    }
    Err("No unused revision filename; select another output path".into())
}
/// Read/validate candidate before replacing the current stopped editor.
pub fn reload_editor(editor: &mut crate::editor::Editor, path: &Path, discard: bool) -> Result<()> {
    if editor.dirty() && !discard {
        return Err("Unsaved edits. Save a new file or explicitly Shift+F5 to discard.".into());
    }
    let next = crate::editor::Editor::from_patch(&read_patch(path)?)?;
    *editor = next;
    Ok(())
}
#[cfg(test)]
mod dirty_revision_tests {
    use super::*;
    #[test]
    fn dirty_state_follows_authored_history_and_reload_prevents_implicit_discard() {
        let folder =
            std::env::temp_dir().join(format!("signalweft-revision-test-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let test = (|| -> Result<()> {
            let mut editor = crate::editor::Editor::default();
            assert!(!editor.dirty());
            let base = folder.join("patch.json");
            save_new(&base, &editor)?;
            let first = std::fs::read(&base)?;
            editor.selected = Some(editor.portable.ids[&1]);
            assert!(editor.adjust_control(1, false));
            assert!(editor.dirty());
            assert!(reload_editor(&mut editor, &base, false).is_err());
            assert!(editor.dirty());
            assert!(editor.undo());
            assert!(!editor.dirty());
            assert!(editor.redo());
            assert!(editor.dirty());
            assert!(save_new(&base, &editor).is_err());
            let revision = save_revision(&base, &editor)?;
            assert_eq!(revision.file_name().unwrap(), "patch-1.json");
            assert_eq!(std::fs::read(&base)?, first);
            editor.mark_clean();
            assert!(!editor.dirty());
            editor.selected = Some(editor.portable.ids[&1]);
            assert!(editor.adjust_control(1, false));
            assert!(reload_editor(&mut editor, &revision, true).is_ok());
            assert!(!editor.dirty());
            let invalid = folder.join("invalid.json");
            std::fs::write(&invalid, "invalid")?;
            assert!(reload_editor(&mut editor, &invalid, false).is_err());
            assert!(!editor.dirty());
            Ok(())
        })();
        std::fs::remove_dir_all(folder).unwrap();
        test.unwrap();
    }
}
