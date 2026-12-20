"""Run the packaged CLI against saved phrase corrections. Only synthetic test data."""
import argparse
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import subprocess
import tempfile
from threading import Thread
import uuid
import wave

RAW = "等待时机。请用 HY 做时机测试。WHY HYDRA"
EXPECTED = "等待时机。请用 AGY 做实机测试。WHY HYDRA"


@contextmanager
def stub_asr(audio):
    """Disposable CI machine only. The service returns a deterministic transcript."""
    class Handler(BaseHTTPRequestHandler):
        def respond(self, data):
            self.send_response(200)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self):
            if self.path == "/health":
                self.respond(b"ok")
            elif self.path == "/status":
                self.respond(b'{"service":"tarobot-qwen3-asr","format":1,"modelPresent":true}')
            else:
                self.send_error(404)

        def do_POST(self):
            body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            # Windows may expand the 8.3 spelling of the runner's temporary directory.
            if self.path != "/transcribe" or not audio.samefile(body["path"]):
                self.send_error(400)
                return
            self.respond(RAW.encode())

    with ThreadingHTTPServer(("127.0.0.1", 8412), Handler) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield
        finally:
            server.shutdown()
            thread.join()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--ci-stub", action="store_true")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        terms = [
            dict(id=str(uuid.uuid4()), term=term, aliases=[alias], historyAliases=[alias],
                 enabled=True, category="custom", pinned=False, note="", pinyin="", initials="", frequency=1)
            for term, alias in [("AGY", "HY"), ("实机测试", "时机测试")]
        ]
        (folder / "lexicon.json").write_text(json.dumps(terms), encoding="utf-8")

        def run(command, arg):
            text = subprocess.check_output([str(args.cli.resolve()), command, str(arg),
                                            "--scene", "general", "--data-dir", tmp, "--json"],
                                           encoding="utf-8", timeout=30)
            result = json.loads(text)
            if result["primaryText"] != EXPECTED:
                raise RuntimeError(result["primaryText"])
            print(command, "OK", result["primaryText"])

        run("format", RAW)
        if args.ci_stub:
            audio = folder / "silent.wav"
            with wave.open(str(audio), "wb") as f:
                f.setparams((1, 2, 16000, 0, "NONE", "not compressed"))
                f.writeframes(bytes(32000))
            with stub_asr(audio):
                run("transcribe", audio)


if __name__ == "__main__":
    main()
