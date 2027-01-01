#!/usr/bin/env python3
"""Measure uninstrumented examples built by Cargo; no device or recording."""
import json
import os
from pathlib import Path
import subprocess
import sys
import time

root=Path(__file__).resolve().parent.parent
meta=json.loads(subprocess.check_output(["cargo","metadata","--locked","--no-deps","--format-version","1"],cwd=root))
target=Path(meta["target_directory"])/"release"/"examples"
if sys.argv[1:] not in ([],["--wide"]):
    raise SystemExit("Usage: measure-release.py [--wide]")
names=("wide_bench",)*3 if sys.argv[1:] else ("graph_bench","large_render")
for name in names:
    executable=target/name
    if not executable.is_file():raise SystemExit(f"Build release example {name} first")
    started=time.perf_counter()
    pid=os.posix_spawn(str(executable),[str(executable)],os.environ)
    _,status,usage=os.wait4(pid,0)
    elapsed=time.perf_counter()-started
    if os.waitstatus_to_exitcode(status)!=0:raise SystemExit(f"{name} failed")
    print(f"{name}: wall {elapsed:.3f} s, CPU {(usage.ru_utime+usage.ru_stime):.3f} s, peak RSS {usage.ru_maxrss} KiB",flush=True)
