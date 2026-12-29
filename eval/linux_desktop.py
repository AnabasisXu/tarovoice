"""Dictation on a real Linux desktop: a virtual microphone, a stand-in recognizer, real windows to paste into.

python3 eval/linux_desktop.py path/to/qingyu-cli
Needs a disposable machine with the packages listed in .github/workflows/linux-ci.yml. Only synthetic sound and text.
"""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import math
import os
from pathlib import Path
import pty
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
from threading import Thread
import time
import unittest
import wave

CLI = ""
HEARD = "嗯 那个 明天下午三点半开会 别迟到"
TONE = 440
AUDIO_SERVER = os.environ.get("QINGYU_TEST_AUDIO", "pulseaudio")


def wait_for(ready, what, seconds=10):
    until = time.monotonic() + seconds
    while time.monotonic() < until:
        value = ready()
        if value:
            return value
        time.sleep(0.03)
    raise AssertionError(f"timed out waiting for {what}")


class Recognizer:
    """Stands in for the SenseVoice worker and notes what the recording sounds like."""

    def __init__(self):
        self.reply, self.delay, self.recordings, self.server = (200, HEARD), 0, [], None

    def start(self):
        outer = self

        class Handler(BaseHTTPRequestHandler):
            def answer(self, code, text):
                data = text.encode()
                self.send_response(code)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

            def do_GET(self):
                self.answer(200, '{"ok":true,"model":"SenseVoiceSmall-int8"}')

            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                outer.recordings.append(listen(body["path"]))
                time.sleep(outer.delay)
                try:
                    self.answer(*outer.reply)
                except BrokenPipeError:
                    pass

            def log_message(self, *_):
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", 18413), Handler)
        Thread(target=self.server.serve_forever, daemon=True).start()

    def stop(self):
        self.server.shutdown()
        self.server.server_close()


