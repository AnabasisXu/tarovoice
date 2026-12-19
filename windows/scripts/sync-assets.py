#!/usr/bin/env python3
"""Sync localization tables and Windows icon assets from the macOS source of truth.

Usage:
  python3 windows/scripts/sync-assets.py          # regenerate i18n JSON + Windows icons (if sips/PIL available)
  python3 windows/scripts/sync-assets.py --check  # verify en.json / ja.json match Localizable.strings
"""
import argparse
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RESOURCES = ROOT / "Sources" / "QingYuApp" / "Resources"
MASTER_ICON = ROOT / "docs" / "assets" / "app-icon-macos.png"
MASTER_ICON_SIZE = 1024
# macOS master icon has HIG squircle padding + drop shadow; alpha >= 128 spans (100, 100, 924, 924).
# Crop to the solid tile so Windows taskbar/desktop/tray icons match native visual size at 16..256 px.
MASTER_TILE_SIZE = 824
I18N_OUT = ROOT / "windows" / "assets" / "i18n"
ICON_OUT = ROOT / "windows" / "assets" / "icons"
REWRITE_PRESETS_SRC = ROOT / "shared" / "rewrite-presets.json"
REWRITE_PRESETS_WIN = ROOT / "windows" / "assets" / "rewrite-presets.json"
REWRITE_PRESETS_SWIFT = ROOT / "Sources" / "QingYuCore" / "RewritePresetsData.swift"

UNESCAPE = {"n": "\n", "r": "\r", "t": "\t", '"': '"', "\\": "\\"}


def parse_strings(text: str) -> dict:
    """Parse Apple UTF-8 .strings files without requiring macOS plutil."""
    # Strip /* ... */ and // ... comments outside string literals.
    i, n = 0, len(text)
    tokens = []
    while i < n:
        ch = text[i]
        if ch.isspace():
            i += 1
        elif ch == "/" and i + 1 < n and text[i + 1] == "*":
            end = text.find("*/", i + 2)
            if end == -1:
                raise ValueError("Unterminated block comment in .strings")
            i = end + 2
        elif ch == "/" and i + 1 < n and text[i + 1] == "/":
            end = text.find("\n", i + 2)
            i = n if end == -1 else end + 1
        elif ch == '"':
            i += 1
            buf = []
            while i < n:
                c = text[i]
                if c == "\\" and i + 1 < n:
                    nxt = text[i + 1]
                    if nxt in UNESCAPE:
                        buf.append(UNESCAPE[nxt])
                        i += 2
                    elif nxt in ("U", "u") and i + 5 < n and re.fullmatch(r"[0-9a-fA-F]{4}", text[i + 2 : i + 6]):
                        buf.append(chr(int(text[i + 2 : i + 6], 16)))
                        i += 6
                    else:
                        buf.append(nxt)
                        i += 2
                elif c == '"':
                    i += 1
                    break
                else:
                    buf.append(c)
                    i += 1
            tokens.append("".join(buf))
        elif ch in ("=", ";"):
            tokens.append(ch)
            i += 1
        else:
            raise ValueError(f"Unexpected char {ch!r} at offset {i}")

    result = {}
    idx = 0
    while idx < len(tokens):
        if idx + 3 >= len(tokens) or tokens[idx + 1] != "=" or tokens[idx + 3] != ";":
            raise ValueError(f"Malformed entry near token {tokens[idx:idx+4]!r}")
        result[tokens[idx]] = tokens[idx + 2]
        idx += 4
    return result


def load_strings(path: Path) -> dict:
    raw = path.read_text(encoding="utf-8")
    parsed = parse_strings(raw)
    if shutil.which("plutil"):
        proc = subprocess.run(
            ["plutil", "-convert", "json", "-o", "-", str(path)],
            check=True,
            capture_output=True,
            text=True,
        )
        ref = json.loads(proc.stdout)
        if parsed != ref:
            diff_keys = sorted(set(parsed) ^ set(ref) | {k for k in parsed if parsed.get(k) != ref.get(k)})
            raise AssertionError(f"Parser mismatch vs plutil on {path.name}: {diff_keys[:5]}")
    return dict(sorted(parsed.items()))


def build_ico_from_pngs(png_by_size: dict, out_ico: Path) -> None:
    """Write a standard PNG-compressed multi-resolution Windows .ico file."""
    sizes = sorted(png_by_size.keys())
    header = struct.pack("<HHH", 0, 1, len(sizes))
    entries = []
    blobs = []
    offset = 6 + 16 * len(sizes)
    for size in sizes:
        data = png_by_size[size]
        w_byte = 0 if size >= 256 else size
        h_byte = 0 if size >= 256 else size
        entries.append(struct.pack("<BBBBHHII", w_byte, h_byte, 0, 0, 1, 32, len(data), offset))
        blobs.append(data)
        offset += len(data)
    out_ico.write_bytes(header + b"".join(entries) + b"".join(blobs))


