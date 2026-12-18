"""The managed worker tested via an in-process socket pair. No TCP listener or model download."""
import importlib.util
import json
from pathlib import Path
import socket
import types
import unittest
from concurrent.futures import ThreadPoolExecutor
from unittest.mock import Mock

spec = importlib.util.spec_from_file_location(
    "qingyu_local", Path(__file__).resolve().parents[1] / "Sources/QingYuApp/Resources/qingyu_local.py")
local = importlib.util.module_from_spec(spec)
spec.loader.exec_module(local)


def exchange(worker, path, payload=None, **headers):
    with ThreadPoolExecutor(max_workers=1) as executor:
        server = types.SimpleNamespace(worker=worker, executor=executor)
        a, b = socket.socketpair()
        with a, b:
            body = b"" if payload is None else json.dumps(payload).encode()
            method = "GET" if payload is None else "POST"
            headers.setdefault("Content-Type", "application/json")
            headers["Content-Length"] = len(body)
            head = "".join(f"{key}: {value}\r\n" for key, value in headers.items())
            a.sendall(f"{method} {path} HTTP/1.0\r\n{head}\r\n".encode() + body)
            a.shutdown(socket.SHUT_WR)
            local.Handler(b, ("127.0.0.1", 0), server)
            b.shutdown(socket.SHUT_WR)
            result = a.makefile("rb")
            with result:
                response, data = result.read().split(b"\r\n\r\n", 1)
            return int(response.split()[1]), data.decode()


class ResidentTests(unittest.TestCase):
    def test_shared_service_prevents_load_and_wins_after_recovery(self):
        load = Mock()
        worker = local.Worker("fixture", load)
        for state in ["ready", "absent", "ready", "busy", "busy", "absent"]:
            worker.reconcile(state)
        load.assert_not_called()
        worker.reconcile("absent")
        worker.reconcile("absent")
        load.assert_called_once()
        self.assertEqual(worker.state, "ready")
        worker.reconcile("ready")
        self.assertIsNone(worker.session)
        self.assertEqual(worker.state, "standby")
        self.assertFalse(json.loads(exchange(worker, "/health")[1])["ok"])

    def test_shared_probe(self):
        connection = Mock()
        reply = connection.return_value.getresponse.return_value
        for code, body, expected in [(200, b'{"ok":true,"model":"Qwen3-ASR-0.6B"}', "ready"),
                                     (200, b'{"ok":false}', "busy"), (503, b'', "busy"),
                                     (200, b'{"ok":true}', "unconfirmed"), (200, b'{}', "foreign"),
                                     (302, b'', "foreign"), (200, b'html', "foreign")]:
            reply.status, reply.read.return_value = code, body
            self.assertEqual(local.shared_status(connection), expected)
        for error, state in [(ConnectionRefusedError(), "absent"), (TimeoutError(), "busy")]:
            connection.return_value.request.side_effect = error
            self.assertEqual(local.shared_status(connection), state)

    def test_health_and_transcription(self):
        session = Mock()
        session.transcribe.return_value.text = "  明天下午三点开会。 "
        worker = local.Worker("fixture", lambda _: session)
        payload = {"path": str(Path(__file__).resolve())}
        self.assertEqual(exchange(worker, "/transcribe", payload)[0], 503)
        worker.reconcile("absent")
        worker.reconcile("absent")
        code, data = exchange(worker, "/health")
        self.assertEqual(code, 200)
        self.assertEqual(json.loads(data), {"service": "qingyu-local-v1", "model": "Qwen3-ASR-0.6B",
                                           "ok": True, "state": "ready"})
        self.assertEqual(exchange(worker, "/transcribe", payload), (200, "明天下午三点开会。"))
        self.assertEqual(exchange(worker, "/transcribe", {})[0], 400)
        self.assertEqual(exchange(worker, "/transcribe", payload, **{"Content-Type": "text/plain"})[0], 400)
        session.transcribe.return_value.text = " "
        self.assertEqual(exchange(worker, "/transcribe", payload)[0], 422)
        session.transcribe.side_effect = ValueError("private path")
        self.assertEqual(exchange(worker, "/transcribe", payload), (500, "transcription failed"))

    def test_load_failure_has_backoff(self):
        load = Mock(side_effect=ValueError("bad weights"))
        worker = local.Worker("fixture", load)
        for _ in range(5):
            worker.reconcile("absent")
        load.assert_called_once()
        self.assertEqual(worker.state, "failed")
        self.assertFalse(json.loads(exchange(worker, "/health")[1])["ok"])

    def test_no_load_when_resident_port_taken(self):
        from unittest.mock import patch
        with patch.object(local, "ThreadingHTTPServer", side_effect=OSError("in use")) as server, \
                patch.object(local, "Worker") as worker:
            with self.assertRaises(OSError):
                local.serve("fixture")
            server.assert_called_once_with(("127.0.0.1", 18412), local.Handler)
            worker.assert_not_called()
