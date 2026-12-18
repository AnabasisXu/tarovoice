"""Resident QingYu worker. The app starts this only via its own login agent."""
import gc
import http.client
import json
import os
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

SHARED = ("127.0.0.1", 8412)
RESIDENT = ("127.0.0.1", 18412)


def shared_status(connect=http.client.HTTPConnection):
    """A slow/timed-out server may be transcribing. Never race it to load weights."""
    conn = connect(*SHARED, timeout=3)
    try:
        conn.request("GET", "/health")
        reply = conn.getresponse()
        if reply.status >= 500:
            return "busy"
        if reply.status != 200:
            return "foreign"
        info = json.loads(reply.read(65536))
        if not isinstance(info, dict):
            return "foreign"
        if info.get("ok") is False:
            return "busy"
        model = info.get("model")
        if info.get("ok") is True and isinstance(model, str):
            model = model.strip().lower()
            if model and (info.get("service") == "qingyu-local-v1" or ("qwen" in model and "asr" in model)):
                return "ready"
        if info.get("ok") is True:
            return "unconfirmed"
        return "foreign"
    except ConnectionRefusedError:
        return "absent"
    except (ValueError, http.client.BadStatusLine):
        return "foreign"
    except (OSError, http.client.HTTPException):
        return "busy"
    finally:
        conn.close()


def load_model(path):
    from mlx_qwen3_asr import Session
    return Session(model=path)


class Worker:
    """Keep all MLX calls on one thread. GET /health stays responsive during inference."""
    def __init__(self, path, load=load_model):
        self.path, self.load = path, load
        self.session = None
        self.state = "standby"
        self.free_checks = 0
        self.retry_after = 0

    def reconcile(self, shared):
        if shared not in ("absent", "foreign"):
            self.free_checks = 0
            if shared == "ready" and self.session is not None:
                self.state = "standby"
                self.session = None
                gc.collect()
                mlx = sys.modules.get("mlx.core")
                if hasattr(mlx, "clear_cache"):
                    mlx.clear_cache()
            return
        self.free_checks += 1
        if self.free_checks < 2 or self.session is not None or time.monotonic() < self.retry_after:
            return
        self.state = "loading"
        try:
            self.session = self.load(self.path)
            self.state = "ready"
        except Exception:
            self.state = "failed"
            self.retry_after = time.monotonic() + 60

    def transcribe(self, path):
        if self.session is None:
            return None
        return self.session.transcribe(path).text.strip()


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def send_result(self, status, body, content_type="text/plain"):
        payload = body.encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", content_type + "; charset=utf-8")
        self.send_header("Content-Length", str(len(payload)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(payload)

    def do_GET(self):
        if self.path != "/health":
            return self.send_result(404, "not found")
        state = self.server.worker.state
        self.send_result(200, json.dumps({"service": "qingyu-local-v1", "model": "Qwen3-ASR-0.6B",
                                          "ok": state == "ready", "state": state}), "application/json")

    def do_POST(self):
        if self.path != "/transcribe":
            return self.send_result(404, "not found")
        try:
            length = int(self.headers.get("Content-Length", "0"))
            if self.headers.get_content_type() != "application/json" or not 0 < length <= 65536:
                raise ValueError
            path = json.loads(self.rfile.read(length))["path"]
            if not isinstance(path, str) or not os.path.isabs(path) or not os.path.isfile(path):
                raise ValueError
        except (ValueError, KeyError, TypeError, OSError):
            return self.send_result(400, "invalid audio path")
        if self.server.worker.state != "ready":
            return self.send_result(503, "model not ready")
        try:
            text = self.server.executor.submit(self.server.worker.transcribe, path).result()
        except Exception:
            return self.send_result(500, "transcription failed")
        if text is None:
            return self.send_result(503, "model not ready")
        self.send_result(200 if text else 422, text or "empty transcript")


def serve(path):
    # Claim only the dedicated port, before importing MLX. Never signal the owner of either socket.
    with ThreadingHTTPServer(RESIDENT, Handler) as server, ThreadPoolExecutor(max_workers=1) as executor:
        server.worker, server.executor = Worker(path), executor
        threading.Thread(target=server.serve_forever, daemon=True).start()
        while True:
            executor.submit(server.worker.reconcile, shared_status()).result()
            time.sleep(2 if server.worker.state == "standby" else 6)


if __name__ == "__main__":
    os.environ["HF_HUB_OFFLINE"] = "1"
    os.environ["HF_HUB_DISABLE_TELEMETRY"] = "1"
    serve(sys.argv[1])
