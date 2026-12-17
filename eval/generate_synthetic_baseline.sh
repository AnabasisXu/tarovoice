#!/usr/bin/env bash
# Generates a deterministic, SYNTHETIC-ONLY acoustic stress baseline using macOS `say` + `ffmpeg`.
# WARNING: This does NOT replace real human recordings, real accents, or real environmental noise.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/eval/generated"
rm -rf "$OUT"
mkdir -p "$OUT"

FFMPEG="${FFMPEG:-/opt/homebrew/bin/ffmpeg}"

gen_clean() {
  local id="$1" voice="$2" rate="$3" text="$4"
  say -v "$voice" -r "$rate" -o "$OUT/$id.aiff" "$text"
  "$FFMPEG" -loglevel error -y -i "$OUT/$id.aiff" -ac 1 -ar 16000 -c:a pcm_s16le "$OUT/$id.wav"
  rm -f "$OUT/$id.aiff"
}

gen_noisy() {
  local id="$1" voice="$2" rate="$3" noise_amp="$4" text="$5"
  say -v "$voice" -r "$rate" -o "$OUT/$id.aiff" "$text"
  "$FFMPEG" -loglevel error -y -i "$OUT/$id.aiff" \
    -f lavfi -i "anoisesrc=color=pink:sample_rate=16000:seed=42:amplitude=$noise_amp" \
    -filter_complex "[0:a]aresample=16000,aformat=channel_layouts=mono[s];[s][1:a]amix=inputs=2:duration=first:normalize=0" \
    -ac 1 -ar 16000 -c:a pcm_s16le "$OUT/$id.wav"
  rm -f "$OUT/$id.aiff"
}

gen_reverb() {
  local id="$1" voice="$2" rate="$3" text="$4"
  say -v "$voice" -r "$rate" -o "$OUT/$id.aiff" "$text"
  "$FFMPEG" -loglevel error -y -i "$OUT/$id.aiff" \
    -af "highpass=f=220,lowpass=f=3600,aecho=0.8:0.7:45|90:0.28|0.18" \
    -ac 1 -ar 16000 -c:a pcm_s16le "$OUT/$id.wav"
  rm -f "$OUT/$id.aiff"
}

echo "==> 生成 16 条可复现合成基线样本（非真实人声）..."

# 1. short (3)
gen_clean "syn_short_01" "Tingting" 190 "明天下午三点半开产品评审会。"
gen_clean "syn_short_02" "Tingting" 220 "收到，我马上看一下文档，晚点回复你。"
gen_clean "syn_short_03" "Tingting" 185 "今天不要发布，先把这个权限问题排查清楚。"

# 2. long (2)
gen_clean "syn_long_01" "Tingting" 195 "第一，按住快捷键就能开始说话，松开后先显示一个可编辑的结果。第二，日常沟通里经常会夹杂很多嗯啊之类的口水话，还需要一层轻量的上下文润色。第三，涉及私人备忘录时，完全在本地完成识别更安心。"
gen_clean "syn_long_02" "Tingting" 210 "这次评审我们主要确认三个排期节点，下周一前完成词库冲突检测和导入预览，下周三前收集五十条真实录音跑完对比测试，如果噪声场景下错误率偏高，再决定是否升级本地模型或者接入在线接口。"

# 3. noisy_sim (4) — deterministic pink noise & far-field bandpass/echo
gen_noisy "syn_noisy_01" "Tingting" 190 0.04 "请把这份需求文档发给张总，下午四点前需要确认。"
gen_noisy "syn_noisy_02" "Tingting" 190 0.12 "今天不要发给李明，等预算从一千二百元调到一千五百元再发。"
gen_noisy "syn_noisy_03" "Tingting" 190 0.25 "明天两点开会，不对，是三点半在三号会议室。"
gen_reverb "syn_noisy_04" "Tingting" 185 "当前本地服务运行正常，没有发现延迟异常。"

# 4. accent_sim (3) — distinct macOS regional/timbre voices (explicitly tagged, NOT real dialect accents)
gen_clean "syn_accent_01" "Meijia" 190 "这个原型方案的优先级很高，麻烦大家先确认交互细节。"
gen_clean "syn_accent_02" "Meijia" 205 "如果无法连接本地服务，先把文字复制到剪贴板，不要直接丢弃。"
gen_clean "syn_accent_03" "Sinji" 190 "听日下昼三点半开会，记得带埋份需求文档。"

