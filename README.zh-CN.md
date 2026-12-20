<div align="center">

[English](README.md) &nbsp; · &nbsp; **简体中文** &nbsp; · &nbsp; [日本語](README.ja.md)

<a href="https://github.com/cloveric/tarovoice/releases/latest"><img src="docs/assets/hero-banner.png" width="100%" alt="清语输入法 · 在 Mac 和 Windows 上用语音输入一条团队消息" /></a>

# 清语输入法 · Mac 和 Windows 上的本地语音输入

按下快捷键说话，文字直接落在光标处。人名、项目名、常用短语听错了，可以在历史里修一次，选出下次想让清语记住的写法。

<p>
  <a href="https://github.com/cloveric/tarovoice/releases/tag/v0.8.3"><img src="docs/assets/badges/tag.svg" height="22" alt="QingYu v0.8.3" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/latest"><img src="docs/assets/badges/mac.svg" height="22" alt="macOS 14+" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/latest"><img src="docs/assets/badges/windows.svg" height="22" alt="Windows 10 / 11" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/tag/v0.8.3"><img src="docs/assets/badges/verified-zh.svg" height="22" alt="Apple 已公证" /></a>
  <a href="LICENSE"><img src="docs/assets/badges/license.svg" height="22" alt="Apache 2.0" /></a>
  <br />
  <a href="docs/LOCAL_ASR.md"><img src="docs/assets/badges/local.svg" height="22" alt="SenseVoice + Qwen3-ASR" /></a>
  <a href="docs/PROVIDERS.md"><img src="docs/assets/badges/asr-zh.svg" height="22" alt="8 种 API 接入方式" /></a>
  <a href="Package.swift"><img src="docs/assets/badges/swift.svg" height="22" alt="Swift" /></a>
  <a href="windows/README.md"><img src="docs/assets/badges/rust.svg" height="22" alt="Rust and egui" /></a>
  <a href="https://github.com/cloveric/tarovoice/actions/workflows/ci.yml"><img src="https://github.com/cloveric/tarovoice/actions/workflows/ci.yml/badge.svg?branch=main" height="22" alt="Mac CI" /></a>
  <a href="https://github.com/cloveric/tarovoice/actions/workflows/windows-ci.yml"><img src="https://github.com/cloveric/tarovoice/actions/workflows/windows-ci.yml/badge.svg?branch=main" height="22" alt="Windows CI" /></a>
</p>

<a href="https://github.com/cloveric/tarovoice/releases/download/v0.8.3/QingYu-v0.8.3-arm64.dmg"><img src="docs/assets/badges/download-zh.svg" width="244" height="56" alt="下载 Mac 版 · Apple 芯片" /></a> &nbsp; <a href="https://github.com/cloveric/tarovoice/releases/download/v0.8.3/QingYu-v0.8.3-win-x64-setup.exe"><img src="docs/assets/badges/download-win-zh.svg" width="244" height="56" alt="下载 Windows x64 安装包" /></a>

