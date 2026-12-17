# 清语输入法 — 可复现评测与对比套件

> **重要说明**：合成语音（`say` + `ffmpeg` 噪声）与单元测试**不能代表**真实日常体验。本目录提供统一的、可复现的评测框架，用来先量化现有 `Qwen3-ASR-0.6B`，再在接入真实录音后决定是否升级到独立 MLX 流式/热词服务、`Qwen3-ASR-1.7B` 或云端 API。

## 1. 样本分桶（建议真实录音 ≥ 50 条）

| 分桶 (`category`) | 建议条数 | 覆盖要点 |
| :--- | :--- | :--- |
| `short` | 10 | 2–6 秒日常短句（回复、日程、问候） |
| `long` | 10 | 20–45 秒连续口述、分点、含自然停顿与改口 |
| `noisy` | 10 | 真实环境噪声（咖啡馆/键盘敲击/空调风扇/远场 50–80cm） |
| `accent` | 10 | 真实中文口音（如平翘舌/前后鼻音模糊、南方/北方口音、台湾腔、快语速） |
| `bilingual_terms` | 10 | 中英混输术语、代码标识符、人名、数字/金额/时间、否定词 |

## 2. 指标定义

- **混合错误率（MER）**：中文按单字切分、连续英文/数字按词切分，忽略中英文标点与空格、大小写不敏感，按 `(S + D + I) / N` 计算编辑距离。同时报告 **ASR 原始输出** 与 **经过 `QingYuCore` 安全整理后输出** 两个值（确保后处理不会引入额外错误）。
- **分点计分**仅在通用、笔记场景且参考文本存在至少两个连续分点标记时，将行首数字序号还原为对应的「第一、第二」或「首先、其次」，用于 MER 与数字计分。编号错误仍计错，原始输出不变。新旧口径的分数不能直接比较。
- **关键保真率**：
  - `term_hit`：期望专有名词命中率
  - `number_keep`：数字/金额/时间/版本号保留率
  - `negation_keep`：否定词（不/没有/别/不能/不要等）保留率
- **延迟与吞吐**：`ASR P50 / P95 / 均值 (ms)`、`RTF = ASR耗时 / 音频时长`、`端到端耗时 (ms)`（含 CLI/管线整理）。
- **资源占用**：同时记录 `ps` RSS 与 macOS `footprint` 真实物理内存（含 `IOAccelerator` Unified GPU 显存），避免 `ps` RSS 低估 MLX 模型真实内存占用。
- **目标 App 上屏成功率**：需在用户授予**辅助功能权限**后按 `app_matrix.template.json` 逐一实测填写。

## 3. 使用方法

```bash
# A. 运行可复现合成基线（仅验证脚本与粗粒度短板，不可替代真实录音）
./eval/generate_synthetic_baseline.sh
python3 ./eval/run_eval.py \
  --manifest ./eval/generated/synthetic_manifest.json \
  --label "qwen3-asr-0.6b-synthetic" \
  --out-prefix ./eval/results/synthetic-baseline

# B. 放入真实录音（放入 eval/real_audio/，已被 .gitignore 忽略）后评测
cp ./eval/manifest.template.json ./eval/real_audio/manifest.json
# 编辑 manifest.json 填入真实 wav 路径与参考文本，然后执行：
python3 ./eval/run_eval.py \
  --manifest ./eval/real_audio/manifest.json \
  --label "qwen3-asr-0.6b-real" \
  --out-prefix ./eval/results/real-0.6b

# C. 后续对比两个模型/引擎的结果（如 0.6B vs 1.7B 或云端）
python3 ./eval/run_eval.py --compare ./eval/results/real-0.6b.json ./eval/results/real-1.7b.json
```

## 4. 升级决策参考阈值（基于真实录音，非合成音）

| 观察结果 | 建议动作 |
| :--- | :--- |
| `short` MER ≤ 5%、P95 ≤ 1.0 s，仅 `bilingual_terms` 命中率 < 85% | 优先在独立目录起专用 MLX 适配服务，开启 **`context` 热词注入**，暂不必换模型 |
| 准确率满意，但 `long` (20–45s) 松手后等待 P95 > 2.0 s | 优先开启 **`init_streaming` 流式识别**（复用 0.6B 或量化版） |
| 真实 `noisy` 或 `accent` MER > 12%，或 `short` MER > 8% | 下载并 A/B 对比本地 **`Qwen3-ASR-1.7B` 量化版** |
| 本地 1.7B 仍无法满足强噪/方言需求 | A/B 对比 **阿里云百炼 `qwen3-asr-flash-realtime`** |
