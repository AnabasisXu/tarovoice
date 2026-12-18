#!/usr/bin/env bash
# Refresh all GitHub and website screenshots using only the packaged app's demo data.
set -euo pipefail
cd "$(dirname "$0")/.."
app="${1:-dist/QingYu.app}/Contents/MacOS/QingYuApp"
test -x "$app" || { echo "Build QingYu.app first with ./scripts/build-app.sh release" >&2; exit 1; }
mkdir -p .build
out="$(mktemp -d "$PWD/.build/readme.XXXXXXXX")"
trap 'rm -rf "$out"' EXIT
mkdir "$out/assets"
for lang in en zh-Hans ja; do
    dir="$out/$lang"
    "$app" --render-previews "$dir" --language "$lang"
    suffix="-$lang"
    if [[ $lang == zh-Hans ]]; then suffix=""; fi
    for name in hero-banner panels-light panels-dark edit; do
        cp "$dir/$name.png" "$out/assets/$name$suffix.png"
    done
    for name in sandbox-light lexicon-light engines-light hud-light hud-dark; do
        cp "$dir/v03-$name.png" "$out/assets/$name$suffix.png"
    done
    cp "$dir/welcome-local.png" "$out/assets/onboarding-light$suffix.png"
done
cp "$out/assets/"*.png docs/assets/
