#!/usr/bin/env python3
"""Every place that carries the app version must agree with windows/Cargo.toml.

Homepages and the website link to published downloads, so they may lag behind while a
release is being prepared. Each of them must still name one single version throughout.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
V = r"(\d+\.\d+\.\d+)"
SOURCES = {
    "scripts/build-app.sh": rf"CFBundleShortVersionString</key>\s*<string>{V}<",
    "scripts/build-dmg.sh": rf'VERSION="\$\{{1:-{V}\}}"',
    "windows/scripts/build-windows.ps1": rf'\$Version = "{V}"',
    "windows/scripts/installer.nsi": rf'APP_VERSION "{V}"',
    "windows/crates/qingyu-app/qingyu.manifest": rf'version="{V}\.0" processorArchitecture="\*" name="com\.tarobird',
    "windows/README.md": rf"(?:-v|`v|-Version \"){V}",
    ".github/workflows/windows-ci.yml": rf'(?:-Version "|QingYu-v){V}',
    "docs/DEVELOPMENT.md": rf"(?:QingYu-v|build-dmg\.sh ){V}",
}
PAGES = ["README.md", "README.zh-CN.md", "README.ja.md", "docs/index.html", "docs/zh-CN/index.html", "docs/ja/index.html"]


def main() -> int:
    read = lambda name: (ROOT / name).read_text(encoding="utf-8")
    expected = re.search(rf'^version = "{V}"', read("windows/Cargo.toml"), re.M).group(1)
    problems = []
    for name, pattern in SOURCES.items():
        found = set(re.findall(pattern, read(name)))
        if found != {expected}:
            problems.append(f"{name}: expected {expected}, found {sorted(found) or 'nothing'}")
    locked = set(re.findall(rf'name = "qingyu-[a-z]+"\nversion = "{V}"', read("windows/Cargo.lock")))
    if locked != {expected}:
        problems.append(f"windows/Cargo.lock: expected {expected}, found {sorted(locked)}")
    if not re.search(rf"^## v{re.escape(expected)} ", read("CHANGELOG.md"), re.M):
        problems.append(f"CHANGELOG.md: no entry for v{expected}")
    linked = {name: set(re.findall(rf"releases/download/v{V}/QingYu-(?:CLI-)?v?{V}", read(name))) for name in PAGES}
    for name, pairs in linked.items():
        if len({v for pair in pairs for v in pair}) != 1:
            problems.append(f"{name}: download links name several versions {sorted(pairs)}")
    if len({frozenset(pairs) for pairs in linked.values()}) != 1:
        problems.append("The three languages link to different versions")
    print("\n".join(problems) or f"OK: {expected}")
    return bool(problems)


if __name__ == "__main__":
    sys.exit(main())
