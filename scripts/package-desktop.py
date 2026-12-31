#!/usr/bin/env python3
"""Create a private Windows/macOS candidate; never sign, upload, or publish."""
from __future__ import annotations
import argparse
import hashlib
import json
import platform
from pathlib import Path
import struct
import subprocess
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parent.parent


def architecture(data: bytes) -> tuple[str, str]:
    """Validate narrow 64-bit PE or Mach-O. Universal binaries are not assumed."""
    if data[:2] == b"MZ" and len(data) >= 64:
        offset = struct.unpack_from("<I", data, 60)[0]
        if offset > len(data) - 26 or data[offset:offset + 4] != b"PE\0\0":
            raise ValueError("Invalid PE header")
        machine = struct.unpack_from("<H", data, offset + 4)[0]
        magic = struct.unpack_from("<H", data, offset + 24)[0]
        if magic == 0x20B and machine in (0x8664, 0xAA64):
            return "windows", "x86_64" if machine == 0x8664 else "aarch64"
    if data[:4] == b"\xcf\xfa\xed\xfe" and len(data) >= 32:
        cpu = struct.unpack_from("<I", data, 4)[0]
        if cpu in (0x01000007, 0x0100000C):
            return "macos", "x86_64" if cpu == 0x01000007 else "aarch64"
    raise ValueError("Unsupported or malformed desktop binary")


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def archive(path: Path, files: dict[str, bytes]) -> None:
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as z:
        for name, data in sorted(files.items()):
            info = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.create_system = 3
            info.external_attr = (0o100755 if name.startswith("signalweft-desktop") else 0o100644) << 16
            z.writestr(info, data)


def candidate(build: bool, gpu: bool) -> None:
    os_name = {"Windows": "windows", "Darwin": "macos"}.get(platform.system())
    arch = {"AMD64": "x86_64", "x86_64": "x86_64", "ARM64": "aarch64", "arm64": "aarch64", "aarch64": "aarch64"}.get(platform.machine())
    if not os_name or not arch:
        raise SystemExit("Windows or macOS 64-bit host required; use package-linux.sh on Linux.")
    metadata = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=ROOT))
    version = next(p["version"] for p in metadata["packages"] if p["name"] == "signalweft-desktop")
    target = Path(metadata["target_directory"])
    if build:
        subprocess.run(["cargo", "build", "--locked", "--release", "-p", "signalweft-desktop"], cwd=ROOT, check=True)
    binary_name = "signalweft-desktop.exe" if os_name == "windows" else "signalweft-desktop"
    binary = (target / "release" / binary_name).read_bytes()
    if architecture(binary) != (os_name, arch):
        raise SystemExit("Binary host architecture did not match the candidate.")
    files = {binary_name: binary, "LICENSE": (ROOT / "LICENSE").read_bytes(),
             "README.md": (ROOT / "docs/desktop.md").read_bytes(),
             "VERIFICATION.txt": f"{os_name}/{arch}: architecture checked; unsigned private candidate.\nNo physical audio/MIDI or GPU verification claimed by default.\n".encode()}
    files["SHA256SUMS"] = "".join(f"{digest(data)}  {name}\n" for name, data in sorted(files.items())).encode()
    out = target / "private-packages"
    out.mkdir(exist_ok=True)
    name = f"signalweft-{version}-{os_name}-{arch}.zip"
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        work = Path(tmp)
        staged = work / name
        archive(staged, files)
        with zipfile.ZipFile(staged) as z:
            if set(z.namelist()) != set(files) or any(z.read(k) != v for k, v in files.items()):
                raise SystemExit("Exact archive verification failed")
            z.extractall(work / "extracted")
        executable = work / "extracted" / binary_name
        executable.chmod(0o755)
        if gpu:
            subprocess.run([str(executable), "--verify-render"], check=True, timeout=30)
        print("Exact archive contents and architecture verified; GPU:", "headless passed" if gpu else "not tested")
        staged.replace(out / name)
    checksum = digest((out / name).read_bytes())
    (out / (name + ".sha256")).write_text(f"{checksum}  {name}\n", encoding="ascii")
    print(f"Private candidate: {name}, {(out / name).stat().st_size} bytes")


class PackagingTests(unittest.TestCase):
    def test_headers(self):
        for machine, arch in [(0x8664, "x86_64"), (0xAA64, "aarch64")]:
            pe = bytearray(128)
            pe[:2] = b"MZ"
            struct.pack_into("<I", pe, 60, 64)
            pe[64:68] = b"PE\0\0"
            struct.pack_into("<H", pe, 68, machine)
            struct.pack_into("<H", pe, 88, 0x20B)
            self.assertEqual(architecture(pe), ("windows", arch))
        for cpu, arch in [(0x01000007, "x86_64"), (0x0100000C, "aarch64")]:
            macho = b"\xcf\xfa\xed\xfe" + struct.pack("<I", cpu) + bytes(24)
            self.assertEqual(architecture(macho), ("macos", arch))
        for malformed in [b"MZ", b"\xcf\xfa\xed\xfe", b"ELF", bytes(128)]:
            with self.assertRaises(ValueError):
                architecture(malformed)

    def test_archive(self):
        with tempfile.TemporaryDirectory() as root:
            a, b = Path(root) / "a.zip", Path(root) / "b.zip"
            files = {"signalweft-desktop.exe": b"fixture", "SHA256SUMS": b"hash"}
            archive(a, files)
            archive(b, files)
            self.assertEqual(a.read_bytes(), b.read_bytes())
            with zipfile.ZipFile(a) as z:
                self.assertEqual(z.read("signalweft-desktop.exe"), b"fixture")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--use-built", action="store_true")
    parser.add_argument("--verify-render", action="store_true", help="Opt-in headless GPU readback; no audio devices")
    args = parser.parse_args()
    if args.self_test:
        unittest.main(argv=[__file__])
    else:
        candidate(not args.use_built, args.verify_render)
