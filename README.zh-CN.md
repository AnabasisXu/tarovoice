<div align="center">

[English](README.md) &nbsp;·&nbsp; **简体中文** &nbsp;·&nbsp; [日本語](README.ja.md)

# 清语 · QingYu（TaroVoice）

Mac 和 Windows 上的多语言语音输入法。用千问或 SenseVoice 在本机离线识别，也可自备密钥使用在线服务。支持本机排版和可选的 AI 润色。

<p>
  <a href="https://github.com/cloveric/tarovoice/releases/tag/v0.8.1"><img src="docs/assets/badges/tag.svg" height="22" alt="清语 v0.8.1" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/latest"><img src="docs/assets/badges/mac.svg" height="22" alt="macOS 14 及以上" /></a>
  <a href="docs/PROVIDERS.md"><img src="docs/assets/badges/asr-zh.svg" height="22" alt="本机识别和 8 种 API 接入方式" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/tag/v0.8.1"><img src="docs/assets/badges/verified-zh.svg" height="22" alt="Apple 已公证" /></a>
  <br />
  <a href="Package.swift"><img src="docs/assets/badges/swift.svg" height="22" alt="Swift 5 和 6" /></a>
  <a href="Package.swift"><img src="docs/assets/badges/deps-zh.svg" height="22" alt="无第三方 Swift 包依赖" /></a>
  <a href="LICENSE"><img src="docs/assets/badges/license.svg" height="22" alt="Apache 2.0 许可证" /></a>
  <a href="https://github.com/cloveric/tarovoice/actions/workflows/ci.yml"><img src="https://github.com/cloveric/tarovoice/actions/workflows/ci.yml/badge.svg?branch=main" height="22" alt="主分支持续集成状态" /></a>
</p>

<a href="https://github.com/cloveric/tarovoice/releases/latest"><img src="docs/assets/hero-banner.png" width="100%" alt="清语输入法，按快捷键听写，识别完成后直接上屏" /></a>

<a href="https://github.com/cloveric/tarovoice/releases/download/v0.8.1/QingYu-v0.8.1-arm64.dmg"><img src="docs/assets/badges/download-zh.svg" width="244" height="56" alt="下载清语 Mac 版 · Apple 芯片 · 5.0 MB DMG" /></a>&nbsp;&nbsp;<a href="https://github.com/cloveric/tarovoice/releases/download/v0.8.1/QingYu-v0.8.1-win-x64-setup.exe"><img src="docs/assets/badges/download-win-zh.svg" width="244" height="56" alt="下载清语 Windows 版 · Windows x64 · 5.8 MB EXE" /></a>

