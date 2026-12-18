<div align="center">

<a href="https://github.com/cloveric/tarobird-voice/releases/latest"><img src="docs/assets/hero-banner-en.png" width="100%" alt="QingYu dictation on Mac, from recording to inserted text" /></a>

# QingYu · 清语

**Chinese dictation for Mac. Speak a message, outline a note or mix English terms into a Chinese sentence.**

**[Download v0.5.0 for Apple silicon](https://github.com/cloveric/tarobird-voice/releases/download/v0.5.0/QingYu-v0.5.0-arm64.dmg)** · [Releases and checksums](https://github.com/cloveric/tarobird-voice/releases/latest) · [简体中文](README.md)

macOS 14+ · 4.1 MB · Developer ID signed and Apple notarized · [Apache 2.0](LICENSE)

</div>

## Your first dictation

1. Open the DMG and drag QingYu to Applications. Quit an older copy before replacing it. **The app interface is in Simplified Chinese.**
2. Reuse an existing TaroBird service or [prepare local Qwen3-ASR](docs/LOCAL_ASR.md) and select 开启常驻. You can also choose an [online provider](docs/PROVIDERS.md) and authorize it with your own key. Online providers may charge for usage.
3. Allow microphone access and Accessibility for cross-app insertion. Press <kbd>Option</kbd> + <kbd>Space</kbd> to speak and press again to finish. QingYu inserts the transcript into the active text field by default. Upgrades preserve your preferences.

To try the formatter without a model or a key, choose **跳过，先去试写区** on the welcome screen, then **整理文字**. Here are three examples from the local formatter.

| Spoken text | Formatted result |
| --- | --- |
| 嗯，那个，我们周六下午三点在咖啡店见。 | 我们周六下午三点在咖啡店见。 |
| 嗯，周五前请把 A P I 文档发到项目群。 | 周五前请把 **API** 文档发到项目群。 |
| 第一，检查文档。第二，更新词库。第三，发布新版。 | 1. 检查文档。<br>2. 更新词库。<br>3. 发布新版。 |

## From a quick message to a careful edit

<table>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/panels-dark.png" /><img src="docs/assets/panels-light.png" width="100%" alt="Menu bar and desktop controls with recent dictations" /></picture>

**Reuse a recent line**

Click a recent entry to copy its full text. Click the engine name under 清语输入法 to switch providers. The desktop panel keeps history out of view.

</td>
<td width="50%" valign="top">
<img src="docs/assets/edit.png" width="100%" alt="A local example with two changes you can undo separately" />

**Review each edit**

Turn off 直接上屏 to edit before inserting. Open 改动 to compare the original and undo individual changes. Keep the acronym and put the first word back if you like.

</td>
</tr>
</table>

Prefer push-to-talk? Choose 右 Option（长按） under 权限与快捷键. The personal dictionary supports Pinyin search, aliases, conflict previews and CSV or JSON import.

## Where your audio goes

- **Local by default.** QingYu looks for a running Qwen3-ASR service on port 8412. With the runtime and model installed, you can opt into a login agent on port 18412. It releases its model when the shared service returns. Bring your own model or provider credentials.
- **Online by choice.** Configure Alibaba Qwen (including Qwen Audio 3.1), Doubao, Google Gemini, Google Cloud STT, OpenAI, Groq, Deepgram or a custom OpenAI-compatible endpoint under 识别与润色. Upload consent is per provider. Store your key in Keychain, keep it in memory for the session or use an environment variable.
- **Editing and history.** Personal vocabulary hints stay local. External text polishing has its own opt-in. Apps on the privacy list use local recognition and local rules, require confirmation before insertion and skip history. Clipboard fallback is available when automatic insertion fails.
- The standalone app can check GitHub daily after onboarding while the main window is open. You can turn checks off in the app menu. [Security and data handling](SECURITY.md)

## Build and verify

Native SwiftUI and AppKit, with no third-party Swift package dependencies. Use macOS 14 or later and a Swift 6 toolchain.

```sh
git clone https://github.com/cloveric/tarobird-voice.git
cd tarobird-voice
swift test
./scripts/build-app.sh release
./scripts/run.sh
```

Version 0.5.0 passed 70 Swift tests and eight Python tests. Cloud protocol tests use offline mocks. The 16 synthetic audio samples are regression fixtures. Results with live speech and third-party editors may vary.

[Build notes and CLI](docs/DEVELOPMENT.md) · [Architecture](docs/DESIGN.md) · [Evaluation](eval/README.md) · [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

## Thanks

Thank you to the **[LINUX DO community](https://linux.do/)** and everyone who shares hands-on experience with local models and Chinese input.

QingYu is part of TaroBird. [Apache License 2.0](LICENSE) · [NOTICE](NOTICE) · [Report an issue](https://github.com/cloveric/tarobird-voice/issues)
