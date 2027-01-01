#!/usr/bin/env python3
"""Time the exact first eight semantic mutants in independent temporary builds."""
from pathlib import Path
import subprocess,time,os,sys,shutil,tempfile
repo=Path(__file__).resolve().parent.parent
if shutil.disk_usage(tempfile.gettempdir()).free < 512*1024*1024:
    sys.exit('Choose a private disk-backed TMPDIR with at least 512 MiB free.')
script=repo/'scripts/dsp-mutations.py'
source=script.read_text()
anchor='with tempfile.TemporaryDirectory(prefix="signalweft-dsp-mutations-") as tmp:'
assert source.count(anchor)==1
source=source.replace(anchor,'mutants=mutants[:8]\n'+anchor)
command=[sys.executable,'-c',f'__file__={str(script)!r}\n'+source]
for incremental in ('0','1'):
 before=time.monotonic()
 run=subprocess.run(command,cwd=repo,env=dict(os.environ,CARGO_INCREMENTAL=incremental),capture_output=True,text=True,timeout=180)
 seconds=time.monotonic()-before
 print(f'Incremental={incremental} time={seconds:.3f}s',flush=True)
 print(run.stdout,flush=True)
 if run.returncode or 'Killed 8/8' not in run.stdout:
  sys.exit(run.stderr or run.stdout)
