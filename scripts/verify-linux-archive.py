#!/usr/bin/env python3
"""Independently verify a Linux archive without extracting or executing it."""
import argparse
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import re
import tarfile
import tempfile
import unittest

MAX_FILE=16*1024*1024
MAX_TOTAL=128*1024*1024
MAX_MEMBERS=8192
HEX=re.compile(r"[0-9a-f]{64}")
PART=re.compile(r"[A-Za-z0-9_.+-]+")
SOURCE_HEX=re.compile(r"[0-9a-f]{40}")


def require(condition,message):
    if not condition:raise ValueError(message)


def local_name(name):
    parts=name.split("/")
    require(0<len(parts)<=12 and all(PART.fullmatch(p) and p not in (".","..") for p in parts),"Invalid archive path")
    return parts


def sha(data):
    return hashlib.sha256(data).hexdigest()


def strict_object(pairs):
    result={}
    for key,value in pairs:
        require(key not in result,"Duplicate JSON key")
        result[key]=value
    return result


def parse_json(raw):
    return json.loads(raw,object_pairs_hook=strict_object,parse_constant=lambda x: (_ for _ in ()).throw(ValueError("Nonfinite JSON")))


def verify(path,expected_commit=None,require_clean=False,check_outer=True):
    if check_outer:
        with path.open("rb") as stream:actual=hashlib.file_digest(stream,"sha256").hexdigest()
        checksum=Path(str(path)+".sha256").read_text(encoding="ascii").strip()
        require(checksum==f"{actual}  {path.name}","Outer archive checksum mismatch")
    root=None;seen=set();files={};special={};total=0
    with tarfile.open(path,mode="r|gz") as archive:
        for member in archive:
            parts=local_name(member.name)
            if root is None:root=parts[0]
            require(parts[0]==root,"Multiple archive roots")
            require(member.name not in seen and len(seen)<MAX_MEMBERS,"Duplicate or excess archive paths")
            seen.add(member.name)
            if member.isdir():
                require(member.size==0,"Invalid directory payload")
                continue
            require(member.isfile() and len(parts)>1 and 0<=member.size<=MAX_FILE,"Unsupported archive member")
            relative="/".join(parts[1:]);total+=member.size
            require(total<=MAX_TOTAL,"Archive expanded size exceeds limit")
            stream=archive.extractfile(member);require(stream is not None,"Missing archive member content")
            data=stream.read(MAX_FILE+1);require(len(data)==member.size,"Archive member size mismatch")
            files[relative]={"path":relative,"bytes":len(data),"sha256":sha(data),"executable":bool(member.mode&0o111)}
            if relative in ("MANIFEST.json","SHA256SUMS","RUNTIME.txt"):special[relative]=data
            elif relative in ("signalweft-desktop","Signalweft.clap"):special[relative]=data[:64]
    require({"MANIFEST.json","SHA256SUMS","RUNTIME.txt"}.issubset(special),"Missing package manifest, hashes, or runtime")
    m=parse_json(special["MANIFEST.json"])
    require(set(m)=={"schema","version","applicationVersion","kind","target","source","profile","features","binary","runtime","files"},"Unknown or missing manifest keys")
    require(m["schema"]=="signalweft.linux-package" and m["version"]==1 and m["profile"]=="release","Unsupported manifest contract")
    require(m["kind"] in ("desktop","clap") and m["target"] in ("x86_64-unknown-linux-gnu","aarch64-unknown-linux-gnu"),"Unsupported target")
    require(isinstance(m["applicationVersion"],str) and re.fullmatch(r"0\.\d+\.\d+",m["applicationVersion"]),"Invalid application version")
    kind=m["kind"];arch=m["target"].split("-")[0]
    binary="signalweft-desktop" if kind=="desktop" else "Signalweft.clap"
    require(root==("signalweft-" if kind=="desktop" else "signalweft-clap-")+m["applicationVersion"]+"-linux-"+arch,"Archive root does not match manifest")
    require(path.name==root+".tar.gz","Archive filename does not match manifest")
    require(m["binary"]==binary and m["features"]==(["clap"] if kind=="clap" else []),"Unexpected feature or binary")
    source=m["source"]
    require(isinstance(source,dict) and set(source)=={"commit","tree","clean"} and type(source["clean"]) is bool,"Malformed source identity")
    require(all(isinstance(source[k],str) and SOURCE_HEX.fullmatch(source[k]) for k in ("commit","tree")),"Malformed source identifiers")
    if require_clean:require(source["clean"],"Release candidate source was not clean")
    if expected_commit:require(source["commit"]==expected_commit and source["clean"],"Release source commit mismatch")
    require(m["runtime"]==special["RUNTIME.txt"].decode().splitlines(),"Runtime list mismatch")
    required={binary,"README.md","LICENSE","RUNTIME.txt","notices/DEPENDENCIES.json","notices/REVIEW.txt"}
    require(required.issubset(files),"Missing required archive members")
    listed={}
    require(isinstance(m["files"],list),"Invalid file inventory")
    for row in m["files"]:
        require(isinstance(row,dict) and set(row)=={"path","bytes","sha256","executable"},"Invalid member manifest")
        name=row["path"];local_name(name)
        require(name not in listed and name not in ("MANIFEST.json","SHA256SUMS"),"Invalid or duplicate manifest member")
        require(type(row["bytes"]) is int and type(row["executable"]) is bool and isinstance(row["sha256"],str) and HEX.fullmatch(row["sha256"]),"Invalid manifest member fields")
        listed[name]=row
    require(listed=={k:v for k,v in files.items() if k not in ("MANIFEST.json","SHA256SUMS")},"Manifest inventory or checksum mismatch")
    sums={}
    for line in special["SHA256SUMS"].decode("ascii").splitlines():
        match=re.fullmatch(r"([0-9a-f]{64})  (?:\./)?(.+)",line);require(match is not None,"Malformed checksum line")
        digest,name=match.groups();local_name(name)
        require(name not in sums and name!="SHA256SUMS","Duplicate or recursive checksum")
        sums[name]=digest
    require(sums=={k:v["sha256"] for k,v in files.items() if k!="SHA256SUMS"},"Internal checksum inventory mismatch")
    elf=special.get(binary,b"")
    require(len(elf)>=64 and elf[:6]==b"\x7fELF\x02\x01" and files[binary]["executable"],"Invalid ELF64 binary")
    require(int.from_bytes(elf[18:20],"little")== (183 if arch=="aarch64" else 62),"ELF target mismatch")
    require(int.from_bytes(elf[16:18],"little") in ((3,) if kind=="clap" else (2,3)),"ELF object type mismatch")
    return m


