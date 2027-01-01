#!/usr/bin/env python3
"""Conservative SPDX-expression screening of exact local Cargo inventories.

A recognized permissive alternative is not a legal clearance determination.
Record original notice files and review every unresolved item before packaging.
"""
import argparse
import json
from pathlib import Path
import re
import unittest

PERMISSIVE={"MIT","Apache-2.0","BSD-2-Clause","BSD-3-Clause","ISC","Zlib","0BSD","BSL-1.0","CC0-1.0","Unlicense","Unicode-3.0","Unicode-DFS-2016","MIT-0"}
TOKEN=re.compile(r"[A-Za-z0-9.+-]+|[()]")
def permissive_expression(expression):
    if not isinstance(expression,str) or not expression.strip():return False
    tokens=TOKEN.findall(expression)
    if ''.join(tokens)!=''.join(expression.split()):return False
    index=0
    def atom():
        nonlocal index
        if index>=len(tokens):raise ValueError("Missing license")
        token=tokens[index];index+=1
        if token=="(":
            value=disjunction()
            if index>=len(tokens) or tokens[index]!=")":raise ValueError("Missing closer")
            index+=1
        elif token in (")","AND","OR","WITH"):raise ValueError("Invalid atom")
        else:value=token in PERMISSIVE
        if index<len(tokens) and tokens[index]=="WITH":
            # Exceptions require specific human review, not a permissive guess.
            index+=1
            if index>=len(tokens) or tokens[index] in ("AND","OR","WITH","(",")"):raise ValueError("Missing exception")
            index+=1;value=False
        return value
    def conjunction():
        nonlocal index
        values=[atom()]
        while index<len(tokens) and tokens[index]=="AND":
            index+=1;values.append(atom())
        return all(values)
    def disjunction():
        nonlocal index
        values=[conjunction()]
        while index<len(tokens) and tokens[index]=="OR":
            index+=1;values.append(conjunction())
        return any(values)
    try:
        result=disjunction()
        return result and index==len(tokens)
    except ValueError:return False


def screen(inventory):
    if inventory.get("schema")!="signalweft.cargo-notices" or inventory.get("version")!=1:raise ValueError("Unknown inventory contract")
    dependencies=inventory["dependencies"]
    rows=[];seen=set()
    for d in dependencies:
        identity=(d["name"],d["version"],d["source"])
        if identity in seen:raise ValueError("Duplicate dependency identity")
        seen.add(identity)
        # Old published Cargo metadata used slash spelling for these exact
        # dual-license crate releases. Both adjacent upstream notices were
        # independently examined; do not generalize slash parsing.
        legacy_dual={("alsa","0.11.0"),("downcast-rs","1.2.1"),("khronos-egl","6.0.0"),
                     ("rustc-hash","1.1.0"),("scoped-tls","1.0.1"),("clap-sys","0.6.0"),
                     ("fallible-iterator","0.3.0"),("fallible-streaming-iterator","0.1.9"),("fnv","1.0.7")}
        notice_names={Path(n.get("path","")).name for n in d.get("notices",[])}
        recognized_legacy=(d["name"],d["version"]) in legacy_dual and d.get("license") in ("Apache-2.0/MIT","MIT/Apache-2.0","Apache-2.0 / MIT") and {"LICENSE-MIT","LICENSE-APACHE"}.issubset(notice_names)
        screen_ok=(permissive_expression(d.get("license")) or recognized_legacy) and bool(d.get("notices")) and not d.get("manualReviewRequired",True)
        rows.append({"name":d["name"],"version":d["version"],"source":d["source"],"license":d.get("license"),
                     "status":"permissive-alternative-screened" if screen_ok else "manual-review",
                     "noticeFiles":len(d.get("notices",[])),"direct":d.get("direct")})
    return {"package":inventory["package"],"target":inventory["target"],"features":inventory.get("features",""),
            "count":len(rows),"direct":sum(r["direct"] is True for r in rows),"indirect":sum(r["direct"] is False for r in rows),"manualReview":sum(r["status"]=="manual-review" for r in rows),"dependencies":rows}


class Tests(unittest.TestCase):
    def test_spdx(self):
        for value in ["MIT","MIT OR GPL-3.0-only","(MIT OR MPL-2.0) AND Apache-2.0","(ISC AND MIT) OR LGPL-3.0-only"]:
            self.assertTrue(permissive_expression(value),value)
        for value in [None,"","GPL-3.0-only","MPL-2.0 AND MIT","MIT WITH Unknown-exception","MIT / Apache-2.0",
                      "MIT AND","MIT OR )","(MIT","MIT OR (Apache-2.0 AND)","MIT BSD-2-Clause"]:
            self.assertFalse(permissive_expression(value),value)
    def test_inventory(self):
        base={"name":"test","version":"1.0.0","source":"registry+fixture","license":"MIT","notices":[{}],"manualReviewRequired":False}
        data={"schema":"signalweft.cargo-notices","version":1,"package":"fixture","target":"fixture","dependencies":[base]}
        self.assertEqual(screen(data)["manualReview"],0)
        self.assertEqual(screen({**data,"dependencies":[{**base,"notices":[]} ]})["manualReview"],1)
        with self.assertRaises(ValueError):screen({**data,"dependencies":[base,base]})


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inventories",nargs="*",type=Path);parser.add_argument("--self-test",action="store_true")
    args=parser.parse_args()
    if args.self_test:unittest.main(argv=[__file__])
    else:
        if not args.inventories:parser.error("Provide exact local inventory files")
        print(json.dumps({"schema":"signalweft.license-screen","version":1,"inventories":[screen(json.loads(p.read_text())) for p in args.inventories]},indent=2,sort_keys=True))