def listen(path):
    """Length and pitch of a recording. The pitch is wrong when rate, width or channels are."""
    with wave.open(path) as f:
        assert (f.getframerate(), f.getnchannels(), f.getsampwidth()) == (16000, 1, 2)
        count = f.getnframes()
        samples = struct.unpack(f"<{count}h", f.readframes(count))
    loud = [s for s in samples if abs(s) > 200]
    middle = samples[count // 4: count * 3 // 4]
    crossings = sum(1 for a, b in zip(middle, middle[1:]) if (a < 0) != (b < 0))
    return dict(seconds=count / 16000, loud=len(loud) / max(count, 1), pitch=crossings / 2 / max(len(middle) / 16000, 1e-6))


class Desktop(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = Path(tempfile.mkdtemp(prefix="qy-"))
        cls.children = []
        cls.env = {k: v for k, v in os.environ.items() if k not in ("DISPLAY", "WAYLAND_DISPLAY", "QINGYU_DATA_DIR")}
        cls.env.update(HOME=str(cls.tmp), XDG_RUNTIME_DIR=str(cls.tmp / "run"), XDG_CONFIG_HOME=str(cls.tmp / "config"),
                       XDG_CACHE_HOME=str(cls.tmp / "cache"), LC_ALL="C.UTF-8")
        for name in ("run", "config", "cache"):
            (cls.tmp / name).mkdir(mode=0o700)
        cls.start_sound()
        cls.expected = json.loads(cls.cli("format", HEARD, "--json").stdout)["primaryText"]
        assert cls.expected and cls.expected != HEARD, cls.expected

    @classmethod
    def tearDownClass(cls):
        for child in reversed(cls.children):
            child.terminate()
        for child in cls.children:
            try:
                child.wait(3)
            except subprocess.TimeoutExpired:
                child.kill()
        shutil.rmtree(cls.tmp, ignore_errors=True)

    @classmethod
    def background(cls, *command, env=None, log=None):
        with open(cls.tmp / (log or Path(command[0]).name + ".log"), "ab") as out:
            child = subprocess.Popen(command, env=env or cls.env, stdin=subprocess.DEVNULL, stdout=out, stderr=out)
        cls.children.append(child)
        return child

    @classmethod
    def start_sound(cls):
        """One tone, playing for ever into a sink whose monitor is the default microphone."""
        run = lambda *c: subprocess.run(c, env=cls.env, capture_output=True, text=True)
        if AUDIO_SERVER == "pipewire":
            cls.sound = [cls.background("pipewire"), cls.background("wireplumber"), cls.background("pipewire-pulse")]
            wait_for(lambda: run("pactl", "info").returncode == 0, "pipewire-pulse")
            run("pactl", "load-module", "module-null-sink", "sink_name=mic")
        else:
            cls.sound = [cls.background("pulseaudio", "-n", "--exit-idle-time=-1", "--use-pid-file=no",
                                        "-L", "module-native-protocol-unix", "-L", "module-null-sink sink_name=mic")]
            wait_for(lambda: run("pactl", "info").returncode == 0, "pulseaudio")
        wait_for(lambda: "mic.monitor" in run("pactl", "list", "short", "sources").stdout, "the virtual microphone")
        wait_for(lambda: run("pactl", "set-default-source", "mic.monitor").returncode == 0
                 and "mic.monitor" in run("pactl", "get-default-source").stdout, "the default microphone")
        tone = cls.tmp / "tone.wav"
        with wave.open(str(tone), "wb") as f:
            f.setparams((1, 2, 48000, 0, "NONE", ""))
            f.writeframes(b"".join(struct.pack("<h", int(9000 * math.sin(2 * math.pi * TONE * i / 48000))) for i in range(48000 * 60)))
        cls.background("paplay", "--device=mic", str(tone))
        wait_for(lambda: "mic" in run("pactl", "list", "short", "sink-inputs").stdout or run("pactl", "list", "short", "sink-inputs").stdout, "the tone")

    @classmethod
    def cli(cls, *args, env=None, **kw):
        return subprocess.run([CLI, *args], env=env or cls.env, capture_output=True, text=True, timeout=20, stdin=subprocess.DEVNULL, **kw)

    def setUp(self):
        self.recognizer = Recognizer()
        self.recognizer.start()
        self.addCleanup(self.recognizer.stop)
        self.pressed(old=True)

    def pressed(self, old):
        """Forget the last press of the shortcut, so tests do not have to wait out the key repeat."""
        if old:
            (self.tmp / "run/qingyu-cli.pressed").unlink(missing_ok=True)

    def begin(self, *args, env=None, wait=True):
        """Starts a dictation the way a desktop does, and returns once it is recording."""
        child = subprocess.Popen([CLI, "dictate", *args], env=env or self.env, stdin=subprocess.DEVNULL,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.addCleanup(child.kill)
        if not wait:
            return child
        first = child.stderr.readline()
        self.assertIn("正在听", first, first + child.stderr.read() if child.poll() is not None else first)
        return child

    def end(self, child):
        out, err = child.communicate(timeout=15)
        return child.returncode, out, err

    def recordings(self):
        return sorted(p.name for p in (self.tmp / "cache/QingYuIME/audio").glob("*"))

    def test_enter_ends_the_recording_and_only_the_text_is_printed(self):
        master, slave = pty.openpty()
        child = subprocess.Popen([CLI, "dictate"], env=self.env, stdin=slave, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.assertIn("按回车结束", child.stderr.readline())
        time.sleep(1.5)
        os.write(master, b"\n")
        self.assertEqual(self.end(child)[:2], (0, self.expected + "\n"))
        heard = self.recognizer.recordings[0]
        self.assertAlmostEqual(heard["seconds"], 1.5, delta=0.5)
        self.assertGreater(heard["loud"], 0.9)
        self.assertAlmostEqual(heard["pitch"], TONE, delta=8)
        self.assertEqual(self.recordings(), [])
        os.close(master)
        os.close(slave)

    def test_arecord_records_when_parec_is_missing(self):
        tools = self.tmp / "only-arecord"
        tools.mkdir(exist_ok=True)
        (tools / "arecord").unlink(missing_ok=True)
        (tools / "arecord").symlink_to(shutil.which("arecord"))
        (self.tmp / ".asoundrc").write_text("pcm.!default pulse\nctl.!default pulse\n")
        child = self.begin(env={**self.env, "PATH": str(tools)})
        time.sleep(1)
        self.cli("dictate", "--stop")
        self.assertEqual(self.end(child)[:2], (0, self.expected + "\n"))
        self.assertAlmostEqual(self.recognizer.recordings[0]["pitch"], TONE, delta=8)

    def test_a_held_shortcut_is_one_press(self):
        child = self.begin("--toggle", wait=False)
        for _ in range(20):
            time.sleep(0.05)
            self.assertEqual(self.cli("dictate", "--toggle").returncode, 0)
        self.assertIn("正在听", child.stderr.readline())
        self.assertIsNone(child.poll())
        time.sleep(0.8)
        self.cli("dictate", "--toggle")
        self.assertEqual(self.end(child)[:2], (0, self.expected + "\n"))
        self.assertEqual(len(self.recognizer.recordings), 1)

    def test_a_press_while_the_text_is_on_its_way_starts_nothing(self):
        self.recognizer.delay = 1.5
        child = self.begin("--toggle")
        time.sleep(0.9)
        self.cli("dictate", "--toggle")
        wait_for(lambda: self.recognizer.recordings, "the recording")
        self.pressed(old=True)
        again = self.cli("dictate", "--toggle")
        self.assertIn("还在识别", again.stderr)
        self.assertEqual(self.end(child)[:2], (0, self.expected + "\n"))
        self.assertEqual(len(self.recognizer.recordings), 1)

    def test_cancelling_leaves_nothing_behind(self):
        for how in ("command", "ctrl-c"):
            child = self.begin()
            time.sleep(0.4)
            if how == "command":
                self.assertEqual(self.cli("dictate", "--cancel").returncode, 0)
            else:
                child.send_signal(signal.SIGINT)
            self.assertEqual(self.end(child)[:2], (130, ""), how)
            self.assertEqual((self.recognizer.recordings, self.recordings()), ([], []), how)
        self.assertEqual(self.cli("dictate", "--cancel").returncode, 1)

    def test_a_recording_survives_a_recognizer_that_is_not_running(self):
        self.recognizer.stop()
        child = self.begin()
        time.sleep(0.8)
        self.cli("dictate", "--stop")
        code, out, err = self.end(child)
        self.recognizer.start()
        self.assertEqual((code, out), (1, ""))
        kept = err.split("transcribe '")[1].split("'")[0]
        self.assertTrue(json.loads(self.cli("transcribe", kept, "--json").stdout)["ok"])
        os.unlink(kept)

    def test_a_killed_dictation_is_recovered_by_the_next(self):
        child = self.begin()
        time.sleep(1.6)
        child.kill()
        child.wait()
        child.stdout.close()
        child.stderr.close()
        child = self.begin()
        time.sleep(0.5)
        self.cli("dictate", "--stop")
        self.assertEqual(self.end(child)[0], 0)
        kept = self.recordings()
        self.assertEqual([name.startswith("recovered-") for name in kept], [True])
        (self.tmp / "cache/QingYuIME/audio" / kept[0]).unlink()

    def test_silence_and_very_short_recordings_say_so(self):
        self.recognizer.reply = (422, "no speech recognized")
        child = self.begin()
        time.sleep(0.6)
        self.cli("dictate", "--stop")
        code, out, err = self.end(child)
        self.assertEqual((code, out), (1, ""))
        self.assertIn("未检测到清晰语音", err)
        self.assertEqual(self.recordings(), [])

    def test_the_longest_recording_is_still_recognised(self):
        child = self.begin("--max-seconds", "1")
        code, out, err = self.end(child)
        self.assertEqual((code, out), (0, self.expected + "\n"))
        self.assertIn("最长时间", err)

    def test_without_sound_server_or_programs_the_reason_is_given(self):
        lost = self.cli("dictate", env={**self.env, "PULSE_SERVER": "unix:/nowhere", "ALSA_CONFIG_PATH": "/dev/null"})
        self.assertEqual(lost.returncode, 1)
        self.assertIn("无法开始录音（parec）", lost.stderr)
        none = self.cli("dictate", env={**self.env, "PATH": "/nowhere"})
        self.assertIn("pulseaudio-utils", none.stderr)
        paste = self.cli("dictate", "--paste")
        self.assertIn("没有找到图形桌面", paste.stderr)
        self.assertEqual(self.recognizer.recordings, [])

    # Windows

    def x11(self):
        number = ":87"
        self.background("Xvfb", number, "-screen", "0", "800x600x24")
        env = {**self.env, "DISPLAY": number}
        wait_for(lambda: subprocess.run(["xdotool", "getmouselocation"], env=env, capture_output=True).returncode == 0, "Xvfb")
        return env

    def test_x11_pastes_into_the_focused_window(self):
        env = self.x11()
        box = self.tmp / "tk.txt"
        self.background(sys.executable, "-c", TK_WINDOW, str(box), env=env, log="tk.log")
        wait_for(box.exists, "the window")
        child = self.begin("--toggle", "--paste", env=env)
        time.sleep(0.9)
        self.cli("dictate", "--toggle", "--paste", env=env)
        code, out, err = self.end(child)
        self.assertEqual((code, out), (0, ""), err)
        wait_for(lambda: box.read_text() == "paste " + self.expected, f"the text, got {box.read_text()!r}")
        self.assertNotIn(self.expected, err)
        clip = subprocess.run(["xclip", "-o", "-selection", "clipboard"], env=env, capture_output=True, text=True).stdout
        self.assertEqual(clip, self.expected)

        child = self.begin("--terminal", env=env)
        time.sleep(0.5)
        self.cli("dictate", "--stop", env=env)
        self.assertEqual(self.end(child)[0], 0)
        wait_for(lambda: box.read_text() == "terminal " + self.expected, f"Ctrl+Shift+V, got {box.read_text()!r}")

    def test_wayland_pastes_into_a_window_and_a_terminal(self):
        config = self.tmp / "sway.conf"
        config.write_text("xwayland disable\n")
        self.background("sway", "-c", str(config), env={**self.env, "WLR_BACKENDS": "headless", "WLR_LIBINPUT_NO_DEVICES": "1", "WLR_RENDERER": "pixman"})
        socket = wait_for(lambda: next((p for p in (self.tmp / "run").glob("wayland-*") if p.suffix != ".lock"), None), "sway")
        env = {**self.env, "WAYLAND_DISPLAY": socket.name, "GDK_BACKEND": "wayland", "LIBGL_ALWAYS_SOFTWARE": "1"}
        # Every real desktop has a keyboard. Without one, windows only start to listen after the first key.
        self.background("wtype", "-s", "60000", env=env)

        self.assertIn("可以直接按键", self.cli("config", env=env).stdout)

        typed = self.tmp / "terminal.txt"
        terminal = self.background("foot", "sh", "-c", f"touch {typed}; exec cat > {typed}", env=env)
        wait_for(typed.exists, "the terminal")
        time.sleep(0.5)
        child = self.begin("--toggle", "--terminal", env=env)
        time.sleep(0.9)
        self.cli("dictate", "--toggle", "--terminal", env=env)
        code, out, err = self.end(child)
        self.assertEqual((code, out), (0, ""), err)
        time.sleep(0.3)
        # The text waits on the line until someone presses Enter.
        self.assertEqual(typed.read_text(), "")
        subprocess.run(["wtype", "-k", "Return"], env=env, check=True)
        wait_for(lambda: typed.read_text() == self.expected + "\n", f"the terminal text, got {typed.read_text()!r}")
        terminal.terminate()
        terminal.wait()

        box = self.tmp / "gtk.txt"
        self.background("/usr/bin/python3", "-c", GTK_WINDOW, str(box), env=env, log="gtk.log")
        wait_for(box.exists, "the window")
        time.sleep(0.5)
        child = self.begin("--paste", env=env)
        time.sleep(0.5)
        self.cli("dictate", "--stop", env=env)
        code, out, err = self.end(child)
        self.assertEqual((code, out), (0, ""), err)
        wait_for(lambda: box.read_text() == self.expected, f"the text, got {box.read_text()!r}")

    def test_keys_live_in_the_keyring_and_not_in_the_settings(self):
        script = f"""set -e
printf x | gnome-keyring-daemon --unlock --components=secrets >/dev/null 2>&1
{CLI} config set engine groq >/dev/null
printf not-a-real-key | {CLI} key engine
{CLI} config --json
{CLI} key engine --delete >/dev/null
{CLI} config --json
{CLI} config set engine sensevoice >/dev/null"""
        done = subprocess.run(["dbus-run-session", "--", "bash", "-c", script], env=self.env, capture_output=True, text=True, timeout=30)
        lines = done.stdout.splitlines()
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual([json.loads(line)["engineKey"] for line in lines[1:]], [True, False])
        self.assertNotIn("not-a-real-key", (self.tmp / "config/QingYuIME/settings.json").read_text() + done.stdout)


TK_WINDOW = r"""
import pathlib, sys, tkinter
root = tkinter.Tk()
box = tkinter.Text(root)
box.pack()
out = pathlib.Path(sys.argv[1])
def show(word):
    def later():
        out.write_text(word + " " + root.clipboard_get(type="UTF8_STRING"))
    root.after(50, later)
    return "break"
box.bind("<Control-v>", lambda e: show("paste"))
box.bind("<Control-Shift-V>", lambda e: show("terminal"))
root.update()
box.focus_force()
root.after(300, lambda: out.write_text(""))
root.mainloop()
"""

GTK_WINDOW = r"""
import pathlib, sys, gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk
out = pathlib.Path(sys.argv[1])
window, entry = Gtk.Window(), Gtk.Entry()
window.add(entry)
entry.connect("changed", lambda e: out.write_text(e.get_text()))
window.connect("map-event", lambda *_: out.write_text(""))
window.show_all()
entry.grab_focus()
Gtk.main()
"""

if __name__ == "__main__":
    CLI = str(Path(sys.argv.pop(1)).resolve())
    unittest.main(verbosity=2)
