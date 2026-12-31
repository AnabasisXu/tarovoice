#!/usr/bin/env python3
"""
TaroVoice Mobile LAN Bridge (v1)
Cross-platform (macOS + Windows) lightweight HTTP adapter that lets TaroVoice
iOS / Android phones upload recorded WAV audio over LAN / Tailscale to the
desktop's local Qwen3-ASR, SenseVoice, X-ASR, Paraformer or TinyASR service without modifying
the desktop loopback path protocol.

Anyone who can reach the port can submit audio, and it travels over plain HTTP. Run it on
a network you trust, or bind it to a Tailscale address with --host.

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
import urllib.parse
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import PurePosixPath, PureWindowsPath
from typing import Any, Dict, Optional, Tuple

SERVICE_ID = "tarovoice-mobile-bridge-v1"
PROTOCOL_VERSION = 1
MAX_AUDIO_BYTES = 16 * 1024 * 1024  # 16 MB (~8.5 min of 16kHz mono PCM16 WAV)
MAX_DURATION_SECONDS = 120


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args: Any) -> None:
        return None


# The speech service is on this computer. A system-wide proxy must never see the request.
LOCAL = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect)


def local_service(url: str) -> str:
    """The speech service reads files by path, so only an address on this computer can work."""
    parts = urllib.parse.urlsplit(url)
    if (parts.scheme != "http" or parts.hostname not in ("127.0.0.1", "localhost", "::1")
            or parts.username is not None or parts.path not in ("", "/") or parts.query or parts.fragment):
        raise ValueError(f"upstream must be a local address such as http://127.0.0.1:8412, got {url!r}")
    return url.rstrip("/")


def model_label(value: Any, upstream: str, *, fallback: bool = True) -> str:
    """Local servers sometimes report an absolute directory instead of a model name."""
    name = value.strip() if isinstance(value, str) else ""
    if PurePosixPath(name).is_absolute() or PureWindowsPath(name).is_absolute() or name.startswith("~/"):
        name = PureWindowsPath(name).name
    if name or not fallback:
        return name
    presets = {18413: "SenseVoice", 18414: "X-ASR", 18415: "Paraformer", 18416: "TinyASR"}
    return presets.get(urllib.parse.urlsplit(upstream).port, "Qwen3-ASR-0.6B")


def health_object(raw: str) -> Dict[str, Any]:
    try:
        data = json.loads(raw)
    except ValueError:
        return {}
    return data if isinstance(data, dict) else {}


def probe_upstream(upstream: str, timeout: float = 4.0) -> Dict[str, Any]:
    base = upstream.rstrip("/")
    req = urllib.request.Request(f"{base}/health", method="GET")
    try:
        with LOCAL.open(req, timeout=timeout) as resp:
            status = resp.status
            raw = resp.read().decode("utf-8", errors="replace").strip()
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", errors="replace").strip()
        parsed = health_object(raw)
        return {
            "service": SERVICE_ID,
            "protocol": PROTOCOL_VERSION,
            "ok": False,
            "state": parsed.get("state", "busy"),
            "model": model_label(parsed.get("model"), base, fallback=False),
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
            with LOCAL.open(f"{base}/status", timeout=timeout) as sresp:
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

    parsed = health_object(raw)
    ok = status == 200 and bool(parsed.get("ok"))
    model = model_label(parsed.get("model"), base)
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


def extract_audio_payload(content_type: str, body: bytes) -> Optional[bytes]:
    ctype = (content_type or "").lower()
    if ctype.startswith("audio/wav") or ctype.startswith("audio/wave") or ctype.startswith("audio/x-wav") or ctype.startswith("application/octet-stream"):
        return body or None

    if ctype.startswith("multipart/form-data"):
        header_bytes = f"Content-Type: {content_type}\r\nMIME-Version: 1.0\r\n\r\n".encode("utf-8")
        msg = email.parser.BytesParser(policy=email.policy.default).parsebytes(header_bytes + body)
        if msg.is_multipart():
            for part in msg.iter_parts():
                name = part.get_param("name", header="content-disposition")
                if name in ("file", "audio", "wav"):
                    payload = part.get_payload(decode=True)
                    if payload:
                        return payload
    return None


def transcribe_via_upstream(upstream: str, audio_bytes: bytes, timeout: float = 35.0) -> Tuple[int, Dict[str, Any]]:
    t0 = time.monotonic()
    fd, tmp_path = tempfile.mkstemp(prefix="tarovoice_mobile_", suffix=".wav")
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
            with LOCAL.open(req, timeout=timeout) as resp:
                text = resp.read().decode("utf-8", errors="replace").strip()
                model = model_label(resp.headers.get("X-ASR-Model"), upstream)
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
    timeout = 30  # A phone that drops off Wi-Fi must not hold its thread forever.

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
        # The phone apps never send Origin. Browsers do, for any site the user has open.
        if self.headers.get("Origin"):
            self.send_json(403, {"ok": False, "error": "web pages cannot use this service"})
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

        try:
            body = self.rfile.read(length)
        except OSError:  # Timed out or reset. There is nobody left to answer.
            self.close_connection = True
            return
        # Half a recording would come back as a confident but truncated transcript.
        if len(body) != length:
            self.send_json(400, {"ok": False, "error": "upload was interrupted"})
            return
        audio_bytes = extract_audio_payload(self.headers.get("Content-Type", ""), body)
        if not audio_bytes:
            self.send_json(400, {"ok": False, "error": "expected multipart/form-data file or audio/wav"})
            return
        if audio_bytes[:4] != b"RIFF" or audio_bytes[8:12] != b"WAVE":
            self.send_json(415, {"ok": False, "error": "only WAV audio is supported"})
            return

        status, result = transcribe_via_upstream(self.server.upstream, audio_bytes)  # type: ignore[attr-defined]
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
    upstream = local_service(upstream)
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

    try:
        srv = create_server(args.host, args.port, args.upstream, verbose=args.verbose)
    except (ValueError, OSError) as exc:
        parser.exit(1, f"Cannot start: {exc}\n")
    ips = local_lan_ips()
    print(f"TaroVoice Mobile Bridge listening on http://{args.host}:{args.port} -> upstream {args.upstream}")
    for ip in ips:
        print(f"  Phone LAN URL: http://{ip}:{args.port}")
    if args.host in ("0.0.0.0", "::"):
        print("  Any device on this network can submit audio. Use --host to limit it to one address.")
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        srv.server_close()


if __name__ == "__main__":
    main()
