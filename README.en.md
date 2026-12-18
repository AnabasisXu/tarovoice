<div align="center">

<img src="docs/assets/hero-banner-en.png" alt="QingYu (TaroBird Voice) — Chinese-first Voice Input for macOS" width="100%" />

<br /><br />

# QingYu · 清语 (TaroBird Voice)

**Write Chinese as naturally as you speak.**  
A native, Chinese-first, local-or-cloud voice input app for macOS — part of the **TaroBird** design family.

<p>
  <a href="README.md">简体中文</a> · <strong>English</strong> · <a href="docs/PROVIDERS.md">Provider Guide</a> · <a href="docs/LOCAL_ASR.md">Local ASR Setup</a> · <a href="SECURITY.md">Security</a> · <a href="LICENSE">Apache-2.0 License</a>
</p>

</div>

---

## Highlights

- **Built for everyone, not just power users**: Pure Swift (SwiftUI + AppKit, **zero third-party dependencies**, ~4 MB DMG) with a 3-step onboarding wizard, preset provider cards, and empty Keychain/session/env-var API key storage — no `.zshrc` editing required.
- **Local offline + 8 cloud ASR options**:
  - **Local (default, free & private)**: Qwen3-ASR 0.6B via loopback `127.0.0.1:8412`.
  - **Cloud (strictly opt-in, BYOK)**: **Alibaba DashScope Qwen (`qwen3-asr-flash`)**, **Volcengine / ByteDance Doubao (v3 flash)**, **Google Gemini Audio (`gemini-3.5-flash-lite`)**, **Google Cloud STT v1**, **OpenAI (`gpt-4o-mini-transcribe`)**, **Groq (`whisper-large-v3-turbo`)**, **Deepgram (`nova-3`)**, plus any **custom OpenAI-compatible** endpoint (including local servers).
- **Instant voice-to-cursor via global hotkey**: Defaults to **direct insert (`⌥ Space`, `⌃⇧ Space`, or hold `Right Option`)** so speech lands right inside your active input box with a non-activating undo/revert toast, or switch to the **minimal floating HUD** (single-surface borderless editor, one primary `Insert ⌘↵` button, `···` overflow for alternatives/associations/raw restore).
- **Safe editing without silent rewrites**: Preserves raw text, highlights inline diffs, supports per-item undo (while preserving non-overlapping manual edits!) and one-click raw restore. High-risk edits (self-corrections, spoken numbers, homophones, and name/number/negation changes) are offered as suggestions instead of silently overwriting your meaning.
- **Chinese lexicon & associations**: Pinyin & initials search, labeled keyboard-accessible buttons, bidirectional alias conflict detection, CSV/JSON import preview, atomic writes, and undo stack.
- **Privacy & focus safety**:
  - Per-provider explicit audio upload consent displaying the actual receiving host; built-in cloud providers are pinned to their official HTTPS endpoints (Alibaba supports Beijing and Singapore). Changing a custom OpenAI-compatible or external LLM endpoint automatically clears prior consent and requires re-configuring credentials.
  - Recording destination is bound at recording start (including retries) so switching to another consented cloud provider mid-recording never reroutes audio there (downgrading to local remains allowed).
  - Private apps (Passwords, Keychain Access, 1Password, Terminal, iTerm2, Ghostty) are forced to stay **local-only** with history/learning disabled.
  - Personal dictionary hints are **never** sent to external cloud providers.
  - API keys are never written to `settings.json`; Google APIs use `x-goog-api-key` headers (never query strings); fixed cloud providers enforce HTTPS-only and block HTTP redirects; errors are redacted and truncated.
  - Private apps require confirmation. Recording pauses at detected secure fields. New installations default to direct insertion. Existing preferences are preserved.
  - QingYu checks the foreground process and available Accessibility focus metadata before automatic paste. Editors that omit this metadata can hide same-app focus changes. Undo requires a matching caret position. Session events cannot confirm delivery. Failed transcriptions keep temporary audio for retry.

## Quick controls

Click the menu bar bird to switch on the desktop control. Click the bird on the desktop to expand it or the microphone to dictate. The sidebar and both panels share a saved text size setting. Click the engine name under 清语输入法 in either panel to switch providers. If an online provider needs setup, QingYu opens its settings without granting upload consent. In the menu bar, click a recent dictation to copy it in full or choose 查看全部 to open history. Recent dictations stay off the floating panel.

The welcome screen offers a [local setup guide](docs/LOCAL_ASR.md), a short agent prompt, and a choice of Qwen3-ASR or Qwen Audio 3.1 for Alibaba Cloud. The standalone app checks for stable GitHub releases daily while the main window is open after onboarding. The app menu has a manual check and an automatic check toggle.

The [Mac App Store preflight](docs/MAC_APP_STORE.md) is for local staging only. Cross-app insertion still needs sandbox testing.

## Quick Build (macOS 14+, Xcode CLI Tools)

```bash
git clone https://github.com/cloveric/tarobird-voice.git
cd tarobird-voice

# Build release app bundle (dist/QingYu.app + dist/qingyu-cli)
./scripts/build-app.sh release

# Launch with isolated local data directory (./data)
./scripts/run.sh

# Optional: create drag-to-Applications DMG (pass SIGN_IDENTITY / NOTARY_PROFILE for Developer ID)
./scripts/build-dmg.sh 0.4.1
```

## Verification & Honest Caveats

- **Automated checks**: `swift test` passes **63/63** (40 core/regression/mocked-cloud + 23 app and insertion), `swift build -Xswiftc -swift-version -Xswiftc 6` succeeds, `eval` Python unit tests pass **3/3**, `codesign --verify --deep --strict` & `hdiutil verify` succeed.
- **What is mocked / not yet live-tested**: Cloud ASR integrations are verified offline via `URLProtocol` mocks (no paid live API calls are executed in automated checks). The included 16-sample synthetic TTS baseline (`eval/results/synthetic-baseline.md`) does **not** represent real human speech, accents, or room noise. Cross-app pasting across third-party apps requires user-granted Accessibility permission.

## License

[Apache-2.0](LICENSE) © 2026 cloveric (see [NOTICE](NOTICE))