# 5. bilingual_terms (4) — tech terms, numbers, negations, names
gen_clean "syn_bi_01" "Tingting" 185 "我们在 macOS 上用 SwiftUI 和 AppKit 开发清语输入法，没有依赖第三方库。"
gen_clean "syn_bi_02" "Tingting" 180 "先把原型推送到 GitHub，顺便在 Xcode 里跑一遍单元测试。"
gen_clean "syn_bi_03" "Tingting" 185 "请核对 3.14 版本和 100% 覆盖率，本地端口 8412 不要改动。"
gen_clean "syn_bi_04" "Tingting" 180 "用 Qwen3 ASR 测一下延迟，然后再通过 API 接入轻量润色。"

cat > "$OUT/synthetic_manifest.json" <<'JSON'
{
  "dataset_type": "SYNTHETIC_TTS_BASELINE_NOT_REAL_SPEECH",
  "description": "由 macOS say 与 ffmpeg 确定性生成的合成基线（16 条）。仅用于验证评测脚本可复现性与观察粗粒度短板，不可代表真实人声、口音或环境噪声体验。",
  "samples": [
    {"id": "syn_short_01", "category": "short", "scene": "chat", "speaker": "Tingting(zh_CN)", "environment": "clean_tts", "audio_path": "eval/generated/syn_short_01.wav", "reference": "明天下午三点半开产品评审会。", "expected_terms": ["产品评审会"], "expected_numbers": ["三点半"], "expected_negations": []},
    {"id": "syn_short_02", "category": "short", "scene": "chat", "speaker": "Tingting(zh_CN,fast)", "environment": "clean_tts", "audio_path": "eval/generated/syn_short_02.wav", "reference": "收到，我马上看一下文档，晚点回复你。", "expected_terms": ["文档"], "expected_numbers": [], "expected_negations": []},
    {"id": "syn_short_03", "category": "short", "scene": "general", "speaker": "Tingting(zh_CN)", "environment": "clean_tts", "audio_path": "eval/generated/syn_short_03.wav", "reference": "今天不要发布，先把这个权限问题排查清楚。", "expected_terms": ["权限", "排查"], "expected_numbers": [], "expected_negations": ["不要"]},

    {"id": "syn_long_01", "category": "long", "scene": "notes", "speaker": "Tingting(zh_CN)", "environment": "clean_tts", "audio_path": "eval/generated/syn_long_01.wav", "reference": "第一，按住快捷键就能开始说话，松开后先显示一个可编辑的结果。第二，日常沟通里经常会夹杂很多嗯啊之类的口水话，还需要一层轻量的上下文润色。第三，涉及私人备忘录时，完全在本地完成识别更安心。", "expected_terms": ["快捷键", "轻量", "上下文"], "expected_numbers": ["第一", "第二", "第三"], "expected_negations": []},
    {"id": "syn_long_02", "category": "long", "scene": "general", "speaker": "Tingting(zh_CN,fast)", "environment": "clean_tts", "audio_path": "eval/generated/syn_long_02.wav", "reference": "这次评审我们主要确认三个排期节点，下周一前完成词库冲突检测和导入预览，下周三前收集五十条真实录音跑完对比测试，如果噪声场景下错误率偏高，再决定是否升级本地模型或者接入在线接口。", "expected_terms": ["评审", "词库"], "expected_numbers": ["三个", "五十"], "expected_negations": []},

    {"id": "syn_noisy_01", "category": "noisy_sim", "scene": "general", "speaker": "Tingting(zh_CN)", "environment": "pink_noise_0.04", "audio_path": "eval/generated/syn_noisy_01.wav", "reference": "请把这份需求文档发给张总，下午四点前需要确认。", "expected_terms": ["需求文档", "张总"], "expected_numbers": ["四点"], "expected_negations": []},
    {"id": "syn_noisy_02", "category": "noisy_sim", "scene": "general", "speaker": "Tingting(zh_CN)", "environment": "pink_noise_0.12", "audio_path": "eval/generated/syn_noisy_02.wav", "reference": "今天不要发给李明，等预算从一千二百元调到一千五百元再发。", "expected_terms": ["李明"], "expected_numbers": ["一千二百", "一千五百"], "expected_negations": ["不要"]},
    {"id": "syn_noisy_03", "category": "noisy_sim", "scene": "general", "speaker": "Tingting(zh_CN)", "environment": "pink_noise_0.25", "audio_path": "eval/generated/syn_noisy_03.wav", "reference": "明天两点开会，不对，是三点半在三号会议室。", "expected_terms": ["会议室"], "expected_numbers": ["两点", "三点半"], "expected_negations": ["不对"]},
    {"id": "syn_noisy_04", "category": "noisy_sim", "scene": "general", "speaker": "Tingting(zh_CN)", "environment": "farfield_echo_sim", "audio_path": "eval/generated/syn_noisy_04.wav", "reference": "当前本地服务运行正常，没有发现延迟异常。", "expected_terms": ["延迟"], "expected_numbers": [], "expected_negations": ["没有"]},

    {"id": "syn_accent_01", "category": "accent_sim", "scene": "general", "speaker": "Meijia(zh_TW)", "environment": "clean_tts", "audio_path": "eval/generated/syn_accent_01.wav", "reference": "这个原型方案的优先级很高，麻烦大家先确认交互细节。", "expected_terms": ["原型", "优先级", "交互细节"], "expected_numbers": [], "expected_negations": []},
    {"id": "syn_accent_02", "category": "accent_sim", "scene": "general", "speaker": "Meijia(zh_TW,fast)", "environment": "clean_tts", "audio_path": "eval/generated/syn_accent_02.wav", "reference": "如果无法连接本地服务，先把文字复制到剪贴板，不要直接丢弃。", "expected_terms": ["剪贴板"], "expected_numbers": [], "expected_negations": ["不要"]},
    {"id": "syn_accent_03", "category": "accent_sim", "scene": "general", "speaker": "Sinji(zh_HK_粤语)", "environment": "clean_tts", "audio_path": "eval/generated/syn_accent_03.wav", "reference": "听日下昼三点半开会，记得带埋份需求文档。", "expected_terms": ["需求文档"], "expected_numbers": ["三点半"], "expected_negations": []},

    {"id": "syn_bi_01", "category": "bilingual_terms", "scene": "coding", "speaker": "Tingting(zh_CN)", "environment": "clean_tts", "audio_path": "eval/generated/syn_bi_01.wav", "reference": "我们在 macOS 上用 SwiftUI 和 AppKit 开发清语输入法，没有依赖第三方库。", "expected_terms": ["macOS", "SwiftUI", "AppKit"], "expected_numbers": [], "expected_negations": ["没有"]},
    {"id": "syn_bi_02", "category": "bilingual_terms", "scene": "coding", "speaker": "Tingting(zh_CN)", "environment": "clean_tts", "audio_path": "eval/generated/syn_bi_02.wav", "reference": "先把原型推送到 GitHub，顺便在 Xcode 里跑一遍单元测试。", "expected_terms": ["原型", "GitHub", "Xcode"], "expected_numbers": [], "expected_negations": []},
    {"id": "syn_bi_03", "category": "bilingual_terms", "scene": "coding", "speaker": "Tingting(zh_CN)", "environment": "clean_tts", "audio_path": "eval/generated/syn_bi_03.wav", "reference": "请核对 3.14 版本和 100% 覆盖率，本地端口 8412 不要改动。", "expected_terms": [], "expected_numbers": ["3.14", "100", "8412"], "expected_negations": ["不要"]},
    {"id": "syn_bi_04", "category": "bilingual_terms", "scene": "coding", "speaker": "Tingting(zh_CN)", "environment": "clean_tts", "audio_path": "eval/generated/syn_bi_04.wav", "reference": "用 Qwen3-ASR 测一下延迟，然后再通过 API 接入轻量润色。", "expected_terms": ["Qwen3-ASR", "API", "延迟", "轻量"], "expected_numbers": [], "expected_negations": []}
  ]
}
JSON

echo "==> 清单已生成: $OUT/synthetic_manifest.json"
