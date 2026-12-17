# 本机离线语音识别（Qwen3-ASR）接入说明

清语默认采用**零侵入只读对接**模式：通过 HTTP 连接本机回环地址 `http://127.0.0.1:8412` 上的本地识别服务。  
清语**不会**自动安装 Python 包、**不会**下载模型权重、**不会**修改你已有的本地模型目录。

> 不想折腾本地模型？你也可以直接在清语的「3 步向导」或「识别与润色」中选择 **阿里千问 / 火山豆包 / Google Gemini** 等在线服务，粘贴 API Key 即可使用（见 [PROVIDERS.md](PROVIDERS.md)）。

## 接口约定（极简 2 个端点）

任何监听在 `127.0.0.1` / `localhost` / `[::1]` 的本地服务，只要实现以下两个接口，即可被清语「本机千问」模式直接复用：

### 1. 健康检查 `GET /health`

返回 `200 OK` 与 JSON：

```json
{
  "ok": true,
  "model": "Qwen3-ASR-0.6B"
}
```

### 2. 转写 `POST /transcribe`

请求头：`Content-Type: application/json`  
请求体（本机临时 WAV 文件的绝对路径，16 kHz / 单声道 / PCM16）：

```json
{
  "path": "/tmp/qingyu-recording.wav"
}
```

返回 `200 OK`，响应体为 UTF-8 纯文本转写结果。若未检测到有效语音，可返回空字符串或 `4xx` 并在响应体中包含 `empty transcript`。

## 示例：在 Apple Silicon Mac 上用 `mlx-qwen3-asr` 搭建独立服务（可选）

下面为参考步骤（按需在独立目录执行，模型约 1.7 GB）：

```bash
mkdir -p ~/qwen3-asr-server && cd ~/qwen3-asr-server
python3 -m venv .venv
source .venv/bin/activate
pip install mlx-qwen3-asr
```

随后编写一个仅绑定 `127.0.0.1:8412` 的轻量 HTTP 服务（例如使用标准库 `http.server` 或 `FastAPI` + `uvicorn --host 127.0.0.1 --port 8412`），在启动时预加载 `Qwen/Qwen3-ASR-0.6B`，并实现上述 `/health` 与 `/transcribe`。

## 安全提示

- 请**仅绑定 `127.0.0.1`**，不要对局域网或公网（`0.0.0.0`）暴露 `/transcribe` 端点。
- 清语在「本机千问」模式下会硬性拒绝非回环地址与 HTTP 重定向。
- 也可以在清语「自定义兼容接口」中填写任意遵循 OpenAI `multipart/form-data` 的本机语音服务（如 `http://127.0.0.1:8000/v1/audio/transcriptions`）。

## 内存占用参考

在 Apple Silicon 统一内存架构下，`Qwen3-ASR-0.6B` 权重约 1.7 GB，加载后通过 macOS `footprint` 观测的真实物理内存约 `2.4–3.1 GB`（其中大部分为 `IOAccelerator` GPU 缓冲，仅看 `ps` RSS 会低估为约 `65–70 MB`）。
