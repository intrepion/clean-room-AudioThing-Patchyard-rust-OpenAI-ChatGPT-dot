#!/usr/bin/env python3
"""Write a deterministic manifest for a first-party local Linux package."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

ROOT=Path(__file__).resolve().parent.parent
SCHEMA="signalweft.linux-package"
MAX_FILE=16*1024*1024
MAX_TOTAL=128*1024*1024
MAX_FILES=4096


def sha(data):
    return hashlib.sha256(data).hexdigest()


def source_identity():
    def git(*args):
        return subprocess.check_output(["git",*args],cwd=ROOT,text=True).strip()
    return {"commit":git("rev-parse","HEAD"),"tree":git("rev-parse","HEAD^{tree}"),
            "clean":not bool(git("status","--porcelain"))}


def describe(directory,kind,target,version,source):
    if kind not in ("desktop","clap") or target not in ("aarch64-unknown-linux-gnu","x86_64-unknown-linux-gnu"):
        raise ValueError("Unsupported package kind or target")
    if not re.fullmatch(r"0\.\d+\.\d+",version):raise ValueError("Invalid version")
    binary="signalweft-desktop" if kind=="desktop" else "Signalweft.clap"
    paths=sorted(directory.rglob("*"))
    files=[];total=0
    for path in paths:
        if path.is_symlink():raise ValueError("Package symlinks are forbidden")
        if path.is_dir():continue
        if not path.is_file():raise ValueError("Unexpected special file")
        name=path.relative_to(directory).as_posix()
        if name in ("MANIFEST.json","SHA256SUMS"):raise ValueError("Manifest must be written before checksums")
        if path.stat().st_size>MAX_FILE:raise ValueError("Package file exceeds limit")
        data=path.read_bytes();total+=len(data)
        if total>MAX_TOTAL or len(files)>=MAX_FILES:raise ValueError("Package budget exceeded")
        files.append({"path":name,"bytes":len(data),"sha256":sha(data),"executable":bool(path.stat().st_mode&0o111)})
    names={x["path"] for x in files}
    if not {binary,"LICENSE","README.md","RUNTIME.txt","notices/DEPENDENCIES.json","notices/REVIEW.txt"}.issubset(names):
        raise ValueError("Required package members missing")
    runtime=(directory/"RUNTIME.txt").read_text().splitlines()
    if any(not x or len(x)>256 for x in runtime):raise ValueError("Malformed runtime list")
    return {"schema":SCHEMA,"version":1,"applicationVersion":version,"kind":kind,"target":target,
            "source":source,"profile":"release","features":["clap"] if kind=="clap" else [],
            "binary":binary,"runtime":runtime,"files":files}


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory",type=Path);parser.add_argument("kind");parser.add_argument("target");parser.add_argument("version")
    args=parser.parse_args()
    manifest=describe(args.directory,args.kind,args.target,args.version,source_identity())
    (args.directory/"MANIFEST.json").write_text(json.dumps(manifest,sort_keys=True,indent=2)+"\n")
