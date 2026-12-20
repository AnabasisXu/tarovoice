<div align="center">

[English](README.md) &nbsp; · &nbsp; [简体中文](README.zh-CN.md) &nbsp; · &nbsp; **日本語**

<a href="https://github.com/cloveric/tarovoice/releases/latest"><img src="docs/assets/hero-banner-ja.png" width="100%" alt="清語でチームチャットに音声入力する様子。macOS と Windows に対応" /></a>

# 清語 · Mac と Windows のための音声入力

ショートカットを押して話すと、カーソルの位置に文章が入ります。人名やプロジェクト名は履歴で直して、覚えてほしい表記だけを辞書に追加できます。

<p>
  <a href="https://github.com/cloveric/tarovoice/releases/tag/v0.8.3"><img src="docs/assets/badges/tag.svg" height="22" alt="QingYu v0.8.3" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/latest"><img src="docs/assets/badges/mac.svg" height="22" alt="macOS 14+" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/latest"><img src="docs/assets/badges/windows.svg" height="22" alt="Windows 10 / 11" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/tag/v0.8.3"><img src="docs/assets/badges/verified-ja.svg" height="22" alt="Apple 公証済み" /></a>
  <a href="LICENSE"><img src="docs/assets/badges/license.svg" height="22" alt="Apache 2.0" /></a>
  <br />
  <a href="docs/LOCAL_ASR.md"><img src="docs/assets/badges/local.svg" height="22" alt="SenseVoice + Qwen3-ASR" /></a>
  <a href="docs/PROVIDERS.md"><img src="docs/assets/badges/asr-ja.svg" height="22" alt="8 種類の API" /></a>
  <a href="Package.swift"><img src="docs/assets/badges/swift.svg" height="22" alt="Swift" /></a>
  <a href="windows/README.md"><img src="docs/assets/badges/rust.svg" height="22" alt="Rust and egui" /></a>
  <a href="https://github.com/cloveric/tarovoice/actions/workflows/ci.yml"><img src="https://github.com/cloveric/tarovoice/actions/workflows/ci.yml/badge.svg?branch=main" height="22" alt="Mac CI" /></a>
  <a href="https://github.com/cloveric/tarovoice/actions/workflows/windows-ci.yml"><img src="https://github.com/cloveric/tarovoice/actions/workflows/windows-ci.yml/badge.svg?branch=main" height="22" alt="Windows CI" /></a>
</p>

<a href="https://github.com/cloveric/tarovoice/releases/download/v0.8.3/QingYu-v0.8.3-arm64.dmg"><img src="docs/assets/badges/download-ja.svg" width="244" height="56" alt="Mac 版 · Apple シリコン" /></a> &nbsp; <a href="https://github.com/cloveric/tarovoice/releases/download/v0.8.3/QingYu-v0.8.3-win-x64-setup.exe"><img src="docs/assets/badges/download-win-ja.svg" width="244" height="56" alt="Windows x64 版" /></a>

