#!/usr/bin/env python3
"""Private loopback rehearsal with ephemeral synthetic credentials and patch data."""
import contextlib
import json
import os
import pathlib
import secrets
import select
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request

root = pathlib.Path(__file__).resolve().parent.parent
target = pathlib.Path(json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=root
))["target_directory"])
if sys.argv[1:] not in ([], ["--release"]):
    raise SystemExit("Usage: check-patch-service.py [--release]")
profile = "release" if sys.argv[1:] else "debug"
binary = target / profile / "signalweft-patch-service"
token = secrets.token_hex(32)
reader = secrets.token_hex(32)
opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))

@contextlib.contextmanager
def server(database=None):
    args = [str(binary), "--serve-local"]
    if database is not None:
        args += ["--database", str(database)]
    proc = subprocess.Popen(args, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                            env={**os.environ, "SIGNALWEFT_PATCH_TOKEN": token, "SIGNALWEFT_PATCH_READ_TOKEN": reader})
    try:
        assert select.select([proc.stdout], [], [], 8)[0], "service startup timed out"
        line = proc.stdout.readline().strip()
        prefix = "Local patch service listening on 127.0.0.1:"
        assert line.startswith(prefix), "expected a loopback listener"
        port = int(line[len(prefix):])
        def rpc(method, body, authorized=True, read_only=False):
            headers = {"Content-Type": "application/json", "Connect-Protocol-Version": "1"}
            if authorized:
                headers["Authorization"] = "Bearer " + (reader if read_only else token)
            req = urllib.request.Request(f"http://127.0.0.1:{port}/signalweft.patch.v1.PatchService/{method}",
                                         json.dumps(body).encode(), headers, method="POST")
            try:
                with opener.open(req, timeout=3) as response:
                    return response.status, json.load(response)
            except urllib.error.HTTPError as error:
                return error.code, None
        yield rpc
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()

def document(name):
    return json.dumps({"schema": "signalweft.patch", "version": 1, "metadata": {"name": name, "tags": []},
                       "patch": {"next": 1, "nodes": [], "cables": [],
                                 "macros": [{"value": 0, "mappings": []} for _ in range(4)], "automation": []}})

request = {"id": "test-patch", "expectedRevision": "0", "documentJson": document("Synthetic empty rack")}
def initial(rpc):
    assert rpc("PutPatch", request, False)[0] == 401
    assert rpc("GetPatch", {"id": "test-patch"})[0] == 404
    status, record = rpc("PutPatch", request)
    assert status == 200 and record["revision"] == "1"
    assert rpc("GetPatch", {"id": "test-patch"})[1]["documentJson"] == request["documentJson"]
    assert rpc("PutPatch", request)[0] == 409
    assert rpc("ListPatches", {})[1]["patches"][0]["name"] == "Synthetic empty rack"

with server() as rpc:
    initial(rpc)
print("Actual private loopback ConnectRPC: auth, create, exact get, stale conflict, list passed.")
with tempfile.TemporaryDirectory(prefix="signalweft-private-") as scratch:
    db = pathlib.Path(scratch) / "patches.sqlite3"
    with server(db) as rpc:
        initial(rpc)
        for revision in range(1, 10):
            assert rpc("PutPatch", {**request, "expectedRevision": str(revision),
                                    "documentJson": document(f"Revision {revision+1}")})[0] == 200
    with server(db) as rpc:
        assert rpc("GetPatch", {"id": "test-patch"})[1]["revision"] == "10"
        assert rpc("GetPatch", {"id": "test-patch", "revision": "1"})[0] == 404
        assert rpc("GetPatch", {"id": "test-patch", "revision": "3"})[1]["documentJson"] == document("Revision 3")
        assert [v["revision"] for v in rpc("ListVersions", {"id": "test-patch"})[1]["versions"]] == list(map(str, range(10, 2, -1)))
        assert rpc("PutPatch", request)[0] == 409
print("Actual private SQLite process restart: exact old revision, latest revision, retention, and stale-write rejection passed.")

with server() as rpc:
    initial(rpc)
    local = document("Different local edit")
    assert rpc("PutPatch", {**request, "expectedRevision": "1", "documentJson": local}, read_only=True)[0] == 403
    assert rpc("PlanSync", {"id": "test-patch", "baseRevision": "1", "localDocumentJson": local}, read_only=True)[1]["action"] == "push"
    assert rpc("PutPatch", {**request, "expectedRevision": "1", "documentJson": document("Other edit")})[0] == 200
    assert rpc("PlanSync", {"id": "test-patch", "baseRevision": "1", "localDocumentJson": local}, read_only=True)[1]["action"] == "conflict"
    assert rpc("GetPatch", {"id": "test-patch"})[1]["revision"] == "2"
print("Actual loopback read-only credential and local-first plan: denied write, push proposal, divergent conflict, remote unchanged.")

with tempfile.TemporaryDirectory(prefix="signalweft-transfer-") as scratch:
    db = pathlib.Path(scratch) / "patches.sqlite3"
    with server(db) as rpc:
        initial(rpc)
        large = document("Synthetic portable rack")
        large += " " * (512 * 1024 - len(large))
        assert rpc("PutPatch", {"id": "large", "expectedRevision": "0", "documentJson": large})[0] == 200
        status, exported = rpc("ExportPatch", {"id": "large", "revision": "1"}, read_only=True)
        assert status == 200
        transfer = exported["transferJson"]
        assert json.loads(transfer)["documentJson"] == large
        assert token not in transfer and reader not in transfer
        imported = {"id": "copy", "expectedRevision": "0", "transferJson": transfer}
        assert rpc("ImportPatch", imported, read_only=True)[0] == 403
        assert rpc("ImportPatch", imported)[0] == 200
        assert rpc("ImportPatch", imported)[0] == 409
    with server(db) as rpc:
        assert rpc("GetPatch", {"id": "copy"}, read_only=True)[1]["documentJson"] == large
print("Actual loopback portable transfer: 512 KiB exact document, reader denied import, stale conflict, and restart passed.")
