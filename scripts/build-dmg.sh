#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

VERSION="${1:-0.3.0}"
ARCH="$(uname -m)"
APP_PATH="$ROOT/dist/QingYu.app"

if [[ ! -d "$APP_PATH" ]] || [[ "${2:-}" == "--rebuild" ]]; then
  "$ROOT/scripts/build-app.sh" release
fi

codesign --verify --deep --strict "$APP_PATH"
if [[ "$(plutil -extract CFBundleShortVersionString raw "$APP_PATH/Contents/Info.plist")" != "$VERSION" ]]; then
  echo "DMG 版本与应用版本不一致，请先重新构建对应版本" >&2
  exit 1
fi

DMG_NAME="QingYu-v${VERSION}-${ARCH}.dmg"
DMG_PATH="$ROOT/dist/${DMG_NAME}"
STAGE_DIR="$(mktemp -d "$ROOT/.build/qingyu-dmg.XXXXXX")"
trap 'rm -rf "$STAGE_DIR"' EXIT

cp -R "$APP_PATH" "$STAGE_DIR/QingYu.app"
ln -s /Applications "$STAGE_DIR/Applications"

cat > "$STAGE_DIR/安装说明.txt" <<'TXT'
清语输入法 (QingYu · TaroBird Voice) 安装说明
========================================

1. 将「QingYu.app」拖入右侧的「Applications（应用程序）」文件夹。
2. 在「应用程序」中双击打开「清语输入法」。
   - 若提示「无法验证开发者」（本地/开源自签构建常见提示）：
     右键点击 QingYu.app → 选择「打开」→ 再次点击「打开」，
     或在「系统设置 → 隐私与安全性」底部点击「仍要打开」。
3. 首次打开会弹出 3 步快速上手向导：
   - 第 1 步：选择「本机千问（免费离线）」或任意在线语音识别（阿里千问 / 火山豆包 / Google Gemini 等，粘贴 API Key 即可）。
   - 第 2 步：选择快捷键（默认 ⌥ Space），按需允许「麦克风」和「辅助功能（自动上屏）」权限；也可以先跳过，在沙盒试写区体验。
   - 第 3 步：开始说话！

详细文档与在线 API Key 获取指引：
https://github.com/cloveric/tarobird-voice
TXT

echo "==> 正在制作 DMG: $DMG_PATH ..."
hdiutil create \
  -volname "清语输入法 ${VERSION}" \
  -srcfolder "$STAGE_DIR" \
  -ov \
  -format UDZO \
  -imagekey zlib-level=9 \
  "$DMG_PATH" >/dev/null

hdiutil verify "$DMG_PATH" >/dev/null
echo "==> 打包完成: $DMG_PATH ($(du -h "$DMG_PATH" | awk '{print $1}'))"
