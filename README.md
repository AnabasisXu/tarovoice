<div align="center">

<img src="docs/assets/hero-banner.png" alt="清语 QingYu — TaroBird Voice macOS 中文优先语音输入法" width="100%" />

<br />
<br />

# 清语 · QingYu（TaroBird Voice）

**像说话一样，自然写中文。**  
为 macOS 打造的 **中文优先、本地离线与多云自由切换** 语音输入法 · 隶属 **TaroBird** 设计家族

<p>
  <img src="https://img.shields.io/badge/macOS-14.0%2B-171717?style=flat-square&logo=apple&logoColor=white" alt="macOS 14+" />
  <img src="https://img.shields.io/badge/Swift-5%20%2F%206%20Ready-554C42?style=flat-square&logo=swift&logoColor=white" alt="Swift" />
  <img src="https://img.shields.io/badge/Dependencies-Zero-217038?style=flat-square" alt="Zero Dependencies" />
  <img src="https://img.shields.io/badge/ASR-Local%20%2B%208%20Cloud-5C4C73?style=flat-square" alt="Local + 8 Cloud ASR" />
  <img src="https://img.shields.io/badge/Version-0.4.1-9A5608?style=flat-square" alt="Version 0.4.1" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache_2.0-424242?style=flat-square" alt="Apache License 2.0" /></a>
</p>

<p>
  <strong>简体中文</strong> · <a href="README.en.md">English</a> · <a href="docs/PROVIDERS.md">在线 API 申请指南</a> · <a href="docs/LOCAL_ASR.md">本机离线部署</a> · <a href="docs/DESIGN.md">架构设计</a> · <a href="CHANGELOG.md">更新日志</a>
</p>

<p>
  <a href="#3-步开始使用">🚀 3 步上手</a> &nbsp;·&nbsp;
  <a href="#界面一览">✨ 界面一览</a> &nbsp;·&nbsp;
  <a href="#支持的语音识别引擎">🎙️ 识别引擎</a> &nbsp;·&nbsp;
  <a href="#核心特性">🧠 核心特性</a> &nbsp;·&nbsp;
  <a href="#隐私与安全边界">🔒 隐私安全</a> &nbsp;·&nbsp;
  <a href="#评测基线与验证状态">📊 评测状态</a> &nbsp;·&nbsp;
  <a href="#常见问题">❓ FAQ</a>
</p>

</div>

---

## 为什么做「清语」？

许多优秀的海外语音输入工具（如 Typeless、Wispr Flow）带来了「按一下说话 → 自动整理 → 直接粘贴」的畅快体验，但在**中文日常与技术工作**中，常见三个痛点：

1. **黑盒改写容易悄悄改错原意**：把人名、数字、否定词（如“不要发”）、中英混排或代码改坏，却看不出改了哪里。
2. **要么强绑定高价云端，要么太极客**：要自己装 Python、配环境变量、写 `.zshrc`，普通用户根本用不起来。
3. **缺少中文输入法的词库与联想**：`Qwen3-ASR`、`GitHub`、`轻量/清亮` 等专词和同音词反复写错，也没有句尾续写联想。

**清语（QingYu）** 用 **纯 Swift（SwiftUI + AppKit，零第三方依赖，打包 DMG 约 4 MB）** 解决这些问题：  
点几下就能选好引擎、粘贴 API Key 或连上本机免费模型；每一次自动改动都可**看到差异、逐项撤销、一键恢复原文**；高风险改写（中途改口、否定词、数字/人名）**默认只给建议，绝不静默覆盖**。

---

## 3 步开始使用

> 不需要改 `.zshrc`，不需要记终端命令，也不需要先授权才能试玩。

