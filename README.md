<div align="center">

**English** &nbsp;·&nbsp; [简体中文](README.zh-CN.md) &nbsp;·&nbsp; [日本語](README.ja.md)

# QingYu · TaroVoice

Multilingual dictation for Mac and Windows. Run Qwen or SenseVoice on your device, or connect a cloud provider with your own key. Format text locally and turn on AI polish when you need it.

<p>
  <a href="https://github.com/cloveric/tarovoice/releases/tag/v0.8.1"><img src="docs/assets/badges/tag.svg" height="22" alt="QingYu v0.8.1" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/latest"><img src="docs/assets/badges/mac.svg" height="22" alt="macOS 14 or later" /></a>
  <a href="docs/PROVIDERS.md"><img src="docs/assets/badges/asr-en.svg" height="22" alt="Local ASR and 8 API options" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/tag/v0.8.1"><img src="docs/assets/badges/verified-en.svg" height="22" alt="Notarized by Apple" /></a>
  <br />
  <a href="Package.swift"><img src="docs/assets/badges/swift.svg" height="22" alt="Swift 5 and 6" /></a>
  <a href="Package.swift"><img src="docs/assets/badges/deps-en.svg" height="22" alt="No third-party Swift packages" /></a>
  <a href="LICENSE"><img src="docs/assets/badges/license.svg" height="22" alt="Apache License 2.0" /></a>
  <a href="https://github.com/cloveric/tarovoice/actions/workflows/ci.yml"><img src="https://github.com/cloveric/tarovoice/actions/workflows/ci.yml/badge.svg?branch=main" height="22" alt="CI status on main" /></a>
</p>

<a href="https://github.com/cloveric/tarovoice/releases/latest"><img src="docs/assets/hero-banner-en.png" width="100%" alt="QingYu dictation on Mac, from recording to inserted text" /></a>

<a href="https://github.com/cloveric/tarovoice/releases/download/v0.8.1/QingYu-v0.8.1-arm64.dmg"><img src="docs/assets/badges/download-en.svg" width="244" height="56" alt="Download QingYu for Mac · Apple silicon · 5.0 MB DMG" /></a>&nbsp;&nbsp;<a href="https://github.com/cloveric/tarovoice/releases/download/v0.8.1/QingYu-v0.8.1-win-x64-setup.exe"><img src="docs/assets/badges/download-win-en.svg" width="244" height="56" alt="Download QingYu for Windows · Windows x64 · 5.8 MB EXE" /></a>

