<div align="center">

**English** &nbsp; · &nbsp; [简体中文](README.zh-CN.md) &nbsp; · &nbsp; [日本語](README.ja.md)

<a href="https://github.com/cloveric/tarovoice/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/home/hero-banner-dark-en.webp"><img src="docs/assets/home/hero-banner-en.webp" width="100%" alt="QingYu voice typing in a team chat on macOS and Windows"></picture></a>

# QingYu · Local voice typing for Mac and Windows

Press a shortcut, speak, and the text lands at your cursor. **QingYu** is open source, can transcribe entirely on your computer, and remembers the spellings you teach it.

<a href="https://github.com/cloveric/tarovoice/releases/download/v0.8.5/QingYu-v0.8.5-arm64.dmg"><img src="docs/assets/badges/download-en.svg" width="244" height="56" alt="Download for Mac · Apple silicon" /></a> &nbsp; <a href="https://github.com/cloveric/tarovoice/releases/download/v0.8.5/QingYu-v0.8.5-win-x64-setup.exe"><img src="docs/assets/badges/download-win-en.svg" width="244" height="56" alt="Download for Windows x64" /></a>

[Windows portable ZIP](https://github.com/cloveric/tarovoice/releases/download/v0.8.5/QingYu-v0.8.5-win-x64.zip) &nbsp; · &nbsp; [Mac CLI ZIP](https://github.com/cloveric/tarovoice/releases/download/v0.8.5/QingYu-CLI-v0.8.5-macos-arm64.zip) &nbsp; · &nbsp; [SHA-256](https://github.com/cloveric/tarovoice/releases/download/v0.8.5/SHA256SUMS.txt) &nbsp; · &nbsp; [Release notes](https://github.com/cloveric/tarovoice/releases/tag/v0.8.5)

Apple silicon · macOS 14+　/　Windows 10 or 11 · x64 · unsigned

<p>
  <a href="https://github.com/cloveric/tarovoice/releases/tag/v0.8.5"><img src="docs/assets/badges/tag.svg" height="22" alt="QingYu v0.8.5" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/latest"><img src="docs/assets/badges/mac.svg" height="22" alt="macOS 14+" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/latest"><img src="docs/assets/badges/windows.svg" height="22" alt="Windows 10 / 11" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/tag/v0.8.5"><img src="docs/assets/badges/verified-en.svg" height="22" alt="Apple notarized" /></a>
  <a href="LICENSE"><img src="docs/assets/badges/license.svg" height="22" alt="Apache 2.0" /></a>
</p>

[What’s new](#whats-new) · [Get started](#get-started) · [Pick an engine](#pick-an-engine) · [Teach a spelling](#teach-a-spelling) · [AI polish](#ai-polish) · [Shortcuts](#shortcuts-and-insertion) · [Extras](#everyday-extras) · [Privacy](#data-and-privacy) · [Build](#build)

</div>

<p align="center">
  <a href="#ai-polish"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/home/card-language-dark-en.webp"><img src="docs/assets/home/card-language-en.webp" width="49%" alt="Written in the language you spoke. Mix English, Chinese and Japanese, and AI polish keeps each one as you said it."></picture></a>
  <a href="#teach-a-spelling"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/home/card-learn-dark-en.webp"><img src="docs/assets/home/card-learn-en.webp" width="49%" alt="Fix it once and it sticks. Correct HY to AGY, tick what to remember, and WHY stays as it is."></picture></a>
  <a href="#ai-polish"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/home/card-polish-dark-en.webp"><img src="docs/assets/home/card-polish-en.webp" width="49%" alt="From spoken to ready to send. Three levels, six tones and your own instructions, with a local model or your own API key."></picture></a>
  <a href="#pick-an-engine"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/home/card-local-dark-en.webp"><img src="docs/assets/home/card-local-en.webp" width="49%" alt="Transcribe on your own computer. SenseVoice runs on a CPU, Qwen3-ASR is one click away, and there are eight API options."></picture></a>
  <a href="#shortcuts-and-insertion"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/home/card-shortcut-dark-en.webp"><img src="docs/assets/home/card-shortcut-en.webp" width="49%" alt="Record your own shortcut. Hold to talk, or press to start and press to stop. Press Esc to cancel."></picture></a>
  <a href="#everyday-extras"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/home/card-theme-dark-en.webp"><img src="docs/assets/home/card-theme-en.webp" width="49%" alt="Four palettes, light and dark, with a larger text size, on Mac and Windows."></picture></a>
</p>

## What’s new

- **v0.8.5** · [X-ASR](docs/LOCAL_ASR.md#x-asr) can now process Chinese and English as you speak. QingYu inserts the full text when you stop. The model runs locally and requires a separate service. Existing engine settings stay in place.
- **v0.8.4** · On Mac, QingYu waits for the original app to return to the foreground before pasting. On Windows, starting dictation from the tray or floating launcher keeps the original input window even when another app takes focus.
- **v0.8.3** · Press Esc to cancel while recording, transcribing or polishing. You can change the key. On Windows, start local Qwen once or at every login, and QingYu tries to recover its own worker if it stops. The dictionary editor no longer gets stuck behind a gray overlay.
- **v0.8.2** · AI polish keeps English, Chinese and Japanese in the language you spoke. Record your own shortcut, or double-tap right Ctrl. On Windows, choose the paste key for terminals and remote desktops. The Mac command-line tool has its own download.
- **v0.8.1** · Run SenseVoice locally, next to Qwen3-ASR. Copy a setup prompt for your AI assistant. On Windows, the focus card works from the keyboard.
- **v0.8.0** · Edit any entry in History, choose which corrections to remember and undo them later. The dictionary and prediction pages have a cleaner layout.

[Full changelog](CHANGELOG.md) (in Chinese)

## Get started

1. **Choose your speech engine.** If TaroBird already runs a compatible service, click **Check again**. Otherwise, pick **SenseVoice**, **X-ASR** or **Qwen3-ASR** in setup. **Copy AI prompt** gives your local assistant instructions for installing and testing it. Models and runtimes are separate downloads. [Manual setup](docs/LOCAL_ASR.md)
2. **Allow the microphone.** On Mac, enable Accessibility to paste into other apps. Put the cursor in a text field. Press <kbd>Option</kbd> + <kbd>Space</kbd> on Mac or <kbd>Alt</kbd> + <kbd>Space</kbd> on Windows. Speak, then press the same shortcut to finish.
3. **Keep typing.** Auto-insert is on for new installs. For a final look before pasting, turn it off in the floating panel. Drag the panel away from the text and it will stay there for this session.

**Try it without a model.** Skip to **Try Dictation**, paste the first line below and click **Format**. These spelling fixes run locally.

| Before | After |
| --- | --- |
| Please send the Git Hub link and the A P I docs. | Please send the **GitHub** link and the **API** docs. |

## Pick an engine

| What you want | What to choose | How to connect |
| --- | --- | --- |
| Lightweight CPU dictation | [SenseVoice · Lite](docs/LOCAL_ASR.md#sensevoice) | Dedicated local service on `18413`. Can run alongside Qwen. |
| Streaming in Chinese and English | [X-ASR](docs/LOCAL_ASR.md#x-asr) | Processes speech during recording on port `18414`. No Japanese recognition. |
| Reuse a TaroBird installation | [Qwen3-ASR](docs/LOCAL_ASR.md) | The default checks `8412` for a compatible service. QingYu’s optional local Qwen worker uses `18412`. |
| Use an API key | [Eight API options](docs/PROVIDERS.md) | Alibaba Qwen, Doubao, Gemini, Google Cloud STT, OpenAI, Groq, Deepgram or a compatible endpoint. Provider fees may apply. |

**Speech & Style → Local ASR** stays available after setup. A SenseVoice service already running on `8412` can be shared. Interface language and speech language are independent. The interface supports English, Chinese and Japanese. Speech languages depend on the model.

## Teach a spelling

**Did the recognizer miss it, or did polishing change it?**

Open **History → Edit** to compare what the model heard with what was inserted. Fix `HY` to `AGY` and check the correction you want to remember. The next matching word can use your spelling. `WHY` stays intact.

A one-character change can use the words around it. You can also reopen a saved edit, add a missed term or undo the learning while keeping the revised text. Existing messages stay unchanged.

## AI polish

Local formatting works on its own. SenseVoice is a good choice for quick replies. For longer thoughts, try **AI polish** to fix punctuation and catch errors in context. It adds a model round trip. In v0.8.2, once enabled, it runs on every eligible utterance by default. Existing length and duration preferences stay in place. Pick **Light Faithful**, **Natural Polish** or **Concise Summary** and add a tone or custom instruction if you want one.

- **On your device** · Ollama, LM Studio, llama.cpp or MLX.
- **With your own key** · DeepSeek, Qwen, Doubao, Gemini, OpenAI, Groq or your own compatible server.
- **When a response takes too long** · Keep the locally formatted text. If a late revision is available, you can choose to apply it.

## Shortcuts and insertion

Press **Esc** to cancel dictation, including while holding the talk key or waiting for text. To change it, go to **Permissions → Cancel dictation**. The shortcut is only active while dictating.

Choose **Permissions → Record shortcut**, press a key or chord, then select **Hold to talk** or **Toggle** and save. You can record left or right Control by itself. Switching back to a preset keeps your custom key.

Prefer a preset? Hold **right Option** on Mac or **right Alt** on Windows. On keyboards with **right Ctrl**, you can choose to double-tap it to start and double-tap again to stop.

**Paste requested** means the app sent the shortcut. If a terminal didn’t receive the text, use the copy icon on the floating bar and paste manually. Windows users can choose **Ctrl+V**, **Ctrl+Shift+V** or **Shift+Insert** for [supported terminal and remote clients](windows/README.md). QingYu adds no Enter keystroke.

[Shortcut picker](docs/assets/shortcuts-en.png) · [Light HUD](docs/assets/hud-light-en.png) · [Dark HUD](docs/assets/hud-dark-en.png) · [Dictionary](docs/assets/lexicon-light-en.png) · [Practice area](docs/assets/sandbox-light-en.png)

## Everyday extras

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/home/platforms-dark-en.webp"><img src="docs/assets/home/platforms-en.webp" width="100%" alt="The dictionary on a Mac next to AI polish settings on Windows"></picture>

- **Dictionary** · Add names and project terms, search by spelling or pinyin, and import or export the list as JSON.
- **Scenes** · Chat, code, email and notes each get their own formatting. QingYu can pick one from the app you are using.
- **Punctuation** · Standard, spaces instead of commas, or nothing at all.
- **Predictions** · Tap a suggestion to finish a common phrase. You can add your own.
- **Floating button and menu bar** · Start dictating, switch modes or copy a recent result without opening the main window.
- **In-app updates** · QingYu checks GitHub Releases and verifies the download before installing.

## Data and privacy

- **Audio** stays on your device with a local engine. Cloud transcription needs consent for each provider. Recognition requests omit your personal dictionary.
- **Text** can go to a separate service when you enable online AI polish. Spelling hints repeat at most ten matching terms already in the corrected transcript. Choose a local model for offline polish.
- **Private apps** use local recognition and formatting, skip history and ask before insertion. Keys can live in the system credential store, the current session or environment variables. [Data handling](SECURITY.md)

## Build

<a href="https://github.com/cloveric/tarovoice/actions/workflows/ci.yml"><img src="https://github.com/cloveric/tarovoice/actions/workflows/ci.yml/badge.svg?branch=main" height="22" alt="Mac CI" /></a> <a href="https://github.com/cloveric/tarovoice/actions/workflows/windows-ci.yml"><img src="https://github.com/cloveric/tarovoice/actions/workflows/windows-ci.yml/badge.svg?branch=main" height="22" alt="Windows CI" /></a>

The Mac app uses SwiftUI and AppKit with no third-party Swift packages. The [Windows app](windows/README.md) uses Rust and egui. Check out the [source](https://github.com/cloveric/tarovoice) and run the relevant commands from the project root.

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

[Developer guide](docs/DEVELOPMENT.md) · [Architecture](docs/DESIGN.md) · [Evaluation](eval/README.md) · [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

## Thanks

Thank you to the [**LINUX DO community**](https://linux.do/) for trying QingYu in real workflows and sharing feedback on local models, terminal input and shortcuts.

Part of TaroBird · [Apache 2.0](LICENSE) · [Notices](NOTICE) · [Report a problem](https://github.com/cloveric/tarovoice/issues)