def resize_png(src: Path, size: int, dst: Path) -> None:
    if shutil.which("sips"):
        subprocess.run(["sips", "-z", str(size), str(size), str(src), "--out", str(dst)],
                       check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return
    try:
        from PIL import Image
        with Image.open(src) as im:
            im.convert("RGBA").resize((size, size), Image.Resampling.LANCZOS).save(dst, "PNG")
        return
    except ImportError:
        pass
    raise RuntimeError("Neither macOS sips nor Python Pillow is available to resize icons.")


def crop_master_tile(src: Path, dst: Path) -> None:
    if shutil.which("sips"):
        probe = subprocess.run(
            ["sips", "-g", "pixelWidth", "-g", "pixelHeight", str(src)],
            check=True,
            capture_output=True,
            text=True,
        )
        dims = {}
        for line in probe.stdout.splitlines():
            if ":" in line:
                k, v = line.split(":", 1)
                dims[k.strip()] = v.strip()
        w, h = int(dims["pixelWidth"]), int(dims["pixelHeight"])
        if (w, h) != (MASTER_ICON_SIZE, MASTER_ICON_SIZE):
            raise ValueError(f"Expected {MASTER_ICON_SIZE}x{MASTER_ICON_SIZE} master icon, got {w}x{h}")
        subprocess.run(
            ["sips", "-c", str(MASTER_TILE_SIZE), str(MASTER_TILE_SIZE), str(src), "--out", str(dst)],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        return
    try:
        from PIL import Image
        with Image.open(src) as im:
            if im.size != (MASTER_ICON_SIZE, MASTER_ICON_SIZE):
                raise ValueError(f"Expected {MASTER_ICON_SIZE}x{MASTER_ICON_SIZE} master icon, got {im.size}")
            inset = (MASTER_ICON_SIZE - MASTER_TILE_SIZE) // 2
            box = (inset, inset, inset + MASTER_TILE_SIZE, inset + MASTER_TILE_SIZE)
            im.convert("RGBA").crop(box).save(dst, "PNG")
        return
    except ImportError:
        pass
    raise RuntimeError("Neither macOS sips nor Python Pillow is available to crop icons.")


def sync_icons() -> None:
    ICON_OUT.mkdir(parents=True, exist_ok=True)
    if not MASTER_ICON.is_file():
        raise FileNotFoundError(f"Missing master icon: {MASTER_ICON}")
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)
        tile = tmp_path / "tile.png"
        crop_master_tile(MASTER_ICON, tile)
        pngs = {}
        for size in (16, 20, 24, 32, 48, 64, 128, 256):
            p = tmp_path / f"icon_{size}.png"
            resize_png(tile, size, p)
            pngs[size] = p.read_bytes()
        build_ico_from_pngs(pngs, ICON_OUT / "qingyu.ico")
        (ICON_OUT / "tray-32.png").write_bytes(pngs[32])
        (ICON_OUT / "icon-256.png").write_bytes(pngs[256])
    print(f"Synced icons -> {ICON_OUT}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true", help="Verify generated i18n JSON matches .strings")
    parser.add_argument("--skip-icons", action="store_true", help="Skip regenerating .ico / tray PNG")
    args = parser.parse_args()

    I18N_OUT.mkdir(parents=True, exist_ok=True)
    for lang in ("en", "ja"):
        src = RESOURCES / f"{lang}.lproj" / "Localizable.strings"
        dst = I18N_OUT / f"{lang}.json"
        table = load_strings(src)
        rendered = json.dumps(table, ensure_ascii=False, indent=2) + "\n"
        if args.check:
            if not dst.is_file() or dst.read_text(encoding="utf-8") != rendered:
                print(f"OUT OF SYNC: {dst} does not match {src}", file=sys.stderr)
                return 1
            print(f"OK: {dst.name} ({len(table)} entries)")
        else:
            dst.write_text(rendered, encoding="utf-8")
            print(f"Wrote {dst} ({len(table)} entries)")

    if not REWRITE_PRESETS_SRC.is_file():
        print(f"MISSING SOURCE: {REWRITE_PRESETS_SRC}", file=sys.stderr)
        return 1
    presets_raw = REWRITE_PRESETS_SRC.read_text(encoding="utf-8")
    presets_obj = json.loads(presets_raw)
    presets_rendered = json.dumps(presets_obj, ensure_ascii=False, indent=2) + "\n"
    swift_rendered = (
        "// Generated from shared/rewrite-presets.json via windows/scripts/sync-assets.py.\n"
        "// Do not edit by hand.\n"
        "import Foundation\n\n"
        "enum RewritePresetsData {\n"
        '    static let json = #"""\n'
        + presets_rendered
        + '"""#\n'
        "}\n"
    )
    if args.check:
        if not REWRITE_PRESETS_WIN.is_file() or REWRITE_PRESETS_WIN.read_text(encoding="utf-8") != presets_rendered:
            print(f"OUT OF SYNC: {REWRITE_PRESETS_WIN} does not match {REWRITE_PRESETS_SRC}", file=sys.stderr)
            return 1
        if not REWRITE_PRESETS_SWIFT.is_file() or REWRITE_PRESETS_SWIFT.read_text(encoding="utf-8") != swift_rendered:
            print(f"OUT OF SYNC: {REWRITE_PRESETS_SWIFT} does not match {REWRITE_PRESETS_SRC}", file=sys.stderr)
            return 1
        print(f"OK: rewrite-presets synced ({len(presets_obj.get('presets', []))} presets)")
    else:
        REWRITE_PRESETS_WIN.parent.mkdir(parents=True, exist_ok=True)
        REWRITE_PRESETS_WIN.write_text(presets_rendered, encoding="utf-8")
        REWRITE_PRESETS_SWIFT.write_text(swift_rendered, encoding="utf-8")
        print(f"Wrote {REWRITE_PRESETS_WIN} and {REWRITE_PRESETS_SWIFT}")

    if args.check:
        for req in ("qingyu.ico", "tray-32.png", "icon-256.png"):
            p = ICON_OUT / req
            if not p.is_file() or p.stat().st_size == 0:
                print(f"MISSING ICON: {p}", file=sys.stderr)
                return 1
        print("OK: Windows icons present")
        return 0

    if not args.skip_icons:
        sync_icons()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
