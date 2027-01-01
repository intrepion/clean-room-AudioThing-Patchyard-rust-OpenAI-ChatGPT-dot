#!/usr/bin/env python3
"""Measure first-party fixed-effect release fixture without physical I/O."""
import json
import os
from pathlib import Path
import subprocess
import time
root=Path(__file__).resolve().parent.parent
meta=json.loads(subprocess.check_output(["cargo","metadata","--locked","--no-deps","--format-version","1"],cwd=root))
target=Path(meta["target_directory"])/"release"
binary=target/"libsignalweft_plugin.so"
probe=target/"examples"/"fixed_effect_bench"
assert binary.is_file() and probe.is_file()
print("CLAP shared library bytes:",binary.stat().st_size,flush=True)
for i in range(3):
    started=time.perf_counter()
    pid=os.posix_spawn(str(probe),[str(probe)],os.environ)
    _,status,usage=os.wait4(pid,0)
    assert os.waitstatus_to_exitcode(status)==0
    print(f"Run {i+1}: wall {time.perf_counter()-started:.3f}s, CPU {usage.ru_utime+usage.ru_stime:.3f}s, peak RSS {usage.ru_maxrss} KiB",flush=True)
