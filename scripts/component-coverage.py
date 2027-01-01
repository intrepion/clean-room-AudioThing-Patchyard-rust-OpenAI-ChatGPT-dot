#!/usr/bin/env python3
"""Per-component source coverage using installed matching nightly tools.

Each group builds in a disposable disk-backed workspace. Only first-party
Rust crate compilation is instrumented; uninstrumented dependencies are not
attributed to Signalweft. No device, window, or external service is opened.
"""
import argparse,json,os,shutil,subprocess,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
GROUPS={
 "format":(["-p","signalweft-patch-format"],["patch-format"]),
 "service":(["-p","signalweft-patch-service"],["patch-service"]),
 "mobile":(["-p","signalweft-mobile"],["mobile-ffi"]),
 "plugin":(["-p","signalweft-plugin","--features","clap,portable-patch"],["plugin"]),
 "wasm":(["-p","signalweft-wasm"],["wasm"]),
 "desktop":(["-p","signalweft-desktop"],["desktop"]),
}
def run(group,toolchain):
    select,components=GROUPS[group]
    def output(cmd,**kw):return subprocess.check_output(cmd,cwd=ROOT,text=True,**kw)
    rustc=["rustc","+"+toolchain]
    host=next(l.split(": ",1)[1] for l in output(rustc+["-vV"]).splitlines() if l.startswith("host:"))
    tools=Path(output(rustc+["--print","sysroot"]).strip())/"lib/rustlib"/host/"bin"
    if shutil.disk_usage(Path.home()).free < 4*1024**3:raise RuntimeError("Insufficient space for isolated instrumented component build")
    with tempfile.TemporaryDirectory(prefix="signalweft-component-cov-") as temp:
        tmp=Path(temp);wrapper=tmp/"rustc-wrapper.py"
        wrapper.write_text("""#!/usr/bin/env python3
import os,sys
args=sys.argv[1:]
name=args[args.index('--crate-name')+1] if '--crate-name' in args else ''
if name.startswith('signalweft_') or any('/crates/' in arg or arg.startswith('crates/') for arg in args if arg.endswith('.rs')):
    args+=['-C','instrument-coverage','-Z','coverage-options=branch']
os.execv(args[0],args)
""")
        wrapper.chmod(0o755)
        env=dict(os.environ,CARGO_TARGET_DIR=str(tmp/"target"),LLVM_PROFILE_FILE=str(tmp/"%p-%m.profraw"),RUSTC_WRAPPER=str(wrapper),CARGO_PROFILE_DEV_DEBUG="0",CARGO_INCREMENTAL="0",CARGO_BUILD_JOBS="4")
        env.pop("RUSTFLAGS",None)
        targets=["--bins","--tests"] if group=="desktop" else ["--lib","--bins","--tests"]
        raw=output(["cargo","+"+toolchain,"test","--locked",*select,*targets,"--message-format=json"],env=env)
        executables=[]
        for line in raw.splitlines():
            try:item=json.loads(line)
            except json.JSONDecodeError:continue
            if item.get("reason")=="compiler-artifact" and item.get("executable") and item["profile"]["test"]:executables.append(item["executable"])
        profiles=list(tmp.glob("*.profraw"))
        if not executables or not profiles:raise RuntimeError("No component coverage data")
        merged=tmp/"coverage.profdata"
        subprocess.run([str(tools/"llvm-profdata"),"merge","-sparse",*[str(p) for p in profiles],"-o",str(merged)],check=True)
        cmd=[str(tools/"llvm-cov"),"export","-summary-only",f"-instr-profile={merged}",executables[0]]
        for exe in executables[1:]:cmd+=["-object",exe]
        report=json.loads(output(cmd));rows={}
        for component in components:
            files=[f for f in report["data"][0]["files"] if f"/crates/{component}/src/" in f["filename"]]
            if not files:raise RuntimeError("No component source mapping: "+component)
            rows[component]={}
            for metric in ["lines","branches"]:
                count=sum(f["summary"].get(metric,{}).get("count",0) for f in files)
                covered=sum(f["summary"].get(metric,{}).get("covered",0) for f in files)
                if not count:raise RuntimeError("No source "+metric+": "+component)
                rows[component][metric]={"covered":covered,"total":count,"percent":100*covered/count}
        return rows
if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--group",choices=GROUPS,required=True)
    parser.add_argument("--toolchain",default="nightly-2026-12-16")
    parser.add_argument("--minimums",type=Path)
    args=parser.parse_args();rows=run(args.group,args.toolchain)
    print(json.dumps(rows,sort_keys=True,indent=2))
    if args.minimums:
        minimums=json.loads(args.minimums.read_text())
        for component,metrics in rows.items():
            for metric,data in metrics.items():
                if data["percent"]+1e-9<minimums[component][metric]:
                    raise SystemExit(f"{component} {metric} regression: {data['percent']:.2f}%")
