#!/usr/bin/env python3
"""Read-only exact candidate source/lock and asset inventory checks."""
import argparse,hashlib,json,re,subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
def git(*args):return subprocess.check_output(["git",*args],cwd=ROOT)
def check(version,require_clean):
    if require_clean and git("status","--porcelain"):raise ValueError("Candidate worktree is not clean")
    files=git("ls-files","-z").decode().split("\0");files=[f for f in files if f]
    banned=re.compile(r"\.(wav|mp3|flac|ogg|aiff|aif|mp4|mid|midi|p12|pfx|pem|key)$",re.I)
    for f in files:
        if banned.search(f):raise ValueError("Unexpected tracked media or credential extension: "+f)
    needles=[rb"-----BEGIN [A-Z ]*PRIVATE KEY-----",rb"\bgh[pousr]_[A-Za-z0-9]{30,}\b",rb"\bAKIA[A-Z0-9]{16}\b",rb"\bgithub_pat_[A-Za-z0-9_]{30,}\b"]
    # Scan tracked source only; never read user's data, ignored files, or environment.
    for f in files:
        path=ROOT/f
        if not path.is_file() or path.is_symlink():raise ValueError("Unexpected tracked special member")
        if path.stat().st_size>4*1024*1024:raise ValueError("Unexpected oversized tracked file: "+f)
        raw=path.read_bytes()
        if any(re.search(n,raw) for n in needles):
            # The scanner itself contains pattern strings, never raw tokens.
            raise ValueError("Possible secret marker in tracked source: "+f)
    subprocess.run(["python3","scripts/verify-checkpoint.py",str(version)],cwd=ROOT,check=True)
    hashes={f:hashlib.sha256((ROOT/f).read_bytes()).hexdigest() for f in ["Cargo.lock","web/package-lock.json","LICENSE",".github/workflows/ci.yml",".github/workflows/pages.yml",".github/workflows/linux-candidates.yml"]}
    return {"commit":git("rev-parse","HEAD").decode().strip(),"tree":git("rev-parse","HEAD^{tree}").decode().strip(),"clean":not bool(git("status","--porcelain")),"milestone":version,"trackedFiles":len(files),"sha256":hashes}
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("milestone",type=int,choices=range(1,513));p.add_argument("--require-clean",action="store_true");a=p.parse_args()
    print(json.dumps(check(a.milestone,a.require_clean),sort_keys=True,indent=2))
