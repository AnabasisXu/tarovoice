<div align="center">

[English](README.md) &nbsp;·&nbsp; **简体中文** &nbsp;·&nbsp; [日本語](README.ja.md)

# 清语 · QingYu

Mac 和 Windows 上的多语言听写。用本机千问离线识别，也可用自己的 API 密钥接入在线服务。

<p>
  <a href="https://github.com/cloveric/tarobird-voice/releases/tag/v0.6.2"><img src="docs/assets/badges/tag.svg" height="22" alt="清语 v0.6.2" /></a>
  <a href="https://github.com/cloveric/tarobird-voice/releases/latest"><img src="docs/assets/badges/mac.svg" height="22" alt="macOS 14 及以上" /></a>
  <a href="docs/PROVIDERS.md"><img src="docs/assets/badges/asr-zh.svg" height="22" alt="本机识别和 8 种 API 接入方式" /></a>
  <a href="https://github.com/cloveric/tarobird-voice/releases/tag/v0.6.2"><img src="docs/assets/badges/verified-zh.svg" height="22" alt="Apple 已公证" /></a>
  <br />
  <a href="Package.swift"><img src="docs/assets/badges/swift.svg" height="22" alt="Swift 5 和 6" /></a>
  <a href="Package.swift"><img src="docs/assets/badges/deps-zh.svg" height="22" alt="无第三方 Swift 包依赖" /></a>
  <a href="LICENSE"><img src="docs/assets/badges/license.svg" height="22" alt="Apache 2.0 许可证" /></a>
  <a href="https://github.com/cloveric/tarobird-voice/actions/workflows/ci.yml"><img src="https://github.com/cloveric/tarobird-voice/actions/workflows/ci.yml/badge.svg?branch=main" height="22" alt="主分支持续集成状态" /></a>
</p>

<a href="https://github.com/cloveric/tarobird-voice/releases/latest"><img src="docs/assets/hero-banner.png" width="100%" alt="清语输入法，按快捷键听写，识别完成后直接上屏" /></a>

<a href="https://github.com/cloveric/tarobird-voice/releases/download/v0.6.2/QingYu-v0.6.2-arm64.dmg"><img src="docs/assets/badges/download-zh.svg" width="244" height="56" alt="下载清语 Mac 版 · Apple 芯片 · 4.3 MB DMG" /></a>&nbsp;&nbsp;<a href="https://github.com/cloveric/tarobird-voice/releases/download/v0.6.2/QingYu-v0.6.2-win-x64-setup.exe"><img src="docs/assets/badges/download-win-zh.svg" width="244" height="56" alt="下载清语 Windows 版 · Windows x64 · 5.4 MB EXE" /></a>

