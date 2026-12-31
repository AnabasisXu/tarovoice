"""The phone bridge, end to end on loopback. The speech service is a stub."""
import http.client
import importlib.util
import json
import os
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import random
import socket
from threading import Thread
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location(
    "mobile_bridge", Path(__file__).resolve().parents[1] / "scripts/tarovoice_mobile_bridge.py")
bridge = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bridge)

# Every byte value plus CR/LF runs, which a text-based multipart parser could rewrite.
NOISE = bytes(range(256)) * 40 + b"\r\n\r\n\n\r\r\n--\r\n" * 50
WAV = b"RIFF" + (len(NOISE) + 36).to_bytes(4, "little") + b"WAVE" + bytes(random.Random(7).randrange(256) for _ in range(32)) + NOISE


@contextmanager
def running(server):
    thread = Thread(target=server.serve_forever, kwargs={"poll_interval": 0.01}, daemon=True)
    thread.start()
    try:
        yield server.server_address[1]
    finally:
        server.shutdown()
        server.server_close()
        thread.join()


class Speech(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def answer(self, data, status=200):
        self.send_response(status)
        self.send_header("Content-Length", str(len(data)))
        if hasattr(self.server, "model_header"):
            self.send_header("X-ASR-Model", self.server.model_header)
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        self.answer(getattr(self.server, "health", b'{"ok":true,"model":"Qwen3-ASR-0.6B"}'),
                    getattr(self.server, "status", 200))

    def do_POST(self):
        path = json.loads(self.rfile.read(int(self.headers["Content-Length"])))["path"]
        self.server.paths.append(path)
        self.server.audio.append(Path(path).read_bytes())
        self.answer("你好。".encode())


class BridgeTests(unittest.TestCase):
    def enter(self, context):
        value = context.__enter__()
        self.addCleanup(context.__exit__, None, None, None)
        return value

    def setUp(self):
        speech = ThreadingHTTPServer(("127.0.0.1", 0), Speech)
        speech.paths, speech.audio = [], []
        self.speech = speech
        self.enter(running(speech))
        self.upstream = f"http://127.0.0.1:{speech.server_address[1]}"
        self.port = self.enter(running(bridge.create_server("127.0.0.1", 0, self.upstream)))

    def request(self, body, content_type="audio/wav", method="POST", path="/v1/transcribe", **headers):
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=5)
        try:
            conn.request(method, path, body, {"Content-Type": content_type, **headers})
            reply = conn.getresponse()
            return reply.status, json.loads(reply.read())
        finally:
            conn.close()

    def test_raw_and_multipart_audio_reach_the_service_unchanged(self):
        self.assertEqual(self.request(WAV)[1]["text"], "你好。")
        form = (b'--x\r\nContent-Disposition: form-data; name="model"\r\n\r\nqwen\r\n'
                b'--x\r\nContent-Disposition: form-data; name="file"; filename="a.wav"\r\n'
                b"Content-Type: audio/wav\r\n\r\n" + WAV + b"\r\n--x--\r\n")
        status, reply = self.request(form, "multipart/form-data; boundary=x")
        self.assertEqual((status, reply["ok"]), (200, True))
        self.assertEqual(self.speech.audio, [WAV, WAV])
        self.assertFalse([p for p in self.speech.paths if os.path.exists(p)], "temporary audio left behind")

    def test_model_paths_never_become_phone_labels(self):
        for location in ("/home/tester/models/Qwen3-ASR-0.6B/", r"C:\test\models\Qwen3-ASR-0.6B"):
            self.speech.model_header = location
            self.speech.health = json.dumps({"ok": True, "model": location}).encode()
            for status in (200, 503):
                self.speech.status = status
                info = self.request(None, method="GET", path="/v1/capabilities")[1]
                self.assertEqual(info["model"], "Qwen3-ASR-0.6B")
            self.assertEqual(self.request(WAV)[1]["model"], "Qwen3-ASR-0.6B")

    def test_model_names_and_preset_fallbacks(self):
        self.assertEqual(bridge.model_label("org/model", self.upstream), "org/model")
        for port, name in [(8412, "Qwen3-ASR-0.6B"), (18413, "SenseVoice"), (18414, "X-ASR"), (18415, "Paraformer"), (18416, "TinyASR")]:
            self.assertEqual(bridge.model_label(None, f"http://127.0.0.1:{port}"), name)

    def test_unexpected_health_json_is_not_a_service_crash(self):
        self.speech.health = b'[]'
        for status in (200, 503):
            self.speech.status = status
            self.assertFalse(self.request(None, method="GET", path="/health")[1]["ok"])

    def test_interrupted_upload_is_not_transcribed(self):
        with socket.create_connection(("127.0.0.1", self.port), timeout=5) as s:
            s.sendall(f"POST /v1/transcribe HTTP/1.0\r\nContent-Type: audio/wav\r\n"
                      f"Content-Length: {len(WAV)}\r\n\r\n".encode() + WAV[: len(WAV) // 2])
            s.shutdown(socket.SHUT_WR)
            self.assertIn(b" 400 ", s.makefile("rb").readline())
        self.assertEqual(self.speech.audio, [])

    def test_only_wav_is_accepted(self):
        self.assertEqual(self.request(b"\0\0\0\x20ftypM4A " + NOISE)[0], 415)
        self.assertEqual(self.speech.audio, [])

    def test_web_pages_cannot_use_the_bridge(self):
        self.assertEqual(self.request(WAV, Origin="https://example.invalid")[0], 403)
        self.assertEqual(self.speech.audio, [])

    def test_system_proxy_is_never_used(self):
        dead = {"http_proxy": "http://127.0.0.1:9", "HTTP_PROXY": "http://127.0.0.1:9", "no_proxy": "", "NO_PROXY": ""}
        with patch.dict(os.environ, dead):
            self.assertEqual(self.request(WAV)[0], 200)
            self.assertEqual(self.request(None, method="GET", path="/v1/capabilities")[0], 200)

    def test_upstream_must_be_this_computer(self):
        for url in ("http://example.invalid:8412", "http://192.168.1.2:8412", "file:///etc/hosts",
                    "http://127.0.0.1@example.invalid", "http://127.0.0.1:8412/path"):
            with self.assertRaises(ValueError, msg=url):
                bridge.create_server("127.0.0.1", 0, url)

    def test_stalled_clients_are_dropped(self):
        self.assertTrue(0 < bridge.MobileBridgeHandler.timeout <= 60)


if __name__ == "__main__":
    unittest.main()
