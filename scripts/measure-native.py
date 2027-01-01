#!/usr/bin/env python3
"""Serial uninstrumented first-party Linux desktop headless benchmark."""
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time

root=Path(__file__).resolve().parent.parent
meta=json.loads(subprocess.check_output(["cargo","metadata","--locked","--no-deps","--format-version","1"],cwd=root))
exe=Path(meta["target_directory"])/"release"/"signalweft-desktop"
assert exe.is_file()
print(f"Binary bytes: {exe.stat().st_size}; CPU ticks/sec: {os.sysconf('SC_CLK_TCK')}",flush=True)
for i in range(3):
    with tempfile.TemporaryFile() as output:
        started=time.perf_counter()
        pid=os.posix_spawn(str(exe),[str(exe),"--bench-headless"],os.environ,file_actions=[(os.POSIX_SPAWN_DUP2,output.fileno(),1),(os.POSIX_SPAWN_DUP2,output.fileno(),2)])
        while True:
            child,status,usage=os.wait4(pid,os.WNOHANG)
            if child:break
            if time.perf_counter()-started>45:
                os.kill(pid,signal.SIGKILL);os.waitpid(pid,0);raise RuntimeError("Own benchmark process timed out")
            time.sleep(.01)
        elapsed=time.perf_counter()-started
        output.seek(0);report=output.read(64*1024).decode(errors="replace");print(report,end="")
        assert os.waitstatus_to_exitcode(status)==0 and "headless completed frame" in report
        print(f"Run {i+1}: wall {elapsed:.3f}s, CPU {usage.ru_utime+usage.ru_stime:.3f}s, peak RSS {usage.ru_maxrss} KiB",flush=True)
