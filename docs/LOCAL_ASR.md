# 本机离线语音识别（Qwen3-ASR）接入说明

清语默认采用**零侵入只读对接**模式：通过 HTTP 连接本机回环地址 `http://127.0.0.1:8412` 上的本地识别服务。  
清语**不会**自动安装 Python 包、**不会**下载模型权重、**不会**修改你已有的本地模型目录。

> 不想折腾本地模型？你也可以直接在清语的「3 步向导」或「识别与润色」中选择 **阿里千问 / 火山豆包 / Google Gemini** 等在线服务，粘贴 API Key 即可使用（见 [PROVIDERS.md](PROVIDERS.md)）。

## 从欢迎页开始

1. 点「本机千问」和「重新检测」。已显示「本机千问已就绪」时直接进入下一步，已有服务可以继续用。
2. 没装过时，可以点「复制安装提示词」交给能在这台 Mac 上操作的 AI 助手。手动安装可从 [Qwen 官方模型文件页](https://huggingface.co/Qwen/Qwen3-ASR-0.6B/tree/main) 获取权重。模型文件还需要本机服务加载，下载完成后继续下面的步骤。
3. 服务启动后回到清语点「重新检测」。在试写区选一段测试音频，确认「原始识别」和输入框都能看到结果。以后可在「识别与润色」里重新打开安装指南。

### 给 AI 助手的安装步骤

先用 `curl -fsS http://127.0.0.1:8412/health` 检查现有服务。若已有兼容服务，直接复用并做转写测试。若端口被其他程序占用，请为新服务选一个空闲本机端口，并告诉用户在清语中填写的完整地址。

Apple Silicon 上可按下文建立独立 Python 环境，用 `mlx_qwen3_asr.Session` 加载 0.6B 权重，按接口约定编写轻量服务。用 macOS 合成音验证两个接口，最后说明服务所在目录、启动和停止方式。已有本机模型和环境无需重复下载。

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

在服务进程内按 [mlx-qwen3-asr 的 Python 示例](https://pypi.org/project/mlx-qwen3-asr/) 复用模型。首次加载会获取模型文件，已有权重时可用本地模型目录替换模型名。

```python
from mlx_qwen3_asr import Session

session = Session(model="Qwen/Qwen3-ASR-0.6B")

def transcribe(payload):
    return session.transcribe(payload["path"]).text
```

使用标准库 `http.server.HTTPServer` 在 `127.0.0.1:8412` 启动服务。加载完成后按前文响应健康检查，读取 POST 的 JSON，调用上面的函数并以 UTF-8 纯文本返回。包自带的 `serve` 使用另一套上传和任务协议，直接把它的地址填进「本机千问」无法完成这个步骤。

以下命令在服务所在目录生成一段合成音并验收。最后一行应返回「明天下午三点开会」或数字写法相同的句子。

```bash
say -o qingyu-check.aiff "明天下午三点开会"
afconvert -f WAVE -d LEI16@16000 -c 1 qingyu-check.aiff qingyu-check.wav
curl -fsS http://127.0.0.1:8412/health
python3 -c 'import json, pathlib; print(json.dumps({"path": str(pathlib.Path("qingyu-check.wav").resolve())}))' | \
  curl -fsS -H 'Content-Type: application/json' --data-binary @- http://127.0.0.1:8412/transcribe
```

## 安全提示

- 请**仅绑定 `127.0.0.1`**，不要对局域网或公网（`0.0.0.0`）暴露 `/transcribe` 端点。
- 清语在「本机千问」模式下会硬性拒绝非回环地址与 HTTP 重定向。
- 也可以在清语「自定义兼容接口」中填写任意遵循 OpenAI `multipart/form-data` 的本机语音服务（如 `http://127.0.0.1:8000/v1/audio/transcriptions`）。

## 内存占用参考

在 Apple Silicon 统一内存架构下，`Qwen3-ASR-0.6B` 权重约 1.7 GB，加载后通过 macOS `footprint` 观测的真实物理内存约 `2.4–3.1 GB`（其中大部分为 `IOAccelerator` GPU 缓冲，仅看 `ps` RSS 会低估为约 `65–70 MB`）。
