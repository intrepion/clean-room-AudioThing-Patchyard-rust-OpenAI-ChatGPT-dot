"""Serve built fixtures only, on loopback, with optional Pages path."""
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from tempfile import TemporaryDirectory
from functools import partial
import os

base = os.environ.get("SIGNALWEFT_BASE", "/").strip("/")
dist = Path("dist").resolve(strict=True)
with TemporaryDirectory(prefix="signalweft-web-test-") as temporary:
    directory = dist
    if base:
        assert all(part and part not in (".", "..") for part in base.split("/"))
        target = Path(temporary) / base
        target.parent.mkdir(parents=True, exist_ok=True)
        target.symlink_to(dist, target_is_directory=True)
        directory = Path(temporary)
    with ThreadingHTTPServer(("127.0.0.1",4173),partial(SimpleHTTPRequestHandler,directory=str(directory))) as server:
        server.serve_forever()