[Windows ポータブル版](https://github.com/cloveric/tarovoice/releases/download/v0.8.3/QingYu-v0.8.3-win-x64.zip) &nbsp; · &nbsp; [Mac CLI ZIP](https://github.com/cloveric/tarovoice/releases/download/v0.8.3/QingYu-CLI-v0.8.3-macos-arm64.zip) &nbsp; · &nbsp; [SHA-256](https://github.com/cloveric/tarovoice/releases/download/v0.8.3/SHA256SUMS.txt) &nbsp; · &nbsp; [リリースノート](https://github.com/cloveric/tarovoice/releases/tag/v0.8.3)

Mac 版は署名・公証済みです。Windows 版は未署名です。

</div>

[使い始める](#使い始める) · [エンジンを選ぶ](#エンジンを選ぶ) · [表記を覚えさせる](#表記を覚えさせる) · [AI 整形](#ai-整形) · [データとプライバシー](#データとプライバシー) · [ビルド](#ビルド)

> **v0.8.3 の新機能** · 話し直したいときは **Esc** でキャンセル。文字起こし中や入力前の文章調整中も使えます。「権限とキー設定」でキーを変更できます。Windows では常駐中のローカル Qwen が停止したときに再起動を試みます。

## 使い始める

1. **音声認識エンジンを選びます。** TaroBird のサービスを使っている場合は「再検出」をクリックします。初めてなら SenseVoice か Qwen3-ASR を選び、「AI 用手順をコピー」でお使いの AI アシスタントに設定と動作確認を依頼できます。モデルと実行環境は別途必要です。[手動での設定方法](docs/LOCAL_ASR.md)
2. **マイクの使用を許可します。** Mac でほかのアプリに入力するには、アクセシビリティの許可も必要です。入力欄にカーソルを置き、Mac は <kbd>Option</kbd> + <kbd>Space</kbd>、Windows は <kbd>Alt</kbd> + <kbd>Space</kbd> を押します。話し終えたらもう一度押します。
3. **そのまま入力を続けられます。** 初期設定では文字がカーソル位置に入ります。先に文章を確認したいときは「自動入力」をオフにしてください。フローティングバーをドラッグすると、アプリを終了するまで位置を覚えます。

**モデルがなくても試せます。** 「お試し入力」に左の文を貼り付け、ローカルの整形ルールを試してみてください。

| 入力 | 整形後 |
| --- | --- |
| Git Hub の A P I ドキュメントを送ってください。 | **GitHub** の **API** ドキュメントを送ってください。 |

## エンジンを選ぶ

| 目的 | おすすめ | 接続方法 |
| --- | --- | --- |
| CPU で素早く入力 | [SenseVoice](docs/LOCAL_ASR.md#sensevoice) | 専用ポートは `18413`。Qwen と併用できます。 |
| TaroBird の設定を活用 | [Qwen3-ASR](docs/LOCAL_ASR.md) | 最初に `8412` を確認します。清語専用の Qwen 常駐サービスは `18412` を使用します。 |
| API キーを利用 | [8 種類の接続先](docs/PROVIDERS.md) | Alibaba Qwen、Doubao、Gemini、Google STT、OpenAI、Groq、Deepgram、互換 API。利用料がかかる場合があります。 |

初期設定をスキップしても **認識と文章整形 → ローカル認識** から設定できます。`8412` で動作する互換 SenseVoice サービスも利用できます。画面は日本語、中国語、英語に対応し、認識できる言語はモデルによって異なります。

| 初めてのローカル設定 | モデルとポートを確認 |
| --- | --- |
| ![設定手順を AI に渡す画面](docs/assets/onboarding-light-ja.png) | ![SenseVoice の接続状態](docs/assets/engines-light-ja.png) |

## 表記を覚えさせる

<table>
<tr><td width="49%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/history-edit-dark-ja.png" /><img src="docs/assets/history-edit-ja.png" width="100%" alt="認識した内容と実際の入力を見比べて修正" /></picture>
</td><td valign="top">

**AGY が HY になったのは、音声認識のとき？ それとも文章を整えたとき？**

**履歴 → 修正** で元の認識結果と入力された文章を比較できます。`HY` を `AGY` に直し、覚えさせたい修正にチェックを入れます。次回から一致する単語を修正し、`WHY` の中の文字はそのまま残します。

一文字だけの修正には周囲の語も使えます。後から辞書に追加したり、修正文を残して学習だけを取り消したりできます。送信済みのメッセージは変わりません。

</td></tr>
</table>

## AI 整形

ローカルのルールだけでも文章を整えられます。素早く入力できる SenseVoice に **AI 整形** を組み合わせると、誤字や句読点を整えやすくなります。その分、少し待ち時間が増えます。v0.8.2 で初めて有効にすると、対象の発話を毎回整形します。設定済みの文字数や録音時間の条件は維持されます。

- **端末内で処理** · Ollama、LM Studio、llama.cpp、MLX。
- **自分のキーで利用** · DeepSeek、Qwen、Doubao、Gemini、OpenAI、Groq、互換サービス。
- **文章の仕上がり** · 整形の強さと文体を選び、独自の指示を追加できます。応答が遅いときはローカルの結果を先に使い、後から届いた修正案を採用するか選べます。

| 変更を一つずつ取り消す | フローティングバーとメニューバー |
| --- | --- |
| ![GitHub と API の表記修正](docs/assets/edit-ja.png) | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/panels-dark-ja.png"><img src="docs/assets/panels-light-ja.png" alt="入力モードの切り替え" /></picture> |

<details open>
<summary><b>ショートカットとリモート端末</b></summary>

録音中、文字起こし中、入力前の文章調整中に **Esc** を押すと、音声入力をキャンセルできます。押したまま話す場合も、先にキーを離す必要はありません。「権限とキー設定」でキャンセルキーを変更できます。

**権限とキー設定 → ショートカットを記録** で使いたいキーを押し、「押して話す」か「切り替え」を選んで保存します。左右どちらかの Control だけでも登録できます。プリセットに戻しても、記録した設定は残ります。

Mac では右 Option、Windows では右 Alt の長押しも選べます。右 Ctrl がある場合は、2 回押して開始し、もう一度 2 回押して終了することもできます。

「貼り付け要求」は貼り付けキーを送ったことを示します。端末に文字が出ない場合は、バーのコピーアイコンから文章を取り出せます。Windows では[対応する端末やリモートデスクトップ](windows/README.md)用に **Ctrl+V**、**Ctrl+Shift+V**、**Shift+Insert** を選べます。Enter は自動送信されません。

[キー設定](docs/assets/shortcuts-ja.png) · [ライト](docs/assets/hud-light-ja.png) · [ダーク](docs/assets/hud-dark-ja.png) · [辞書](docs/assets/lexicon-light-ja.png) · [お試し入力](docs/assets/sandbox-light-ja.png)

</details>

## データとプライバシー

- ローカル認識では音声は端末内に留まります。クラウド認識には接続先ごとの許可が必要です。認識リクエストに個人辞書は添付されません。
- オンラインの AI 整形を有効にすると、端末で修正した本文が送信されます。表記のヒントには本文に登場する語を最大 10 件使用します。オフラインで使う場合はローカルモデルを選んでください。
- プライベートアプリでは端末内で認識と整形を行い、履歴を残さず、入力前に確認します。キーは OS の資格情報ストア、セッションのみ、環境変数のいずれかで管理できます。[詳細](SECURITY.md)

## ビルド

Mac 版は SwiftUI と AppKit を使い、外部の Swift パッケージには依存しません。[Windows 版](windows/README.md)は Rust と egui で動作します。[ソース](https://github.com/cloveric/tarovoice)のルートで、該当するコマンドを実行してください。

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

[開発ガイド](docs/DEVELOPMENT.md) · [設計](docs/DESIGN.md) · [評価](eval/README.md) · [変更履歴](CHANGELOG.md) · [貢献方法](CONTRIBUTING.md)

## 謝辞

ローカルモデルや端末への入力、ショートカットを実際に試し、改善につながる声を届けてくださった [**LINUX DO コミュニティ**](https://linux.do/) の皆さんに感謝します。

TaroBird シリーズ · [Apache 2.0](LICENSE) · [第三者の権利表記](NOTICE) · [問題を報告](https://github.com/cloveric/tarovoice/issues)
