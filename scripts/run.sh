#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/dist/QingYu.app"
DATA_DIR="$ROOT/data"
mkdir -p "$DATA_DIR"

if [[ ! -d "$APP" ]]; then
  echo "尚未打包，请先运行: ./scripts/build-app.sh" >&2
  exit 1
fi

export QINGYU_DATA_DIR="$DATA_DIR"
echo "启动清语输入法（独立数据目录: $DATA_DIR）..."
open "$APP" --env QINGYU_DATA_DIR="$DATA_DIR"