[快速上手](#快速上手) &nbsp; &nbsp; [Windows&nbsp;版](windows/README.md) &nbsp; &nbsp; [界面一览](#界面一览) &nbsp; &nbsp; [本机配置](docs/LOCAL_ASR.md) &nbsp; &nbsp; [在线接口](docs/PROVIDERS.md) &nbsp; &nbsp; [校验文件](https://github.com/cloveric/tarobird-voice/releases/tag/v0.6.2) &nbsp; &nbsp; [更新日志](CHANGELOG.md)

</div>

> **v0.6.2 更新** · 修复 Windows 主窗最小化后展开浮标或弹出候选卡 / 焦点确认卡时的 `wgpu` 崩溃（`Surface is not configured for presentation`）；新增非私密未上屏草稿自动恢复与运行中断一键重启；优化本机回环离线探测（直连 IP `300 ms` / `localhost` `1 s`）、复用 HTTP/TLS 连接、放宽长语音总超时并为常驻脚本补上 `max_new_tokens=4096`；修复 Win11 托盘溢出区 `^` 左键焦点竞争（#12）；裁切 Windows 图标留白使任务栏与桌面图标尺寸与系统一致。macOS 版同步至 `v0.6.2`（build `11`），功能与 `v0.6.0` 一致。

## 快速上手

1. **安装清语。** 打开 DMG，把清语拖进「应用程序」。升级时先退出旧版，原有设置会保留。
2. **选择识别方式。** 已有 TaroBird 本机千问服务，点「重新检测」即可复用。第一次用可按[本机配置指南](docs/LOCAL_ASR.md)准备模型和环境，再点「开启常驻」。也可以[选用在线服务](docs/PROVIDERS.md)，填入自己的 API Key 并授权所选服务。在线识别可能收费。
3. **说一句试试。** 允许麦克风和辅助功能，在普通输入框按 <kbd>Option ⌥</kbd> + <kbd>空格</kbd> 开口，再按一次结束。新安装默认直接上屏，识别完成后就能看到文字。

还没装模型或准备密钥？点欢迎页的 **「跳过，先去试写区」**，用内置例句试试文字整理。也可以把下面的例句粘到「试写与浮窗」，点「整理文字」。

| 处理前 | 清语整理后 |
| --- | --- |
| 嗯，那个，我们周六下午三点在咖啡店见。 | 我们周六下午三点在咖啡店见。 |
| 嗯，周五前请把 A P I 文档发到项目群。 | 周五前请把 **API** 文档发到项目群。 |
| 第一，检查文档。第二，更新词库。第三，发布新版。 | 1. 检查文档。<br>2. 更新词库。<br>3. 发布新版。 |

这三组示例来自清语本地规则的实际输出。语音识别结果会随模型、口音和录音环境变化。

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
| [阿里千问](docs/PROVIDERS.md) | 「识别与润色」→「阿里千问」→「高级参数」 | 自备百炼密钥。支持 Qwen3-ASR Flash 和 Qwen Audio 3.1 ASR Flash |
| [其他在线服务](docs/PROVIDERS.md) | 点菜单栏或浮标面板顶部的引擎名 | 火山豆包、Google Gemini、Google Cloud STT、OpenAI、Groq、Deepgram 可分别配置 |
| 自定义兼容 | 「识别与润色」→「自定义兼容」 | 兼容 OpenAI 音频转写的接口地址与模型名。支持本机回环服务 |

### 语音和文字去哪儿了？

- 本机模式把录音交给本机识别服务。在线识别按服务商单独授权，个人词库不会作为热词上传。外部文字润色有独立开关。
- 安装包不附带密钥。可以选择 macOS 钥匙串、仅本次会话或环境变量。「检查配置」只核对设置，不会发送录音。
- 隐私应用使用本机识别与规则整理，不写听写历史，上屏前先确认。焦点变化可能暂停粘贴。没有辅助功能权限时可复制后手动粘贴。
- 完成向导后，独立版在主窗口打开时默认每天检查一次 GitHub 正式版，可从应用菜单关闭。[安全与数据说明](SECURITY.md)

## 开发与验证

原生 SwiftUI + AppKit，Swift Package 无第三方依赖。源码构建需要 macOS 14+ 和支持 Swift 6 的工具链。

```sh
git clone https://github.com/cloveric/tarobird-voice.git
cd tarobird-voice
swift test
./scripts/build-app.sh release
./scripts/run.sh
```

v0.6.2 通过 83 项 Swift 测试、11 项 Python 测试和 78 项 Windows Rust 测试。云端协议使用离线模拟，16 条合成语音用于回归对比。第三方编辑器对自动粘贴的支持会有差异。

[构建、CLI 与实测记录](docs/DEVELOPMENT.md) · [架构设计](docs/DESIGN.md) · [复现评测](eval/README.md) · [更新日志](CHANGELOG.md) · [贡献指南](CONTRIBUTING.md)

## 致谢

感谢 **[LINUX DO 社区](https://linux.do/)**。从本地模型部署到中文输入体验，感谢社区里每一位愿意分享实践、交流想法的朋友。

清语是 TaroBird 系列的开源项目，采用 [Apache License 2.0](LICENSE)。[署名说明](NOTICE) · [反馈问题](https://github.com/cloveric/tarobird-voice/issues)
