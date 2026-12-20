#!/usr/bin/env python3
"""
TaroVoice Mobile LAN Bridge (v1)
Cross-platform (macOS + Windows) lightweight HTTP adapter that lets TaroVoice
iOS / Android phones upload recorded WAV audio over LAN / Tailscale to the
desktop's local 127.0.0.1:8412 Qwen3-ASR / SenseVoice service without modifying
the desktop loopback path protocol.

Protocol:
  GET  /v1/capabilities  -> JSON capability & upstream health report
  GET  /health           -> Alias of /v1/capabilities
  POST /v1/transcribe    -> Accepts multipart/form-data (field "file") or raw audio/wav
                            Returns JSON {"ok": true, "text": "...", "model": "...", "latency_ms": 123}
"""

from __future__ import annotations

import argparse
import email.parser
import email.policy
import json
import os
import socket
import tempfile
import time
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any, Dict, Optional, Tuple

SERVICE_ID = "tarovoice-mobile-bridge-v1"
PROTOCOL_VERSION = 1
MAX_AUDIO_BYTES = 16 * 1024 * 1024  # 16 MB (~8.5 min of 16kHz mono PCM16 WAV)
MAX_DURATION_SECONDS = 120


def probe_upstream(upstream: str, timeout: float = 4.0) -> Dict[str, Any]:
    base = upstream.rstrip("/")
    req = urllib.request.Request(f"{base}/health", method="GET")
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            status = resp.status
            raw = resp.read().decode("utf-8", errors="replace").strip()
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", errors="replace").strip()
        try:
            parsed = json.loads(raw)
        except Exception:
            parsed = {}
        return {
            "service": SERVICE_ID,
            "protocol": PROTOCOL_VERSION,
            "ok": False,
            "state": parsed.get("state", "busy"),
            "model": parsed.get("model", ""),
            "formats": ["audio/wav"],
            "sample_rate": 16000,
            "max_bytes": MAX_AUDIO_BYTES,
            "max_duration_seconds": MAX_DURATION_SECONDS,
            "upstream": base,
            "detail": f"upstream HTTP {err.code}",
        }
    except Exception as exc:
        return {
            "service": SERVICE_ID,
            "protocol": PROTOCOL_VERSION,
            "ok": False,
            "state": "offline",
            "model": "",
            "formats": ["audio/wav"],
            "sample_rate": 16000,
            "max_bytes": MAX_AUDIO_BYTES,
            "max_duration_seconds": MAX_DURATION_SECONDS,
            "upstream": base,
            "detail": f"cannot reach upstream {base}: {exc}",
        }

    # TaroBird shared Qwen3-ASR server returns plain "ok" on /health and JSON on /status
    if status == 200 and raw == "ok":
        try:
            with urllib.request.urlopen(f"{base}/status", timeout=timeout) as sresp:
                info = json.loads(sresp.read().decode("utf-8", errors="replace"))
            model_ok = info.get("modelPresent", True) is not False
            exiting = bool(info.get("exiting", False))
            state = "loading" if exiting else ("ready" if model_ok else "failed")
            return {
                "service": SERVICE_ID,
                "protocol": PROTOCOL_VERSION,
                "ok": state == "ready",
                "state": state,
                "model": "Qwen3-ASR-0.6B",
                "formats": ["audio/wav"],
                "sample_rate": 16000,
                "max_bytes": MAX_AUDIO_BYTES,
                "max_duration_seconds": MAX_DURATION_SECONDS,
                "upstream": base,
            }
        except Exception as exc:
            return {
                "service": SERVICE_ID,
                "protocol": PROTOCOL_VERSION,
                "ok": False,
                "state": "busy",
                "model": "",
                "formats": ["audio/wav"],
                "sample_rate": 16000,
                "max_bytes": MAX_AUDIO_BYTES,
                "max_duration_seconds": MAX_DURATION_SECONDS,
                "upstream": base,
                "detail": str(exc),
            }

    try:
        parsed = json.loads(raw)
    except Exception:
        parsed = {}

    ok = status == 200 and bool(parsed.get("ok"))
    model = str(parsed.get("model") or ("SenseVoice" if ":18413" in base else "Qwen3-ASR-0.6B"))
    state = str(parsed.get("state") or ("ready" if ok else "busy"))
    return {
        "service": SERVICE_ID,
        "protocol": PROTOCOL_VERSION,
        "ok": ok,
        "state": state,
        "model": model,
        "formats": ["audio/wav"],
        "sample_rate": 16000,
        "max_bytes": MAX_AUDIO_BYTES,
        "max_duration_seconds": MAX_DURATION_SECONDS,
        "upstream": base,
    }


def extract_audio_payload(content_type: str, body: bytes) -> Tuple[Optional[bytes], str]:
    ctype = (content_type or "").lower()
    if ctype.startswith("audio/wav") or ctype.startswith("audio/wave") or ctype.startswith("audio/x-wav") or ctype.startswith("application/octet-stream"):
        return (body if body else None), ".wav"

    if ctype.startswith("multipart/form-data"):
        header_bytes = f"Content-Type: {content_type}\r\nMIME-Version: 1.0\r\n\r\n".encode("utf-8")
        msg = email.parser.BytesParser(policy=email.policy.default).parsebytes(header_bytes + body)
        if msg.is_multipart():
            for part in msg.iter_parts():
                name = part.get_param("name", header="content-disposition")
                if name in ("file", "audio", "wav"):
                    payload = part.get_payload(decode=True)
                    if payload:
                        filename = part.get_filename() or "audio.wav"
                        ext = os.path.splitext(filename)[1].lower()
                        if ext not in (".wav", ".m4a", ".flac", ".ogg"):
                            ext = ".wav"
                        return payload, ext
    return None, ".wav"


