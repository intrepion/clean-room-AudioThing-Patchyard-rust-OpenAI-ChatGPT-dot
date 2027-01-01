#!/usr/bin/env python3
"""Collect deterministic local Cargo normal-edge dependency inventory and notices.

This is an inventory, not a legal determination or proof of static linking.
No packages are fetched or installed. Missing notices remain explicit.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import unittest

ROOT=Path(__file__).resolve().parent.parent
NAME=re.compile(r"^([A-Za-z0-9_.-]+) v([^ ]+)")
NOTICE=re.compile(r"^(license|licence|copying|copyright|notice|authors)(?:[._-].*)?$",re.I)
LIMIT=2*1024*1024
TOTAL=32*1024*1024


def tree_identities(text):
    result=set()
    for line in text.splitlines():
        match=NAME.match(line.strip())
        if not match:raise ValueError("Unrecognized Cargo tree entry")
        result.add(match.groups())
    return result


def collect_files(package):
    root=Path(package["manifest_path"]).parent.resolve()
    paths=[]
    for folder in [root,root/"licenses",root/"LICENSES"]:
        if folder.is_dir() and not folder.is_symlink():
            paths.extend(p for p in folder.iterdir() if NOTICE.fullmatch(p.name))
            if folder!=root:
                paths.extend(p for p in folder.iterdir() if p.suffix.lower() in (".txt",".md"))
    if package.get("license_file"):
        paths.append(root/package["license_file"])
    result={}
    for path in sorted(set(paths)):
        if path.is_symlink() or not path.is_file():continue
        relative=path.resolve().relative_to(root)
        if path.stat().st_size>LIMIT:raise ValueError("Oversized notice: "+str(relative))
        result[relative.as_posix()]=path.read_bytes()
    return result


def supplement_files(package):
    folder=ROOT/"licenses"/"cargo-upstream"/f"{package['name']}-{package['version']}"
    if not folder.is_dir():return {}
    if not str(package.get("source","")).startswith("registry+"):raise ValueError("Unexpected supplemental dependency source")
    source_root=Path(package["manifest_path"]).parent.resolve()
    provenance=json.loads((folder/"UPSTREAM.json").read_text())
    vcs=json.loads((source_root/".cargo_vcs_info.json").read_text())
    if (provenance["name"],provenance["version"],provenance["commit"])!=(package["name"],package["version"],vcs["git"]["sha1"]):
        raise ValueError("Supplemental notice does not match the locked crate revision")
    files={}
    for entry in provenance["files"]:
        name=entry["path"]
        if not NOTICE.fullmatch(name) or "/" in name or "\\" in name:raise ValueError("Unsafe supplemental filename")
        path=folder/name
        if path.is_symlink() or not path.is_file() or path.stat().st_size>LIMIT:raise ValueError("Invalid supplemental notice file")
        data=path.read_bytes()
        if hashlib.sha256(data).hexdigest()!=entry["sha256"]:raise ValueError("Supplemental notice digest mismatch")
        files["upstream/"+name]=data
    files["upstream/UPSTREAM.json"]=(folder/"UPSTREAM.json").read_bytes()
    return files


def collect(package,target,features,out):
    if out.exists():raise ValueError("Output must be a new directory")
    command=["cargo","tree","--locked","--offline","--target",target,"-p",package,"--edges","normal","--prefix","none","--format","{p}"]
    if features:command.extend(["--features",features])
    ids=tree_identities(subprocess.check_output(command,cwd=ROOT,text=True))
    direct=tree_identities(subprocess.check_output(command+["--depth","1"],cwd=ROOT,text=True))
    metadata_command=["cargo","metadata","--locked","--offline","--format-version","1","--filter-platform",target]
    if features:metadata_command.extend(["--features",",".join(f"{package}/{feature}" for feature in features.split(",") if feature)])
    # For an entirely first-party target closure, do not resolve unrelated
    # workspace members (e.g. the server's WASM-incompatible DB adapters).
    # Exact local workspace identity comes from no-deps metadata.
    workspace=json.loads(subprocess.check_output(["cargo","metadata","--locked","--offline","--no-deps","--format-version","1"],cwd=ROOT))
    local={(p["name"],p["version"]) for p in workspace["packages"] if p["source"] is None}
    md=workspace if ids.issubset(local) else json.loads(subprocess.check_output(metadata_command,cwd=ROOT))
    entries=[];payload={};total=0
    for name,version in sorted(ids):
        matches=[p for p in md["packages"] if p["name"]==name and p["version"]==version]
        if len(matches)!=1:raise ValueError("Ambiguous or absent package identity: "+name+" "+version)
        p=matches[0]
        if p["source"] is None:continue # own MIT workspace, covered by top-level LICENSE
        files=collect_files(p)
        if not files:files=supplement_files(p)
        notes=[]
        for relative,data in sorted(files.items()):
            member=f"{name}-{version}/{relative}"
            total+=len(data)
            if total>TOTAL:raise ValueError("Notice payload exceeds budget")
            payload[member]=data
            notes.append({"path":member,"sha256":hashlib.sha256(data).hexdigest(),"bytes":len(data)})
        declared_file=p.get("license_file")
        if declared_file:
            package_root=Path(p["manifest_path"]).parent.resolve()
            declared_file=(package_root/declared_file).resolve().relative_to(package_root).as_posix()
        entries.append({"name":name,"version":version,"direct":(name,version) in direct,"source":p["source"],"license":p.get("license"),
                        "licenseFile":declared_file,"notices":notes,
                        "manualReviewRequired":not bool(notes) or not bool(p.get("license") or p.get("license_file"))})
    out.mkdir()
    for name,data in payload.items():
        path=out/name;path.parent.mkdir(parents=True,exist_ok=True);path.write_bytes(data)
    inv={"schema":"signalweft.cargo-notices","version":1,"package":package,"target":target,
         "features":features,"scope":"Cargo normal-edge dependency closure, not linked-symbol inventory",
         "dependencies":entries}
    (out/"DEPENDENCIES.json").write_text(json.dumps(inv,indent=2,sort_keys=True)+"\n")
    review=[f"{x['name']} {x['version']}: {x['license'] or 'license expression unavailable'}" for x in entries if x["manualReviewRequired"]]
    (out/"REVIEW.txt").write_text("Inventory only; review redistributable licenses and linked system libraries separately.\n"+
        ("Missing or ambiguous notice metadata:\n"+"\n".join(review)+"\n" if review else "No missing notice metadata reported.\n"))
    print(f"{len(entries)} external dependency identities, {len(payload)} notice files, {len(review)} requiring review, {total} notice bytes")


class Tests(unittest.TestCase):
    def test_tree(self):
        self.assertEqual(tree_identities("foo v1.2.3 (*)\nbar v0.1.0 (/local)\nfoo v1.2.3\n"),{("foo","1.2.3"),("bar","0.1.0")})
        with self.assertRaises(ValueError):tree_identities("unexpected entry")
    def test_collect_files(self):
        import tempfile
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp);(root/"Cargo.toml").touch();(root/"LICENSE-MIT").write_text("fixture")
            (root/"README.md").write_text("unrelated");(root/"licenses").mkdir()
            (root/"licenses"/"Apache.txt").write_text("fixture two")
            (root/"COPYING").symlink_to(root/"README.md")
            self.assertEqual(set(collect_files({"manifest_path":str(root/"Cargo.toml")})),{"LICENSE-MIT","licenses/Apache.txt"})
            self.assertIn("README.md",collect_files({"manifest_path":str(root/"Cargo.toml"),"license_file":"README.md"}))


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test",action="store_true")
    parser.add_argument("--package");parser.add_argument("--target");parser.add_argument("--features",default="")
    parser.add_argument("--output",type=Path);args=parser.parse_args()
    if args.self_test:unittest.main(argv=[__file__])
    else:
        if not all([args.package,args.target,args.output]):parser.error("package, target and output required")
        collect(args.package,args.target,args.features,args.output)