| 步骤 | 做什么 | 说明 |
| :---: | :--- | :--- |
| **1. 下载安装** | 前往 [GitHub Releases](https://github.com/cloveric/tarobird-voice/releases/latest) 下载 `QingYu-v0.4.1-arm64.dmg` | 拖入 `应用程序` 并双击打开（也可下方从源码自行编译） |
| **2. 选引擎** | 在弹出的 **3 步新手向导** 中点选 | 有本机 **Qwen3-ASR** 直接免费离线；没有就点 **阿里千问 / 火山豆包 / Google Gemini** 等，粘贴 API Key 存入本机钥匙串 |
| **3. 按键直接出字** | 在普通输入框按 `⌥ Space`（或 `⌃⇧ Space` / 长按右 `Option`）说话 | 再次按键结束录音（长按模式松开即可），默认直接上屏。隐私应用先确认；也支持切换为「浮窗先确认」或零权限在沙盒试写 |

### 从源码一键编译与打包（需 macOS 14+ 与 Xcode 命令行工具）

```bash
git clone https://github.com/cloveric/tarobird-voice.git
cd tarobird-voice

# 1. 编译 Release 版并生成 dist/QingYu.app（含完整 .icns 图标与 dist/qingyu-cli）
./scripts/build-app.sh release

# 2. 启动应用（数据独立存于 ./data，不污染其他目录）
./scripts/run.sh

# 3.（可选）打包成可直接拖拽安装的 DMG（dist/QingYu-v0.4.1-arm64.dmg）
./scripts/build-dmg.sh 0.4.1

# 4.（可选，维护者发布）使用本机 Apple Developer ID 签名并公证
# SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" \
# NOTARY_PROFILE="your-notarytool-profile" \
#   ./scripts/build-dmg.sh 0.4.1
```

---

维护者请注意，正式签名中的证书主体和团队标识可被查看。开发者签名会重新构建应用，只有签名、可选公证和校验均成功后才会替换同名 DMG。打包失败时请勿上传目录中遗留的旧包。

## 界面一览

### 极简悬浮窗（自动随 GitHub 浅色 / 深色模式切换）

默认开启 **直接上屏（Typeless 模式）**，说完直接把文字打进当前输入框；需要逐句核对时可一键切到 **浮窗确认模式**——单面无框可编辑正文、仅保留 **1 个实心 `上屏 ⌘↵` 主按钮**，去掉盒中盒与重复提示，把 `改动`、`建议`、`候选`、`联想` 收进底部轻量入口与 `···` 菜单；所有状态均采用**图标 + 文字**双重表达。

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/hud-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/hud-light.png" />
    <img src="docs/assets/hud-light.png" alt="清语悬浮输入窗与全状态胶囊（浅色 / 深色）" width="100%" />
  </picture>
</div>

<br />

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/onboarding-light.png" alt="3 步快速上手向导" width="100%" />
      <br />
      <strong>3 步新手向导</strong><br />
      <sub>点选本机或在线引擎、粘贴 Key、选快捷键与权限，支持随时跳过</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/engines-light.png" alt="本地与多平台在线识别引擎设置" width="100%" />
      <br />
      <strong>本地 + 8 种在线识别自由切换</strong><br />
      <sub>钥匙串 / 仅本次 / 环境变量三选一，高级参数默认折叠不打扰</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/sandbox-light.png" alt="零权限试写与浮窗沙盒" width="100%" />
      <br />
      <strong>零权限试写与浮窗沙盒</strong><br />
      <sub>内置 4 组演示句与实时联想，不授权辅助功能也能完整体验</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/lexicon-light.png" alt="中文词库管理与冲突检测" width="100%" />
      <br />
      <strong>中文词库与冲突检测</strong><br />
      <sub>清晰文字按钮（置顶/编辑/启用/删除）、导入预览、CSV/JSON 与撤销</sub>
    </td>
  </tr>
</table>

---

## 支持的语音识别引擎

本地默认离线免费；所有在线服务**默认锁定**，需逐项勾选授权并填入你自己的 API Key（BYOK）。清语**绝不内置、上传或明文保存**任何密钥。

> 📘 第一次用 API？查看保姆级图文步骤：**[docs/PROVIDERS.md](docs/PROVIDERS.md)**（含各平台控制台直达链接与计费提醒）。  
> 💻 想完全免费离线？查看本机部署指南：**[docs/LOCAL_ASR.md](docs/LOCAL_ASR.md)**。

| 引擎 | 运行位置 | 默认模型 / 资源 ID | 特点与适用场景 | 鉴权方式（均支持钥匙串 / 内存 / 环境变量） |
| :--- | :---: | :--- | :--- | :--- |
| **本机千问 Qwen3-ASR** | 🟢 本机离线 | `Qwen3-ASR-0.6B` | **默认** · 免费、音频不出电脑，复用 `127.0.0.1:8412` | 无需密钥（仅限回环地址） |
| **阿里千问 · 百炼** | 🟠 在线云端 | `qwen3-asr-flash` | 国内直连，中文与方言准确度高；支持北京/新加坡节点 | `DASHSCOPE_API_KEY`（Bearer，Chat Completions `input_audio`） |
| **火山引擎 · 豆包语音** | 🟠 在线云端 | `volc.bigasr.auc_turbo` | 极速版，日常中文口语与中英混排表现优秀 | `VOLC_ASR_API_KEY`（单 Key）或 `App ID + Access Token` |
| **Google Gemini Audio** | 🟠 在线云端 | `gemini-3.5-flash-lite` | 原生多模态音频理解，中英混排与技术术语强 | `GEMINI_API_KEY`（`x-goog-api-key` 请求头） |
| **Google Cloud STT** | 🟠 在线云端 | `default` (`cmn-Hans-CN`) | 标准语音转写 v1，自动读取 WAV 头并支持中英混说 | `GOOGLE_STT_API_KEY`（`x-goog-api-key` 请求头） |
| **OpenAI Transcribe** | 🟠 在线云端 | `gpt-4o-mini-transcribe` | 全球多语言高精度，可选 `gpt-4o-transcribe` / `whisper-1` | `OPENAI_API_KEY`（Bearer） |
| **Groq Whisper Turbo** | 🟠 在线云端 | `whisper-large-v3-turbo` | LPU 加速，响应极快、性价比高 | `GROQ_API_KEY`（Bearer） |
| **Deepgram Nova-3** | 🟠 在线云端 | `nova-3` (`multi`) | 多语言低延迟，原生支持 `smart_format` 标点 | `DEEPGRAM_API_KEY`（`Token`） |
| **自定义兼容接口** | 🟢/🟠 可选 | 自定义 | 接入任意 `/audio/transcriptions` 服务（含本机推理服务） | 外部 HTTPS 需密钥；回环地址自动不发密钥 |

---

## 核心特性

- **安全透明的中文整理（`QingYuCore`）**
  - 自动处理低风险项：精确别名纠错、无意义口水词（“嗯、啊、那个”）、中英混排空格、中文标点、分点排版（并保护引号、反引号、URL、邮箱、路径与“第一名/第二名”）。
  - **高风险绝不静默覆盖**：中途改口（如“明天两点，不对，是三点”）、同音词建议、口语数字规整（如“三点一四 → 3.14”）、可能涉及人名/数字/否定词的外部 LLM 润色，全部以**待确认建议**呈现。
  - **保留手动编辑**：逐项撤销/应用单条规则时采用差异合并，保留你在文本框里不重叠的手动修改；若发生重叠则保留你的草稿并提示。
- **防误插与失败恢复**
  - **焦点守卫（`FocusGuard`）**：录制开始即锁定目标进程（PID + Bundle ID）；上屏前若检测到你切去了别的 App，自动暂停粘贴并弹出卡片让你选择「切回原 App 上屏」「插入当前 App」或「仅复制」。
  - 新安装默认直接上屏，升级保留已保存的模式。识别到密码框时不开始录音。终端、密码管理器等隐私应用使用本机识别，并在插入前请你确认。
  - 撤销及切回原文依赖目标应用提供的光标信息。无法核对时请在原输入框手动操作。若应用未提供可用的辅助功能信息，同一应用内的窗口或输入框变化可能无法识别。
  - **录音暂存**：遇到网络超时、服务未启动或缺少密钥时，临时录音会自动暂存直到重试成功或手动关闭，避免白说一遍。
  - **剪贴板备份与恢复**：跨 App 粘贴后自动尝试恢复原剪贴板内容；未授予辅助功能权限时平滑降级为“已复制”。
- **中文词库、同音提示与联想**
  - 内置拼音/首字母检索（如 `qysrf` → `清语输入法`）、高频置顶、启用开关、双向别名冲突检测、CSV/JSON 导入预览、单次原子落盘与撤销栈；损坏的 JSON 文件不会被静默覆盖。
  - 结合拼音前缀、中文前缀、句尾上下文规则与本地历史（隐私应用不写入历史）生成非侵入式联想短语。
- **TaroBird 同系列视觉系统**
  - 内置 4 套 TaroBird 配色（**黑白 · 浅暖灰**默认、**白瓷橙**、**白瓷紫**、**白瓷蓝**），侧边栏一键切换，完整适配 macOS 浅色与深色模式。
  - 点菜单栏小鸟打开快捷面板，开启「桌面浮标」后可点浮标左侧展开，点麦克风直接听写。浮标收起后保留在桌面，最近听写只在菜单栏和历史页展示。
  - 在菜单栏或展开的浮标里，点「清语输入法」下方的引擎名即可切换。选择尚未配置的在线引擎时，会打开「识别与润色」页面。切换引擎不会自动授权上传。
  - 菜单栏的「最近听写」分组显示最近三条记录。点任意一行复制全文，点「查看全部」进入历史记录。
  - 主窗口侧栏、菜单栏面板和浮标面板都可以切换「标准 / 大字」，下次启动沿用已选字号。

---

欢迎页把「右 Option（长按）」排在首位。选本机千问可复制给 AI 助手的简短安装指令，也可打开[模型文件和部署指南](docs/LOCAL_ASR.md)。在线千问可选 Qwen3-ASR 或 Qwen Audio 3.1。

独立版完成欢迎设置后，主窗口默认每日检查一次 GitHub 正式版。可在应用菜单关闭自动检查或手动检查，发现新版时点击「查看更新」前往下载页。

## 隐私与安全边界

```mermaid
flowchart LR
    A["🎙️ 按快捷键录音<br/>16kHz PCM16 临时 WAV"] --> B{"前台是隐私应用？<br/>密码/钥匙串/终端等"}
    B -- "是（强制）" --> C["🟢 本机 Qwen3-ASR<br/>仅 127.0.0.1 · 绝不外发<br/>不记录历史与学习"]
    B -- "否" --> D{"当前所选引擎"}
    D -- "本机" --> C
    D -- "云端且已单独授权" --> E["🟠 指定在线 ASR<br/>仅 HTTPS · 禁重定向<br/>不上传个人词库 · 报错脱敏"]
    C --> F["🛡️ QingYuCore 安全整理<br/>保留原文 · 高风险仅建议 · 逐项撤销"]
    E --> F
    F --> G{"FocusGuard 校验<br/>PID + Bundle ID 一致？"}
    G -- "一致" --> H["✅ 定向上屏 / 剪贴板降级<br/>完成后清理临时录音"]
    G -- "已切窗" --> I["⏸️ 暂停粘贴防误插<br/>由用户三选一"]
```

- **密钥绝不写入配置文件**：`settings.json`、`lexicon.json` 与日志中**不会**出现任何 API Key。支持 macOS 钥匙串（`kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`）、仅本次会话内存、或环境变量三种模式；「检查配置」仅检查钥匙串元数据，不读取密钥明文。
- **按服务商与官方域名逐项授权**：授权开关明确展示**实际接收主机名**；7 家内置云端服务锁定各自官方 HTTPS 接口（阿里千问允许北京与新加坡两个官方节点），防止误改地址导致密钥泄露。**自定义 OpenAI 兼容接口或外部 LLM 更换地址后，原上传授权与密钥/环境变量名会自动清除，需重新授权并配置。**
- **录音目标全程绑定**：录音开始即锁定当前识别目标（包含失败重试），即使中途切换为另一家已授权云端服务也不会串发，仅允许降级到本机。
- **隐私应用强制本机**：默认包含钥匙串访问、Apple 密码、1Password、Terminal、iTerm2、Ghostty；在这些应用中强制走本机识别与本机规则引擎，不记录历史。
- **网络传输硬约束**：所有固定云端服务强制官方 HTTPS（拒绝明文 HTTP、内嵌账号密码与回环绕过），`NoRedirectDelegate` 禁止 HTTP 重定向，Google 接口一律使用 `x-goog-api-key` 请求头（拒绝 URL `?key=` 及模型名路径注入），豆包严格校验 `X-Api-Status-Code == "20000000"`，multipart 上传不暴露原始文件名，单次上传音频上限 25 MB，错误提示自动脱敏为 `[REDACTED]` 并截断，后台钥匙串元数据检查禁止弹出认证窗口。

更多安全细节与漏洞反馈请见 **[SECURITY.md](SECURITY.md)**。

---

## Mac App Store 准备

执行 `./scripts/prepare-store.sh` 可在项目内独立预检当前源码。商店版尚未送审，跨应用上屏仍需沙盒实测。详见[上架准备与验收清单](docs/MAC_APP_STORE.md)。

## 评测基线与验证状态

我们坚持**透明披露**，不把离线 Mock 或合成语音包装成真实体验：

### 1. 自动化测试（已通过）

| 检查项 | 命令 | 结果 |
| :--- | :--- | :--- |
| 核心库单元测试（含 11 项云端协议/安全 Mock） | `swift test` (`QingYuCoreTests`) | **40 / 40 通过** |
| 应用状态、直接上屏与密钥不落盘测试 | `swift test` (`QingYuAppTests`) | **23 / 23 通过** |
| Swift 6 严格并发模式编译 | `swift build -Xswiftc -swift-version -Xswiftc 6` | **通过** |
| Python 评测脚本单元测试 | `python3 -B -m unittest discover -s eval -p 'test*.py'` | **3 / 3 通过** |
| Release 打包、签名与 DMG 校验 | `build-app.sh release` + `codesign` + `build-dmg.sh` | **通过（本地 ad-hoc 构建，DMG 约 4.1 MB）** |

### 2. 本机 Qwen3-ASR 0.6B 合成语音基线（⚠️ 非真实人声）

基于 16 条 macOS `say` + `ffmpeg` 噪声合成样本（详见 [eval/results/synthetic-baseline.md](eval/results/synthetic-baseline.md) 与 [eval/README.md](eval/README.md)）：

| 指标 | 原始识别 | 安全整理后 | 说明 |
| :--- | :---: | :---: | :--- |
| 样本成功率 | 16 / 16 | 16 / 16 | Apple Silicon Mac 本机 `127.0.0.1:8412` |
| 混合错误率（MER） | `7.2%` | **`6.0%`** | 主要误差来自 `say` 合成中英混读与口语数字 |
| 专词命中率 | `23/29` | **`25/29`** | `Swift UI → SwiftUI`、`A P I → API`、`XCode → Xcode` |
| 否定词保留率 | `7/7` | **`7/7`** | 100% 保留，零误删 |
| 延迟 / 吞吐 | P50 `737 ms` · P95 `1955 ms` | 平均 RTF `0.13` | 端到端 P50 `805.5 ms` |

### 3. 尚未完成 / 需用户本机实测的部分

- **在线 ASR 实网联调**：当前 7 家在线协议通过离线 `URLProtocol` Mock 验证请求头、请求体、鉴权与响应解析，尚未在 CI 中发起真实付费调用。如发现任一服务商返回字段变更，欢迎提 Issue！
- **真实人声评测**：合成语音不能代表真实口音、语速与嘈杂环境，欢迎使用 `eval/run_eval.py` 放入自己的录音对比本机与云端（`eval/real_audio/` 已在 `.gitignore` 中忽略）。
- **多目标 App 实机上屏矩阵**：在授予辅助功能权限后，可按 `eval/app_matrix.template.json` 在微信、飞书、Slack、Cursor、备忘录、浏览器等应用中实测。
- **已知局限**　即使校验了前台进程和可用的焦点元数据，投递时仍可能切窗，编辑器也可能忽略粘贴。CSV 导入暂不支持跨行引号字段。

---

## 命令行工具（`qingyu-cli`）

适合脚本评测或开发者快速调试：

```bash
./dist/qingyu-cli providers          # 列出本机与全部在线 ASR 预设及环境变量名
./dist/qingyu-cli health --json      # 检查当前引擎健康 / 配置状态
./dist/qingyu-cli format "嗯，把 Git Hub 上的原型跑通。" --scene general
./dist/qingyu-cli transcribe /path/to/audio.wav --scene chat --json
./dist/qingyu-cli conflicts          # 检查词库重复与别名冲突
```

---

## 常见问题

<details>
<summary><strong>双击 QingYu.app 提示“无法验证开发者”怎么办？</strong></summary>

因为开源本地构建采用 macOS 临时自签（ad-hoc signing），尚未经过 Apple Developer ID 公证。请**右键**点击 `QingYu.app` → 选择「**打开**」→ 在弹窗中再次点击「**打开**」；或在「系统设置 → 隐私与安全性」底部点击「**仍要打开**」。

</details>

<details>
<summary><strong>我电脑上没有安装本机模型，可以直接用吗？</strong></summary>

完全可以！首次打开的新手向导里，直接点选 **阿里千问**、**火山豆包**、**Google Gemini** 等任意在线服务，粘贴 API Key 即可使用。想先看效果，甚至可以不填任何 Key，直接点「跳过，先去试写区」。

</details>

<details>
<summary><strong>不想开启“辅助功能”权限怎么办？</strong></summary>

清语依然可以正常录音、识别、润色与编辑；点击「上屏」时会自动将结果复制到剪贴板并提示，你只需按 `⌘V` 粘贴即可。

</details>

<details>
<summary><strong>为什么重新编译后，钥匙串提示是否允许访问？</strong></summary>

这是 macOS 对临时自签（ad-hoc）应用的正常安全机制：每次重新编译，二进制签名哈希会变化。如果你频繁自行编译，可以在引擎设置里暂时切换为「**仅本次生效**」或「**环境变量**」模式。

</details>

<details>
<summary><strong>「检查配置」会扣费或上传我的声音吗？</strong></summary>

**不会。** 对在线服务，「检查配置」只在本地校验 HTTPS 地址、上传授权开关以及密钥是否存在（且不读取钥匙串密钥明文），不会发起任何语音上传或计费请求。

</details>

---

## 目录结构

```text
tarobird-voice/
├── Package.swift                 # 纯 SwiftPM 工程（macOS 14+，零外部依赖）
├── Sources/
│   ├── QingYuCore/               # 纯 Foundation 核心（模型/拼音/词库/安全排版/多云 ASR/管线）
│   ├── QingYuApp/                # 原生 SwiftUI + AppKit 应用（向导/浮窗/设置/词库/钥匙串/图标）
│   └── QingYuCLI/                # 命令行调试与评测工具
├── Tests/
│   ├── QingYuCoreTests/          # 40 项核心、回归与离线云端 Mock 测试
│   └── QingYuAppTests/           # 23 项状态、浮标、直接上屏与隐私落盘测试
├── scripts/
│   ├── build-app.sh              # 编译并打包 dist/QingYu.app + AppIcon.icns
│   ├── build-dmg.sh              # 制作可拖拽安装的 DMG 镜像
│   ├── run.sh                    # 使用独立 ./data 目录启动应用
│   └── smoke-test-asr.sh         # 本机合成语音烟测脚本
├── eval/                         # 可复现评测脚本、模板与脱敏合成基线
└── docs/                         # 宣传图、界面截图、API 指南、本地部署与架构文档
```

---

## 开源协议

本项目基于 **[Apache License 2.0](LICENSE)** 开源（署名说明见 [NOTICE](NOTICE)）。欢迎提交 Issue 与 Pull Request，一起把中文语音输入做得更顺手、更安心！
