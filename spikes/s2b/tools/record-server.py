# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Append one JSON object from an allowed Tauri origin. Bind only 127.0.0.1:9741."""

import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PATH = sys.argv[1]
MAX_BODY = 8192
ALLOWED_ORIGINS = {"tauri://localhost", "http://tauri.localhost"}


class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
        origin = self.headers.get("Origin", "")
        length = self._length()
        if length is None:
            self._deny(411)
            return
        if length > MAX_BODY:
            self._deny(413)
            return
        body = self.rfile.read(length)
        if origin not in ALLOWED_ORIGINS:
            self._deny(403)
            return
        try:
            parsed = json.loads(body.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError):
            self._deny(400)
            return
        if not isinstance(parsed, dict):
            self._deny(400)
            return
        with open(PATH, "ab") as handle:
            handle.write(body)
            if not body.endswith(b"\n"):
                handle.write(b"\n")
        self._allow(204, origin)

    def do_OPTIONS(self):
        origin = self.headers.get("Origin", "")
        if origin not in ALLOWED_ORIGINS:
            self._deny(403)
            return
        self.send_response(204)
        self.send_header("Access-Control-Allow-Origin", origin)
        self.send_header("Access-Control-Allow-Methods", "POST, OPTIONS")
        self.send_header("Access-Control-Allow-Headers", "content-type")
        self.send_header("Vary", "Origin")
        self.end_headers()

    def _length(self):
        raw = self.headers.get("Content-Length")
        if raw is None:
            return None
        try:
            length = int(raw)
        except ValueError:
            return None
        if length < 0:
            return None
        return length

    def _allow(self, status, origin):
        self.send_response(status)
        self.send_header("Access-Control-Allow-Origin", origin)
        self.send_header("Vary", "Origin")
        self.end_headers()

    def _deny(self, status):
        self.send_response(status)
        self.end_headers()

    def log_message(self, _format, *_args):
        return


def main():
    server = ThreadingHTTPServer(("127.0.0.1", 9741), Handler)
    server.serve_forever()


if __name__ == "__main__":
    main()
