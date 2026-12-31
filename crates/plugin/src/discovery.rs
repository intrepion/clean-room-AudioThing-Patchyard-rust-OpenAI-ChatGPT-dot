//! Bounded, inert inspection of explicitly selected plugin directories.
//! A binary header identifies a candidate, never proves a CLAP implementation.
//! No library loading, child processes, default paths, or recursive traversal.
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

const HEADER_LIMIT: usize = 4096;
const MAX_ENTRIES: usize = 512;
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryKind {
    ElfArm64,
    ElfX64,
    PeArm64,
    PeX64,
    MachArm64,
    MachX64,
    MachUniversalUnverified,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub path: PathBuf,
    pub kind: BinaryKind,
    pub bytes: u64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discovery {
    pub candidates: Vec<Candidate>,
    pub skipped: usize,
    pub limited: bool,
}
fn u16le(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        b.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}
fn u32le(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        b.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}
pub fn inspect_header(b: &[u8]) -> Option<BinaryKind> {
    if b.starts_with(b"\x7fELF\x02\x01\x01") && b.len() >= 64 && u16le(b, 16)? == 3 {
        return match u16le(b, 18)? {
            183 => Some(BinaryKind::ElfArm64),
            62 => Some(BinaryKind::ElfX64),
            _ => None,
        };
    }
    if b.starts_with(b"MZ") {
        let at = u32le(b, 60)? as usize;
        if b.get(at..at.checked_add(4)?)? != b"PE\0\0" {
            return None;
        }
        let optional = u16le(b, at.checked_add(20)?)?;
        let flags = u16le(b, at.checked_add(22)?)?;
        if flags & 0x2000 == 0 || optional < 2 || u16le(b, at.checked_add(24)?)? != 0x20b {
            return None;
        }
        return match u16le(b, at.checked_add(4)?)? {
            0xaa64 => Some(BinaryKind::PeArm64),
            0x8664 => Some(BinaryKind::PeX64),
            _ => None,
        };
    }
    if b.starts_with(b"\xcf\xfa\xed\xfe") && b.len() >= 32 && matches!(u32le(b, 12)?, 6 | 8) {
        return match u32le(b, 4)? {
            0x0100000c => Some(BinaryKind::MachArm64),
            0x01000007 => Some(BinaryKind::MachX64),
            _ => None,
        };
    }
    // FAT headers are recognized but their slices are not inspected or trusted.
    if (b.starts_with(b"\xca\xfe\xba\xbe") || b.starts_with(b"\xca\xfe\xba\xbf")) && b.len() >= 8 {
        let count = u32::from_be_bytes(b[4..8].try_into().ok()?);
        let stride = if b[3] == 0xbe { 20 } else { 32 };
        if (1..=32).contains(&count) && b.len() >= 8 + count as usize * stride {
            return Some(BinaryKind::MachUniversalUnverified);
        }
    }
    None
}
fn candidate(root: &Path, path: &Path) -> io::Result<Option<Candidate>> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return Ok(None);
    }
    let canonical = path.canonicalize()?;
    if canonical.parent() != Some(root) {
        return Ok(None);
    }
    let mut bytes = [0u8; HEADER_LIMIT];
    let mut file = File::open(&canonical)?.take(HEADER_LIMIT as u64);
    let mut filled = 0;
    while filled < bytes.len() {
        let n = file.read(&mut bytes[filled..])?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    Ok(inspect_header(&bytes[..filled]).map(|kind| Candidate {
        path: canonical,
        kind,
        bytes: meta.len(),
    }))
}
/// Inspect only direct .clap files in the selected real directory.
/// Symlinks, nested bundles, oversized files, and unrecognized formats are
/// skipped; callers must not interpret a match as authorization to execute.
pub fn discover(root: &Path) -> io::Result<Discovery> {
    if !fs::symlink_metadata(root)?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "real directory required",
        ));
    }
    let canonical = root.canonicalize()?;
    let mut result = Discovery {
        candidates: Vec::new(),
        skipped: 0,
        limited: false,
    };
    for (index, entry) in fs::read_dir(&canonical)?.enumerate() {
        if index == MAX_ENTRIES {
            result.limited = true;
            break;
        }
        let Ok(entry) = entry else {
            result.skipped += 1;
            continue;
        };
        let path = entry.path();
        if !path
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case("clap"))
        {
            continue;
        }
        match candidate(&canonical, &path) {
            Ok(Some(c)) => result.candidates.push(c),
            _ => result.skipped += 1,
        }
    }
    result.candidates.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn elf(machine: u16) -> [u8; 64] {
        let mut b = [0; 64];
        b[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        b[16..18].copy_from_slice(&3u16.to_le_bytes());
        b[18..20].copy_from_slice(&machine.to_le_bytes());
        b
    }
    #[test]
    fn independent_header_fixtures_and_truncation() {
        assert_eq!(inspect_header(&elf(183)), Some(BinaryKind::ElfArm64));
        assert_eq!(inspect_header(&elf(62)), Some(BinaryKind::ElfX64));
        assert_eq!(inspect_header(&elf(3)), None);
        let mut pe = [0; 128];
        pe[..2].copy_from_slice(b"MZ");
        pe[60..64].copy_from_slice(&64u32.to_le_bytes());
        pe[64..68].copy_from_slice(b"PE\0\0");
        pe[68..70].copy_from_slice(&0xaa64u16.to_le_bytes());
        pe[84..86].copy_from_slice(&2u16.to_le_bytes());
        pe[86..88].copy_from_slice(&0x2000u16.to_le_bytes());
        pe[88..90].copy_from_slice(&0x20bu16.to_le_bytes());
        assert_eq!(inspect_header(&pe), Some(BinaryKind::PeArm64));
        pe[68..70].copy_from_slice(&0x8664u16.to_le_bytes());
        assert_eq!(inspect_header(&pe), Some(BinaryKind::PeX64));
        let mut mach = [0; 32];
        mach[..4].copy_from_slice(b"\xcf\xfa\xed\xfe");
        mach[4..8].copy_from_slice(&0x0100000cu32.to_le_bytes());
        mach[12..16].copy_from_slice(&8u32.to_le_bytes());
        assert_eq!(inspect_header(&mach), Some(BinaryKind::MachArm64));
        mach[4..8].copy_from_slice(&0x01000007u32.to_le_bytes());
        assert_eq!(inspect_header(&mach), Some(BinaryKind::MachX64));
        for n in 0..90 {
            if n < 64 {
                assert_eq!(inspect_header(&elf(183)[..n]), None);
            }
            assert_eq!(inspect_header(&pe[..n]), None);
        }
        let mut universal = [0; 28];
        universal[..4].copy_from_slice(b"\xca\xfe\xba\xbe");
        universal[7] = 1;
        assert_eq!(
            inspect_header(&universal),
            Some(BinaryKind::MachUniversalUnverified)
        );
        assert_eq!(inspect_header(&universal[..8]), None);
    }
    #[test]
    fn discovery_is_bounded_and_never_executes_files() {
        let root =
            std::env::temp_dir().join(format!("signalweft-discovery-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(root.clone());
        fs::write(root.join("a.clap"), elf(62)).unwrap();
        fs::write(root.join("b.CLAP"), elf(183)).unwrap();
        fs::write(root.join("not-a-plugin.clap"), b"#!/bin/sh\nexit 99").unwrap();
        fs::write(root.join("ignored.so"), elf(62)).unwrap();
        fs::create_dir(root.join("nested.clap")).unwrap();
        fs::write(root.join("nested.clap/inside.clap"), elf(62)).unwrap();
        let big = File::create(root.join("too-large.clap")).unwrap();
        big.set_len(MAX_FILE_BYTES + 1).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("a.clap"), root.join("link.clap")).unwrap();
        let result = discover(&root).unwrap();
        assert_eq!(result.candidates.len(), 2);
        assert!(result.skipped >= 3 && !result.limited);
        assert_eq!(result.candidates[0].kind, BinaryKind::ElfX64);
        assert!(discover(&root.join("a.clap")).is_err());
        for n in 0..MAX_ENTRIES {
            fs::write(root.join(format!("ignored-{n}")), []).unwrap();
        }
        assert!(discover(&root).unwrap().limited);
    }
}
