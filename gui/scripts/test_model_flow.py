"""Run the ignored local_review_round_trip test against two synthetic loopback models.

Pass the path of a compiled zword_gui library test executable. This test exits
if either port is in use. No model installation, credentials or remote traffic.
"""
import argparse
from contextlib import ExitStack
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
from pathlib import Path
import subprocess
import threading


class Respond(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        if self.path != "/v1/chat/completions" or self.headers.get("Authorization"):
            self.send_error(400)
            return
        size = int(self.headers.get("Content-Length", 0))
        if not 0 < size <= 65536:
            self.send_error(413)
            return
        body = json.loads(self.rfile.read(size))
        prompt = body["messages"][0]["content"]
        model = body["model"]
        part = "a" if self.server.server_port == 11434 else "b"
        if model != "cn-test-" + part:
            self.send_error(400)
            return
        payload = json.loads(prompt.splitlines()[-1])
        if payload["earlier_turns"] or not payload["selected_code"]:
            self.send_error(400)
            return
        self.server.calls.append(prompt)
        if part == "a" and len(self.server.calls) == 2:
            evidence = payload["project_context"]
            if "REPLY_A" not in evidence or "REPLY_B" not in evidence:
                self.send_error(400)
                return
            answer = "CN_REVIEW_OK"
        else:
            answer = "REPLY_" + part.upper()
        data = json.dumps({"choices": [{"message": {"content": answer}}]}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    args = parser.parse_args()
    with ExitStack() as stack:
        servers = [stack.enter_context(HTTPServer(("127.0.0.1", p), Respond))
                   for p in (11434, 1234)]
        for server in servers:
            server.calls = []
            threading.Thread(target=server.serve_forever, daemon=True).start()
            stack.callback(server.shutdown)
        subprocess.run([str(args.executable.resolve(strict=True)),
                        "tab::codex::tests::local_review_round_trip",
                        "--exact", "--ignored"], check=True, timeout=50)
        a, b = servers
        if len(a.calls) != 2 or len(b.calls) != 1 or a.calls[0] != b.calls[0]:
            raise RuntimeError("Expected identical first requests and one joint review")
        print("Matched 2 independent inputs and 1 review with both replies.")


if __name__ == "__main__":
    main()
