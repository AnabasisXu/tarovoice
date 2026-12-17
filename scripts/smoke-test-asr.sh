#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CLI="$ROOT/dist/qingyu-cli"
if [[ ! -x "$CLI" ]]; then
  echo "请先运行 ./scripts/build-app.sh" >&2
  exit 1
fi

TMP_DIR="$(mktemp -d /tmp/qingyu-smoke.XXXXXX)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "=== 1. 本机 Qwen3-ASR 健康检查 ==="
"$CLI" health

FFMPEG_BIN="$(command -v ffmpeg || true)"
if [[ -z "$FFMPEG_BIN" ]]; then
  echo "未找到 ffmpeg（可通过 brew install ffmpeg 安装）" >&2
  exit 1
fi

echo "=== 2. 使用 macOS say 生成合成测试音频（非真实人声，纯本地） ==="
say -v 'Tingting' -o "$TMP_DIR/meeting.aiff" "明天下午三点半开产品评审会。"
say -v 'Tingting' -o "$TMP_DIR/mixed.aiff" "嗯那个，我们今天把 Mac 上的 Typeless 替代原型跑通，不对是先用 Qwen3 ASR 测一下延迟，然后再接 API 做口语润色，顺便支持一下 GitHub。"
"$FFMPEG_BIN" -loglevel error -y -i "$TMP_DIR/meeting.aiff" -ac 1 -ar 16000 -c:a pcm_s16le "$TMP_DIR/meeting.wav"
"$FFMPEG_BIN" -loglevel error -y -i "$TMP_DIR/mixed.aiff" -ac 1 -ar 16000 -c:a pcm_s16le "$TMP_DIR/mixed.wav"

echo "=== 3. 端到端链路测试：合成音频 -> 127.0.0.1:8412 -> 词库/排版/候选/联想 ==="
"$CLI" transcribe "$TMP_DIR/meeting.wav" --scene chat --data-dir "$TMP_DIR/data"
echo "---"
"$CLI" transcribe "$TMP_DIR/mixed.wav" --scene general --data-dir "$TMP_DIR/data"