def transcribe_via_upstream(upstream: str, audio_bytes: bytes, ext: str, timeout: float = 35.0) -> Tuple[int, Dict[str, Any]]:
    t0 = time.monotonic()
    fd, tmp_path = tempfile.mkstemp(prefix="tarovoice_mobile_", suffix=ext)
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(audio_bytes)

        payload = json.dumps({"path": tmp_path}).encode("utf-8")
        req = urllib.request.Request(
            f"{upstream.rstrip('/')}/transcribe",
            data=payload,
            headers={"Content-Type": "application/json"},
            method="POST",
        )
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                text = resp.read().decode("utf-8", errors="replace").strip()
                model = resp.headers.get("X-ASR-Model") or "Qwen3-ASR-0.6B"
                latency_ms = int((time.monotonic() - t0) * 1000)
                if not text:
                    return 422, {"ok": False, "error": "empty transcript", "latency_ms": latency_ms}
                return 200, {
                    "ok": True,
                    "text": text,
                    "model": model,
                    "latency_ms": latency_ms,
                }
        except urllib.error.HTTPError as err:
            err_body = err.read().decode("utf-8", errors="replace").strip()
            latency_ms = int((time.monotonic() - t0) * 1000)
            return err.code, {"ok": False, "error": err_body or f"HTTP {err.code}", "latency_ms": latency_ms}
        except Exception as exc:
            latency_ms = int((time.monotonic() - t0) * 1000)
            return 503, {"ok": False, "error": str(exc), "latency_ms": latency_ms}
    finally:
        try:
            os.unlink(tmp_path)
        except OSError:
            pass


class MobileBridgeHandler(BaseHTTPRequestHandler):
    def log_message(self, fmt: str, *args: Any) -> None:
        if getattr(self.server, "verbose", False):
            super().log_message(fmt, *args)

    def send_json(self, status: int, data: Dict[str, Any]) -> None:
        encoded = json.dumps(data, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(encoded)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(encoded)

    def do_GET(self) -> None:
        path = self.path.split("?", 1)[0]
        if path in ("/v1/capabilities", "/health"):
            info = probe_upstream(self.server.upstream)  # type: ignore[attr-defined]
            self.send_json(200 if info.get("ok") else 503, info)
            return
        self.send_json(404, {"ok": False, "error": "not found"})

    def do_POST(self) -> None:
        path = self.path.split("?", 1)[0]
        if path != "/v1/transcribe":
            self.send_json(404, {"ok": False, "error": "not found"})
            return
        try:
            length = int(self.headers.get("Content-Length", "0"))
        except ValueError:
            self.send_json(400, {"ok": False, "error": "invalid content-length"})
            return
        if length <= 0:
            self.send_json(400, {"ok": False, "error": "empty audio payload"})
            return
        if length > MAX_AUDIO_BYTES:
            self.send_json(413, {"ok": False, "error": f"audio exceeds {MAX_AUDIO_BYTES} bytes"})
            return

        body = self.rfile.read(length)
        audio_bytes, ext = extract_audio_payload(self.headers.get("Content-Type", ""), body)
        if not audio_bytes:
            self.send_json(400, {"ok": False, "error": "expected multipart/form-data file or audio/wav"})
            return

        status, result = transcribe_via_upstream(self.server.upstream, audio_bytes, ext)  # type: ignore[attr-defined]
        self.send_json(status, result)


def local_lan_ips() -> list[str]:
    ips: list[str] = []
    try:
        s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        s.connect(("8.8.8.8", 80))
        ips.append(s.getsockname()[0])
        s.close()
    except Exception:
        pass
    return ips


def create_server(host: str, port: int, upstream: str, verbose: bool = False) -> ThreadingHTTPServer:
    server = ThreadingHTTPServer((host, port), MobileBridgeHandler)
    server.upstream = upstream  # type: ignore[attr-defined]
    server.verbose = verbose  # type: ignore[attr-defined]
    return server


def main() -> None:
    parser = argparse.ArgumentParser(description="TaroVoice Mobile LAN Bridge (WAV upload -> local 8412 ASR)")
    parser.add_argument("--host", default="0.0.0.0", help="Bind host (default 0.0.0.0 for LAN / Tailscale)")
    parser.add_argument("--port", type=int, default=8415, help="Bind port (default 8415)")
    parser.add_argument("--upstream", default="http://127.0.0.1:8412", help="Local desktop ASR URL")
    parser.add_argument("--verbose", action="store_true", help="Log HTTP requests")
    args = parser.parse_args()

    srv = create_server(args.host, args.port, args.upstream, verbose=args.verbose)
    ips = local_lan_ips()
    print(f"TaroVoice Mobile Bridge listening on http://{args.host}:{args.port} -> upstream {args.upstream}")
    for ip in ips:
        print(f"  Phone LAN URL: http://{ip}:{args.port}")
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        srv.server_close()


if __name__ == "__main__":
    main()
