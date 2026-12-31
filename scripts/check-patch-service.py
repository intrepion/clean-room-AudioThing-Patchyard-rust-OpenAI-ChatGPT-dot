#!/usr/bin/env python3
"""Private loopback rehearsal with an ephemeral synthetic credential and patch."""
import json
import os
import pathlib
import secrets
import select
import subprocess
import urllib.error
import urllib.request

root = pathlib.Path(__file__).resolve().parent.parent
target = pathlib.Path(json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=root
))["target_directory"])
binary = target / "debug/signalweft-patch-service"
token = secrets.token_hex(32)
proc = subprocess.Popen([str(binary), "--serve-local"], stdout=subprocess.PIPE,
                        stderr=subprocess.PIPE, text=True,
                        env={**os.environ, "SIGNALWEFT_PATCH_TOKEN": token})
try:
    assert select.select([proc.stdout], [], [], 8)[0], "service startup timed out"
    line = proc.stdout.readline().strip()
    prefix = "Local patch service listening on 127.0.0.1:"
    assert line.startswith(prefix), "expected a loopback listener"
    port = int(line[len(prefix):])
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    def rpc(method, body, authorized=True):
        headers = {"Content-Type": "application/json", "Connect-Protocol-Version": "1"}
        if authorized:
            headers["Authorization"] = "Bearer " + token
        req = urllib.request.Request(f"http://127.0.0.1:{port}/signalweft.patch.v1.PatchService/{method}",
                                     json.dumps(body).encode(), headers, method="POST")
        try:
            with opener.open(req, timeout=3) as response:
                return response.status, json.load(response)
        except urllib.error.HTTPError as error:
            return error.code, None
    doc = {"schema": "signalweft.patch", "version": 1, "metadata": {"name": "Synthetic empty rack", "tags": []},
           "patch": {"next": 1, "nodes": [], "cables": [],
                     "macros": [{"value": 0, "mappings": []} for _ in range(4)], "automation": []}}
    request = {"id": "test-patch", "expectedRevision": "0", "documentJson": json.dumps(doc)}
    assert rpc("PutPatch", request, False)[0] == 401
    assert rpc("GetPatch", {"id": "test-patch"})[0] == 404
    status, record = rpc("PutPatch", request)
    assert status == 200 and record["revision"] == "1"
    assert rpc("GetPatch", {"id": "test-patch"})[1]["documentJson"] == request["documentJson"]
    assert rpc("PutPatch", request)[0] == 409
    assert rpc("ListPatches", {})[1]["patches"][0]["name"] == "Synthetic empty rack"
    print("Actual private loopback ConnectRPC: auth, create, exact get, stale conflict, list passed.")
finally:
    proc.terminate()
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