class Tests(unittest.TestCase):
    def fixture(self,folder,change=None,extra=None):
        root="signalweft-0.485.0-linux-aarch64";path=folder/(root+".tar.gz")
        elf=bytearray(64);elf[:6]=b"\x7fELF\x02\x01";elf[16:18]=(3).to_bytes(2,"little");elf[18:20]=(183).to_bytes(2,"little")
        data={"signalweft-desktop":bytes(elf),"LICENSE":b"fixture","README.md":b"fixture","RUNTIME.txt":b"libfixture.so\n","notices/DEPENDENCIES.json":b"{}","notices/REVIEW.txt":b"fixture"}
        manifest={"schema":"signalweft.linux-package","version":1,"applicationVersion":"0.485.0","kind":"desktop","target":"aarch64-unknown-linux-gnu","source":{"commit":"a"*40,"tree":"b"*40,"clean":True},"profile":"release","features":[],"binary":"signalweft-desktop","runtime":["libfixture.so"],"files":[{"path":n,"bytes":len(v),"sha256":sha(v),"executable":n=="signalweft-desktop"} for n,v in data.items()]}
        if change:change(manifest,data)
        data["MANIFEST.json"]=json.dumps(manifest).encode()
        data["SHA256SUMS"]="".join(f"{sha(v)}  ./{n}\n" for n,v in data.items()).encode()
        with tarfile.open(path,"w:gz") as tar:
            for n,v in data.items():
                info=tarfile.TarInfo(root+"/"+n);info.size=len(v);info.mode=0o755 if n=="signalweft-desktop" else 0o644;tar.addfile(info,io.BytesIO(v))
            if extra:
                info=tarfile.TarInfo(extra);info.size=1;tar.addfile(info,io.BytesIO(b"x"))
        Path(str(path)+".sha256").write_text(f"{sha(path.read_bytes())}  {path.name}\n")
        return path
    def test_valid_and_stale(self):
        with tempfile.TemporaryDirectory() as temp:
            folder=Path(temp);path=self.fixture(folder)
            self.assertEqual(verify(path,"a"*40)["kind"],"desktop")
            with self.assertRaises(ValueError):verify(path,"c"*40)
            path=self.fixture(folder,lambda m,d:m["source"].update(clean=False))
            with self.assertRaises(ValueError):verify(path,require_clean=True)
    def test_invalid_path_duplicate_and_unlisted(self):
        with tempfile.TemporaryDirectory() as temp:
            folder=Path(temp)
            for extra in ("../bad","signalweft-0.485.0-linux-aarch64/LICENSE","signalweft-0.485.0-linux-aarch64/unlisted"):
                with self.assertRaises(ValueError):verify(self.fixture(folder,extra=extra))
    def test_digest_metadata_and_wrong_arch(self):
        with tempfile.TemporaryDirectory() as temp:
            folder=Path(temp)
            with self.assertRaises(ValueError):verify(self.fixture(folder,lambda m,d:d.update(LICENSE=b"changed")))
            with self.assertRaises(ValueError):verify(self.fixture(folder,lambda m,d:m.update(runtime=["other"])))
            path=self.fixture(folder);Path(str(path)+".sha256").write_text("bad")
            with self.assertRaises(ValueError):verify(path)


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive",type=Path,nargs="?")
    parser.add_argument("--expected-commit");parser.add_argument("--require-clean",action="store_true")
    parser.add_argument("--self-test",action="store_true");args=parser.parse_args()
    if args.self_test:unittest.main(argv=[__file__])
    else:
        if args.archive is None:parser.error("archive required")
        m=verify(args.archive,args.expected_commit,args.require_clean)
        print(f"Verified {m['kind']} {m['applicationVersion']} {m['target']}: {len(m['files'])} exact payload members; no extraction or execution.")