[Quick&nbsp;start](#quick-start) &nbsp; &nbsp; [AI&nbsp;Polish](#optional-ai-backend-polish) &nbsp; &nbsp; [Windows](windows/README.md) &nbsp; &nbsp; [Screenshots](#qingyu-in-action) &nbsp; &nbsp; [Local&nbsp;setup](docs/LOCAL_ASR.md) &nbsp; &nbsp; [Cloud&nbsp;APIs](docs/PROVIDERS.md) &nbsp; &nbsp; [Checksums](https://github.com/cloveric/tarovoice/releases/tag/v0.8.1) &nbsp; &nbsp; [Changelog](CHANGELOG.md)

</div>

> **New in v0.8.1** · Run [SenseVoice](docs/LOCAL_ASR.md#sensevoice) on your CPU alongside Qwen. Choose **Local ASR → SenseVoice · Lite → Copy AI prompt** to get setup help. Reopen a history edit to teach QingYu a missed name and keep its spelling through AI polish.

## Quick start

1. Quit an older copy first. On Mac, open the DMG and drag QingYu to Applications. On Windows, run the installer or unpack the portable ZIP.
2. Reuse an existing TaroBird service or [set up local Qwen3-ASR or SenseVoice](docs/LOCAL_ASR.md). You can also choose an [online provider](docs/PROVIDERS.md) and authorize it with your own key. Online providers may charge for usage.
3. Allow microphone access. On Mac, allow Accessibility for cross-app insertion. Press <kbd>Option</kbd> + <kbd>Space</kbd> on Mac or <kbd>Alt</kbd> + <kbd>Space</kbd> on Windows to speak and press again to finish. QingYu inserts the transcript into the active text field by default. Upgrades preserve your preferences.

To try the local formatter without a model or a key, choose **Skip to practice** on the welcome screen. Paste a sentence from the left column and click **Format**.

| Spoken text | Formatted result |
| --- | --- |
| I’ll send you the Git Hub link after lunch. | I’ll send you the **GitHub** link after lunch. |
| Please share the A P I docs by Friday. | Please share the **API** docs by Friday. |
| Open the Swift UI project in X code. | Open the **SwiftUI** project in **Xcode**. |

## Optional AI Backend Polish

Off by default so local rule formatting stays instant. Toggle **AI Polish** from the sidebar or floating capsule whenever you want a fast model to clean up spoken transcripts:

- **11 online & local presets.** Built-in presets for **DeepSeek**, **Alibaba Qwen**, **Volcengine Doubao**, **Google Gemini Flash-Lite**, **OpenAI**, **Groq** (with thinking disabled by default for sub-second responses and one-click ASR key reuse), plus **Ollama**, **LM Studio**, **llama.cpp**, **MLX**, and any **OpenAI-compatible endpoint**.
- **3 polish levels + 6 optional tone styles.** Choose **Light** (fillers, repairs, and proper-noun spelling only), **Natural** (default smooth prose), or **Concise** (distilled takeaways/bullets), optionally pair with **Warm**, **Poetic**, **Cool**, **Formal**, **Romantic**, or **Humorous** tone styles or a custom note. All tiers handle whole-sentence self-corrections and split English terms like `anti gravity → Antigravity` and `deep seek → DeepSeek`.
- **Predictable triggers, quality checks & chat punctuation.** Trigger on **All sentences**, character count (40 / 60 / 100), or audio duration (10 / 15 s); fall back cleanly to local formatting on timeout with a non-intrusive late-apply pill; guard numbers, dates, and negations automatically; and pick **Standard**, **Spaced (chat style)**, or **Minimal** punctuation across both local rules and AI polish with independent undo.

## QingYu in action

<table>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/panels-dark-en.png" /><img src="docs/assets/panels-light-en.png" width="100%" alt="Menu bar and desktop controls with recent dictations" /></picture>

**Reuse a recent line**

Click a recent entry to copy its full text. Click the engine name below QingYu to switch providers. The desktop panel keeps history out of view.

</td>
<td width="50%" valign="top">
<img src="docs/assets/edit-en.png" width="100%" alt="A local example with two spelling fixes you can undo separately" />

**Review each edit**

Turn off **Auto-insert** to review the text first. Open **Edits** to compare the transcript and undo individual changes. You can keep “API” and restore “Git Hub” in one click.

</td>
</tr>
</table>

**Learn from edits**

Open **History → Edit**, correct the text and choose which changes to remember. Change “HY” to “AGY” once and “WHY” stays intact. For a one-character correction in Chinese, QingYu suggests the surrounding phrase. Undoing a learned correction keeps your revised text. Previously sent messages stay as they were.

For a saved revision, reopen **Edit** and choose **Add to dictionary** to learn missed spellings. Correcting “Linux Do” to “LinuxDo” leaves “Linux” on its own intact.

Prefer push-to-talk? Choose **Hold Right Option** under **Permissions**. Release the key to finish dictating.

<details open>
<summary><b>Explore setup, speech engines, your dictionary and the practice area</b></summary>

| Welcome | Speech & Style |
| --- | --- |
| ![Set up local Qwen](docs/assets/onboarding-light-en.png) | ![Configure a speech engine](docs/assets/engines-light-en.png) |
| **Dictionary** | **Try Dictation** |
| ![Review aliases and pinned terms](docs/assets/lexicon-light-en.png) | ![Compare a transcript with the formatted result](docs/assets/sandbox-light-en.png) |

Add names and project terms, search by pinyin or initials, and preview conflicts before importing CSV or JSON. [Light panels](docs/assets/hud-light-en.png) · [Dark panels](docs/assets/hud-dark-en.png)

</details>

## Choosing a language

**Interface language.** Use the globe on the welcome screen or in the sidebar to follow macOS or choose English, Simplified Chinese or Japanese. This leaves speech recognition settings unchanged.

**Speech recognition.** Local Qwen detects English, Chinese and Japanese automatically. The languages available depend on your engine. Some cloud presets use a Chinese language hint. You can change it under **Speech & Style → Advanced**.

## Where your audio goes

- **Local by default.** QingYu looks for a running Qwen3-ASR service on port 8412. With the runtime and model installed, you can opt into a login agent on port 18412. It releases its model when the shared service returns. Bring your own model or provider credentials.
- **Lightweight local option.** Connect [SenseVoice](docs/LOCAL_ASR.md#sensevoice) under **Speech & Style → Local ASR**. An existing compatible service on port 8412 is detected automatically. The optional CPU worker uses port 18413 alongside Qwen.
- **Online by choice.** Configure Alibaba Qwen (including Qwen Audio 3.1), Doubao, Google Gemini, Google Cloud STT, OpenAI, Groq, Deepgram or a custom OpenAI-compatible endpoint under **Speech & Style**. Upload consent is per provider. Store your key in Keychain, keep it in memory for the session or use an environment variable.
- **Editing and history.** Online recognition receives no dictionary hints. If you enable online polishing, the spelling reminder can repeat up to 10 terms already in the corrected transcript. Apps on the privacy list use local recognition and local rules, require confirmation before insertion and skip history. Clipboard fallback is available when automatic insertion fails.
- The standalone app can check GitHub daily after onboarding while the main window is open. You can turn checks off in the app menu. [Security and data handling](SECURITY.md)

## Build and verify

Native SwiftUI and AppKit, with no third-party Swift package dependencies. Use macOS 14 or later and a Swift 6 toolchain.

```sh
git clone https://github.com/cloveric/tarovoice.git
cd tarovoice
swift test
./scripts/build-app.sh release
./scripts/run.sh
```

Version 0.8.1 passed 123 Swift tests, 13 Python tests and 118 Windows Rust tests (including 173 shared AI polish quality cases). Cloud protocol tests use offline mocks. The 16 synthetic audio samples are regression fixtures. Results with live speech and third-party editors may vary.

[Build notes and CLI](docs/DEVELOPMENT.md) · [Architecture](docs/DESIGN.md) · [Evaluation](eval/README.md) · [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

## Thanks

Thank you to the **[LINUX DO community](https://linux.do/)** and everyone who shares hands-on experience with local models and Chinese input.

QingYu is part of TaroBird. [Apache License 2.0](LICENSE) · [NOTICE](NOTICE) · [Report an issue](https://github.com/cloveric/tarovoice/issues)