[快速上手](#快速上手) &nbsp; &nbsp; [AI&nbsp;后端润色](#ai-后端润色可选) &nbsp; &nbsp; [Windows&nbsp;版](windows/README.md) &nbsp; &nbsp; [界面一览](#界面一览) &nbsp; &nbsp; [本机配置](docs/LOCAL_ASR.md) &nbsp; &nbsp; [在线接口](docs/PROVIDERS.md) &nbsp; &nbsp; [校验文件](https://github.com/cloveric/tarovoice/releases/tag/v0.8.1) &nbsp; &nbsp; [更新日志](CHANGELOG.md)

</div>

> **v0.8.1 更新** · 在「本机识别 → [SenseVoice · 轻量](docs/LOCAL_ASR.md#sensevoice)」点「复制安装提示词」，就能请 AI 助手配置本机识别。可与千问同时运行。历史修订可以补学漏掉的专名，AI 润色后还会复核本句里的拼写。

## 快速上手

1. **安装清语。** Mac 打开 DMG，把清语拖进「应用程序」。Windows 运行安装程序或解压便携版 ZIP。升级时先退出旧版，原有设置会保留。
2. **选择识别方式。** 已有 TaroBird 本机千问服务，点「重新检测」即可复用。第一次用可在欢迎页选千问或 SenseVoice，按[本机配置指南](docs/LOCAL_ASR.md)准备模型和服务。也可以[选用在线服务](docs/PROVIDERS.md)，填入自己的 API Key 并授权所选服务。在线识别可能收费。
3. **说一句试试。** 允许使用麦克风。Mac 自动上屏还需开启辅助功能权限。在输入框按 <kbd>Option ⌥</kbd> + <kbd>空格</kbd>（Windows 用 <kbd>Alt</kbd> + <kbd>空格</kbd>）开口，再按一次结束。新安装默认直接上屏，识别完成后就能看到文字。

还没装模型或准备密钥？点欢迎页的 **「跳过，先去试写区」**，用内置例句试试文字整理。也可以把下面的例句粘到「试写与浮窗」，点「整理文字」。

| 处理前 | 清语整理后 |
| --- | --- |
| 嗯，那个，我们周六下午三点在咖啡店见。 | 我们周六下午三点在咖啡店见。 |
| 嗯，周五前请把 A P I 文档发到项目群。 | 周五前请把 **API** 文档发到项目群。 |
| 第一，检查文档。第二，更新词库。第三，发布新版。 | 1. 检查文档。<br>2. 更新词库。<br>3. 发布新版。 |

这三组示例来自清语本地规则的实际输出。语音识别结果会随模型、口音和录音环境变化。

## AI 后端润色（可选）

默认关闭，零等待保持毫秒级本机规则整理；在侧边栏或桌面浮标一键开启后，把口语长句交给低延迟轻量模型做语义润色：

- **11 个在线与本机预设**：内置 **DeepSeek**、**通义千问**、**豆包 · 火山方舟**、**Google Gemini Flash-Lite**、**OpenAI**、**Groq**（默认关闭深度思考，追求秒级直出，支持一键复用对应 ASR Key），以及 **Ollama**、**LM Studio**、**llama.cpp**、**MLX** 与**自定义 OpenAI 兼容接口**。
- **3 档整理程度 + 6 种可选语气风格**：可在「轻度保真 / 自然润色（默认）/ 精炼总结」之间切换，按需开启「温暖亲和 / 诗情画意 / 高冷克制 / 严谨专业 / 浪漫情话 / 幽默风趣」语气或填写补充要求；全部档位均支持「不是这样 / 前面不算 / 改到」整段改口与 `anti gravity → Antigravity` 等英文专词拼写合并。
- **可控触发、质量护栏与聊天标点**：支持「全部（每句）」、按字数（40 / 60 / 100 字）或按时长（10 / 15 秒）触发；直出超时先上本机规则版，晚到给出非侵入式「换成润色版」提示；数字、时间、否定词被改动时自动降级供确认；支持「标准标点 / 空格断句（聊天风）/ 极简留空」3 档标点风格（本机规则与 AI 润色统一生效，可独立撤销）。

## 界面一览

<table>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/panels-dark.png" /><img src="docs/assets/panels-light.png" width="100%" alt="桌面浮标和菜单栏，顶部引擎菜单与下方最近听写" /></picture>

**从菜单栏找回刚才那句话**

点最近听写的任意一行即可复制全文。点引擎名，随时切换本机千问和已配置的在线服务。

</td>
<td width="50%" valign="top">
<img src="docs/assets/edit.png" width="100%" alt="对照原文，单独撤销语气词和英文缩写的修改" />

**只撤销你不想要的修改**

关闭「直接上屏」后，浮窗会先展示可编辑的结果。展开「改动」，保留 API 的拼写，也可以把句首的「嗯」放回来。

</td>
</tr>
</table>

**从历史修订中学习**

打开「历史记录 → 修订」，改好文字后勾选想记住的纠正。只改一个字，也会带上相邻词组。把「时机测试」改成「实机测试」，以后说「等待时机」仍会保留原文。撤销学习会保留修订版。已经发到其他应用的文字保持原样。

以前改过的记录可以重新打开「修订」。如果有遗漏的词条，勾选后点「记入词库」，不用重新打字。比如「Linux 度」改成「LinuxDo」，单独的「Linux」仍保持原样。

想长按说话、松手就结束？在「权限与快捷键」选 **右 Option（长按）**。也可使用 <kbd>⌃</kbd> + <kbd>⇧</kbd> + <kbd>空格</kbd>。点浮标左侧展开面板，可切换字号与上屏方式。

<details open>
<summary><b>查看欢迎页、引擎设置、个人词库和试写区</b></summary>

| 欢迎页 | 识别与润色 |
| --- | --- |
| ![首次启动](docs/assets/onboarding-light.png) | ![配置引擎](docs/assets/engines-light.png) |
| **词库管理** | **试写与浮窗** |
| ![常用词与别名](docs/assets/lexicon-light.png) | ![试写练习](docs/assets/sandbox-light.png) |

在词库里给人名、项目名和缩写添加别名，用拼音或首字母检索。导入 CSV 或 JSON 时可以先看冲突和合并结果。[查看浅色浮窗](docs/assets/hud-light.png) · [查看深色浮窗](docs/assets/hud-dark.png)

</details>

## 界面与听写语言

**界面语言**　点欢迎页左下角或侧栏顶部的地球图标，可跟随系统或选用简体中文、英语、日语。切换界面语言会保留原有识别设置。

**听写语言**　本机千问可自动识别中文、英语、日语等语言。具体支持范围取决于引擎。部分在线预设默认指定中文，可在「识别与润色 → 高级参数」中调整。

## 选一个适合你的引擎

| 使用方式 | 在哪里设置 | 需要准备什么 |
| --- | --- | --- |
| [本机千问](docs/LOCAL_ASR.md) · 默认 | 欢迎页可复制给 AI 助手的安装提示词 | 优先复用本机 8412 服务。清语可在 18412 独立常驻，需另备运行环境和 Qwen3-ASR 0.6B 模型 |
| [SenseVoice](docs/LOCAL_ASR.md#sensevoice) · 轻量 | 欢迎页或「识别与润色 → 本机识别」 | 可复用 8412 上已有的兼容服务，也可另备模型和运行环境，在 18413 与千问并行 |
| [阿里千问](docs/PROVIDERS.md) | 「识别与润色」→「阿里千问」→「高级参数」 | 自备百炼密钥。支持 Qwen3-ASR Flash 和 Qwen Audio 3.1 ASR Flash |
| [其他在线服务](docs/PROVIDERS.md) | 点菜单栏或浮标面板顶部的引擎名 | 火山豆包、Google Gemini、Google Cloud STT、OpenAI、Groq、Deepgram 可分别配置 |
| 自定义兼容 | 「识别与润色」→「自定义兼容」 | 兼容 OpenAI 音频转写的接口地址与模型名。支持本机回环服务 |

### 语音和文字去哪儿了？

- 本机模式把录音交给本机识别服务。在线识别按服务商单独授权，个人词库不会作为识别热词上传。单独开启在线润色后，拼写提示只重复本句正文已有的词，最多 10 个。
- 安装包不附带密钥。可以选择 macOS 钥匙串、仅本次会话或环境变量。「检查配置」只核对设置，不会发送录音。
- 隐私应用使用本机识别与规则整理，不写听写历史，上屏前先确认。焦点变化可能暂停粘贴。没有辅助功能权限时可复制后手动粘贴。
- 完成向导后，独立版在主窗口打开时默认每天检查一次 GitHub 正式版，可从应用菜单关闭。[安全与数据说明](SECURITY.md)

## 开发与验证

原生 SwiftUI + AppKit，Swift Package 无第三方依赖。源码构建需要 macOS 14+ 和支持 Swift 6 的工具链。

```sh
git clone https://github.com/cloveric/tarovoice.git
cd tarovoice
swift test
./scripts/build-app.sh release
./scripts/run.sh
```

v0.8.1 通过 123 项 Swift 测试、13 项 Python 测试和 118 项 Windows Rust 测试（含 173 条双端共用 AI 润色质量评测用例）。云端协议使用离线模拟，16 条合成语音用于回归对比。第三方编辑器对自动粘贴的支持会有差异。

[构建、CLI 与实测记录](docs/DEVELOPMENT.md) · [架构设计](docs/DESIGN.md) · [复现评测](eval/README.md) · [更新日志](CHANGELOG.md) · [贡献指南](CONTRIBUTING.md)

## 致谢

感谢 **[LINUX DO 社区](https://linux.do/)**。从本地模型部署到中文输入体验，感谢社区里每一位愿意分享实践、交流想法的朋友。

清语是 TaroBird 系列的开源项目，采用 [Apache License 2.0](LICENSE)。[署名说明](NOTICE) · [反馈问题](https://github.com/cloveric/tarovoice/issues)
