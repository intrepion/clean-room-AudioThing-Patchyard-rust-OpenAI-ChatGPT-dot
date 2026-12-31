#!/usr/bin/env python3
"""Verify private Rust mobile archive object formats, platform tags, and C ABI."""
import hashlib
import json
from pathlib import Path
import plistlib
import re
import struct
import subprocess
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parent.parent
meta = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=root))
target = Path(meta["target_directory"])
version = next(p["version"] for p in meta["packages"] if p["name"] == "signalweft-mobile")
manifest = ET.parse(root / "mobile/android/src/main/AndroidManifest.xml").getroot()
assert not manifest.findall("uses-permission")
ns = "{http://schemas.android.com/apk/res/android}"
assert manifest.find("application/activity").get(ns + "name") == ".RackActivity"
info = plistlib.loads((root / "mobile/ios/Info.plist").read_bytes())
assert info["CFBundleIdentifier"] == "com.intrepion.signalweft"
assert "NSMicrophoneUsageDescription" not in info
for triple, expected in (
    ("aarch64-linux-android", 183),
    ("x86_64-linux-android", 62),
    ("aarch64-apple-ios", 2),
    ("aarch64-apple-ios-sim", 7),
):
    archive = target / triple / "release/libsignalweft_mobile.a"
    members = subprocess.check_output(["llvm-ar", "t", archive], text=True).splitlines()
    member = next(m for m in members if m.startswith("signalweft_mobile-") and m.endswith(".o"))
    obj = subprocess.check_output(["llvm-ar", "p", archive, member])
    if "android" in triple:
        assert obj[:6] == b"\x7fELF\x02\x01" and struct.unpack_from("<H", obj, 18)[0] == expected
        prefix = ""
    else:
        assert obj[:4] == b"\xcf\xfa\xed\xfe" and struct.unpack_from("<I", obj, 4)[0] == 0x100000C
        pos = 32
        platforms = set()
        for _ in range(struct.unpack_from("<I", obj, 16)[0]):
            cmd, size = struct.unpack_from("<II", obj, pos)
            assert size >= 8 and pos + size <= len(obj)
            if cmd == 0x32:  # LC_BUILD_VERSION
                platforms.add(struct.unpack_from("<I", obj, pos + 8)[0])
            elif cmd == 0x25:  # LC_VERSION_MIN_IPHONEOS used by device objects
                platforms.add(2)
            pos += size
        assert platforms == {expected}, (triple, platforms)
        prefix = "_"
    symbols = (archive.parent / "signalweft-symbols.txt").read_text()
    for name in ("sw_create", "sw_destroy", "sw_clear", "sw_connect", "sw_render_interleaved", "sw_render_planar"):
        assert re.search(r" T " + prefix + name + r"$", symbols, re.M), (triple, name)
    print(f"{triple}: {archive.stat().st_size} bytes; SHA256 {hashlib.file_digest(archive.open('rb'), 'sha256').hexdigest()}")
print(f"v{version}: 4 Rust archives verified; Android APK and iOS SDK link/device verification remain separate.")
