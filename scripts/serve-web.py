#!/usr/bin/env python3
"""Serve the built web/ on this machine: scripts/serve-web.py [port] (8090).

`python3 -m http.server` lets the browser keep old scripts, which then run
under a new page. This one has the browser take every file anew.
"""
import functools
import pathlib
import sys
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer


class Handler(SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def log_message(self, *args):
        pass


web = pathlib.Path(__file__).resolve().parent.parent / "web"
port = int(sys.argv[1]) if len(sys.argv) > 1 else 8090
print(f"http://127.0.0.1:{port}/play/", flush=True)
ThreadingHTTPServer(("127.0.0.1", port), functools.partial(Handler, directory=web)).serve_forever()
