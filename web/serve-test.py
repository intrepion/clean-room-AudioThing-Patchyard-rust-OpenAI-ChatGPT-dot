"""Serve built fixtures only, on loopback, with optional Pages path."""
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from tempfile import TemporaryDirectory
from functools import partial
import os

# Test-only sibling application on the same loopback origin. These routes
# are served by the test harness, never included in the shipped dist.
SIBLING = "/__signalweft_sibling_test__/"
SIBLING_HTML = b"<!doctype html><title>Sibling fixture</title><p>Sibling fixture</p>"
SIBLING_SW = b"""const KEY='sibling-test-cache-v1';
self.addEventListener('install',e=>e.waitUntil(caches.open(KEY).then(c=>c.add('index.html'))));
self.addEventListener('activate',e=>e.waitUntil(self.clients.claim()));
self.addEventListener('fetch',e=>{if(new URL(e.request.url).pathname.endsWith('/index.html'))e.respondWith(caches.open(KEY).then(c=>c.match(e.request)).then(r=>r||fetch(e.request)));});
"""
class TestHandler(SimpleHTTPRequestHandler):
    def do_GET(self):
        if self.path in (SIBLING + "index.html", SIBLING + "sw.js"):
            body = SIBLING_HTML if self.path.endswith("index.html") else SIBLING_SW
            self.send_response(200)
            self.send_header("Content-Type", "text/html" if self.path.endswith("index.html") else "text/javascript")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        super().do_GET()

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
    with ThreadingHTTPServer(("127.0.0.1",4173),partial(TestHandler,directory=str(directory))) as server:
        server.serve_forever()