[Windows 免安装版](https://github.com/cloveric/tarovoice/releases/download/v0.8.3/QingYu-v0.8.3-win-x64.zip) &nbsp; · &nbsp; [Mac CLI ZIP](https://github.com/cloveric/tarovoice/releases/download/v0.8.3/QingYu-CLI-v0.8.3-macos-arm64.zip) &nbsp; · &nbsp; [SHA-256](https://github.com/cloveric/tarovoice/releases/download/v0.8.3/SHA256SUMS.txt) &nbsp; · &nbsp; [版本说明](https://github.com/cloveric/tarovoice/releases/tag/v0.8.3)

Mac 版已签名并公证，适用于 macOS 14 及以上。Windows 版暂未签名。

</div>

[开始使用](#开始使用) · [选择识别引擎](#选择识别引擎) · [教清语记住写法](#教清语记住写法) · [AI 润色](#ai-润色) · [数据与隐私](#数据与隐私) · [从源码构建](#从源码构建)

> **v0.8.3 新版** · 说到一半想重来，按 **Esc** 就能取消。识别中或上屏前润色时也有效，可在「权限与快捷键」更改按键。Windows 本机千问开启常驻后支持掉线恢复。

## 开始使用

1. **选一个识别引擎。** 已在用 TaroBird 的本机服务，先点「重新检测」。新用户可选 SenseVoice 或千问，点「复制安装提示词」交给本机 AI 助手配置和测试。模型与运行环境需要单独安装。也可以照着[本机安装指南](docs/LOCAL_ASR.md)操作。
2. **打开麦克风权限。** Mac 跨应用上屏还需要辅助功能权限。在输入框里按 <kbd>Option</kbd> + <kbd>Space</kbd>，Windows 上按 <kbd>Alt</kbd> + <kbd>Space</kbd>。说完再按一次。
3. **接着写就行。** 新安装默认直接上屏。需要先检查文字，在浮标弹出栏关掉「直接上屏」。浮窗挡住光标时，把它移到顺手的位置，本次使用期间会记住。

**还没装模型也能试。** 打开「试写与浮窗」，粘贴左边的句子，看看本机规则如何处理英文术语。

| 输入 | 整理后 |
| --- | --- |
| 明天把 Git Hub 上的 A P I 文档发给我。 | 明天把 **GitHub** 上的 **API** 文档发给我。 |

## 选择识别引擎

| 你想怎么用 | 建议选择 | 连接方式 |
| --- | --- | --- |
| 短消息快速出字 | [SenseVoice · 轻量](docs/LOCAL_ASR.md#sensevoice) | 可在 CPU 上运行，独立服务使用 `18413`，可与千问同时运行。 |
| 复用 TaroBird 的服务 | [Qwen3-ASR](docs/LOCAL_ASR.md) | 默认检查 `8412`。清语可选的千问常驻服务使用 `18412`。 |
| 已有云端 API Key | [八种在线接入方式](docs/PROVIDERS.md) | 阿里千问、豆包、Gemini、Google STT、OpenAI、Groq、Deepgram 或兼容接口，费用以服务商为准。 |

跳过欢迎页也可以在 **识别与润色 → 本机识别** 配置。`8412` 上已有兼容的 SenseVoice 服务也能复用。界面支持中文、英文和日文，能听懂哪些语言取决于所选模型。

| 第一次安装本机服务 | 查看当前模型和端口 |
| --- | --- |
| ![欢迎页的安装提示词与模型下载入口](docs/assets/onboarding-light.png) | ![识别与润色页的 SenseVoice 状态](docs/assets/engines-light.png) |

## 教清语记住写法

<table>
<tr><td width="49%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/history-edit-dark.png" /><img src="docs/assets/history-edit.png" width="100%" alt="对照原始识别和上屏文字，选择要记住的修订" /></picture>
</td><td valign="top">

**把 AGY 写成了 HY，是听错了，还是润色改错了？**

打开 **历史记录 → 修订**，对照原始识别与上屏结果。把 `HY` 改回 `AGY`，勾选想记住的纠正。之后遇到匹配的词就可以用新写法，`WHY` 里的字母不会跟着变。

只改一个字也会考虑上下文。例如把「时机测试」改成「实机测试」，可以连着「测试」一起记。修订后仍能补选词条，也能撤销学习、保留修订。已经发出去的消息不受影响。

</td></tr>
</table>

## AI 润色

本机规则可以单独使用。SenseVoice 出字快，遇到口述长句时，开启 **AI 润色** 可以辅助纠错、断句和补标点，也会多一段等待时间。v0.8.2 启用后默认每句都润色，已有的字数、时长偏好保持不变。

- **本机运行** · Ollama、LM Studio、llama.cpp 或 MLX。
- **使用自己的密钥** · DeepSeek、千问、豆包、Gemini、OpenAI、Groq 或兼容服务。
- **想控制表达方式** · 可选整理程度、语气或添加自己的要求。等待超时时先用本机结果，稍后有可用的润色稿再决定是否采用。

| 逐项撤销改动 | 从浮标或菜单栏切换模式 |
| --- | --- |
| ![逐项查看 GitHub 与 API 的修订](docs/assets/edit.png) | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/panels-dark.png"><img src="docs/assets/panels-light.png" alt="桌面浮标和菜单栏弹出栏" /></picture> |

<details open>
<summary><b>快捷键和远程终端</b></summary>

说到一半想取消，按 **Esc** 即可。按住说话时不用先松手，正在识别或上屏前润色时也能取消。在 **权限与快捷键 → 取消听写** 可以更改按键或恢复 Esc。

打开 **权限与快捷键 → 录制快捷键**，按下单键或组合键，选「按住说话」或「按键切换」后保存。单独录入左、右 Control 都可以长按说话。切回预设会保留上次录制的键。

也可以直接选长按右 Option（Windows 为右 Alt）。键盘有右 Ctrl 的话，还能选「右 Ctrl × 2」，双击开始，再双击结束。

浮窗的「已请求粘贴」表示清语已经发出粘贴快捷键。终端没出字时，点浮窗上的复制图标取回本次文字，手动粘贴。Windows 可为[常用终端和远程桌面](windows/README.md)单独选择 **Ctrl+V**、**Ctrl+Shift+V** 或 **Shift+Insert**。清语不会替你按回车。

[欢迎页快捷键](docs/assets/shortcuts.png) · [浅色浮窗](docs/assets/hud-light.png) · [深色浮窗](docs/assets/hud-dark.png) · [词库](docs/assets/lexicon-light.png) · [试写区](docs/assets/sandbox-light.png)

</details>

## 数据与隐私

- 选择本机识别时，**声音留在设备上**。云端识别要逐家授权，识别请求不附个人词库。
- 启用在线润色后会发送本机纠正过的正文，拼写提示最多重复正文中已经出现的 10 个词条。如需全程离线，可选本机润色。
- 隐私应用使用本机识别与规则整理，不记录历史，上屏前先确认。密钥可存系统凭据库、仅在本次会话使用，或通过环境变量读取。详见[数据处理说明](SECURITY.md)。

## 从源码构建

Mac 端使用 SwiftUI 和 AppKit，无第三方 Swift 包依赖。[Windows 端](windows/README.md)使用 Rust 和 egui。获取[源码](https://github.com/cloveric/tarovoice)后，在项目根目录执行对应平台的命令。

### macOS

```sh
swift test
./scripts/build-app.sh release
```

### Windows

```powershell
cd windows
cargo test --locked --workspace
cargo build --release --locked --workspace
```

[开发指南](docs/DEVELOPMENT.md) · [架构](docs/DESIGN.md) · [评测](eval/README.md) · [更新日志](CHANGELOG.md) · [参与贡献](CONTRIBUTING.md)

## 致谢

感谢 [**LINUX DO 社区**](https://linux.do/) 在日常听写、终端输入、本机模型和快捷键方面的实测反馈。许多细节都来自大家使用时遇到的具体问题。

TaroBird 系列 · [Apache 2.0](LICENSE) · [第三方声明](NOTICE) · [反馈问题](https://github.com/cloveric/tarovoice/issues)
