#!/usr/bin/env bash
# Builds the static Linux command line and packs it with the optional local recognizers.
# Usage: scripts/package-linux.sh x64|arm64
set -euo pipefail
cd "$(dirname "$0")/.."

case "${1:-}" in
  x64) target=x86_64-unknown-linux-musl ;;
  arm64) target=aarch64-unknown-linux-musl ;;
  *) echo "Usage: $0 x64|arm64" >&2; exit 2 ;;
esac
version=$(sed -n 's/^version = "\(.*\)"/\1/p' windows/Cargo.toml | head -1)
name="QingYu-CLI-v$version-linux-$1"

(cd windows && ${CARGO_BUILD:-cargo build} --release --locked --target "$target" -p qingyu-cli)
binary="${CARGO_TARGET_DIR:-windows/target}/$target/release/qingyu-cli"

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/$name"
install -m 755 "$binary" "$stage/$name/"
install -m 644 LICENSE NOTICE docs/LINUX.md scripts/sensevoice-worker.cjs scripts/tinyasr-worker.cjs scripts/xasr-worker.cjs "$stage/$name/"
mkdir -p windows/dist
# Without the Mac file attributes and the name of whoever packed it.
COPYFILE_DISABLE=1 tar -C "$stage" --no-xattrs --numeric-owner -czf "windows/dist/$name.tar.gz" "$name"
echo "windows/dist/$name.tar.gz"
