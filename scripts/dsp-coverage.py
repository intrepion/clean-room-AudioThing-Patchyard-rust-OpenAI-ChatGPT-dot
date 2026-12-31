#!/usr/bin/env python3
"""Isolated LLVM DSP coverage. Uses installed compiler-matched llvm-tools only."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

parser=argparse.ArgumentParser()
parser.add_argument("--toolchain",default="1.100.1")
parser.add_argument("--branch",action="store_true")
parser.add_argument("--min-line",type=float,default=0)
parser.add_argument("--min-branch",type=float,default=0)
args=parser.parse_args()
root=Path(__file__).resolve().parent.parent
def output(cmd,**kwargs):return subprocess.check_output(cmd,cwd=root,text=True,**kwargs).strip()
rustc=["rustc","+"+args.toolchain]
host=next(l.split(": ",1)[1] for l in output(rustc+["-vV"]).splitlines() if l.startswith("host:"))
tools=Path(output(rustc+["--print","sysroot"]))/"lib/rustlib"/host/"bin"
with tempfile.TemporaryDirectory(prefix="signalweft-dsp-coverage-") as temp:
    tmp=Path(temp)
    env=dict(os.environ,CARGO_TARGET_DIR=str(tmp/"target"),
             LLVM_PROFILE_FILE=str(tmp/"%p-%m.profraw"),
             RUSTFLAGS="-C instrument-coverage"+(" -Z coverage-options=branch" if args.branch else ""),
             CARGO_PROFILE_DEV_DEBUG="0",CARGO_BUILD_JOBS="4")
    result=output(["cargo","+"+args.toolchain,"test","--locked","-p","signalweft-dsp","--lib","--test","properties","--message-format=json"],env=env)
    executables=[]
    for line in result.splitlines():
        try: item=json.loads(line)
        except json.JSONDecodeError:continue
        if item.get("reason")=="compiler-artifact" and item.get("executable") and item["profile"]["test"]:
            executables.append(item["executable"])
    assert len(executables)==2,executables
    profiles=list(tmp.glob("*.profraw"));assert profiles
    merged=tmp/"merged.profdata"
    subprocess.run([str(tools/"llvm-profdata"),"merge","-sparse",*[str(p) for p in profiles],"-o",str(merged)],check=True)
    cmd=[str(tools/"llvm-cov"),"export","-summary-only",f"-instr-profile={merged}",executables[0]]
    for exe in executables[1:]:cmd+=["-object",exe]
    report=json.loads(output(cmd))
    files=[f for f in report["data"][0]["files"] if "/crates/dsp/src/" in f["filename"]]
    assert files
    for metric,minimum in (("lines",args.min_line),("branches",args.min_branch)):
        count=sum(f["summary"].get(metric,{}).get("count",0) for f in files)
        covered=sum(f["summary"].get(metric,{}).get("covered",0) for f in files)
        if not count:
            if minimum>0 or (metric=="branches" and args.branch):raise SystemExit(f"No {metric} recorded")
            continue
        pct=100*covered/count
        print(f"DSP src {metric}: {covered}/{count} ({pct:.2f}%), including embedded unit test bodies")
        if pct<minimum:raise SystemExit(f"{metric} coverage fell below {minimum}%")
    print("Lowest line coverage files:")
    for f in sorted(files,key=lambda f:f["summary"]["lines"]["percent"])[:8]:
        l=f["summary"]["lines"]; print(f"{Path(f['filename']).name}: {l['covered']}/{l['count']} ({l['percent']:.2f}%)")
