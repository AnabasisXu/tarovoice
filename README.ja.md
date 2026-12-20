<div align="center">

[English](README.md) &nbsp;·&nbsp; [简体中文](README.zh-CN.md) &nbsp;·&nbsp; **日本語**

# 清語 · QingYu（TaroVoice）

Mac と Windows で多言語の音声入力。ローカルの Qwen、SenseVoice またはお手持ちの API キーで認識し、ミリ秒級のローカル整形とオプションの低遅延 AI 仕上げを組み合わせられます。

<p>
  <a href="https://github.com/cloveric/tarovoice/releases/tag/v0.8.1"><img src="docs/assets/badges/tag.svg" height="22" alt="清語 v0.8.1" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/latest"><img src="docs/assets/badges/mac.svg" height="22" alt="macOS 14 以降" /></a>
  <a href="docs/PROVIDERS.md"><img src="docs/assets/badges/asr-ja.svg" height="22" alt="端末内での認識と 8 種類の API" /></a>
  <a href="https://github.com/cloveric/tarovoice/releases/tag/v0.8.1"><img src="docs/assets/badges/verified-ja.svg" height="22" alt="Apple 公証済み" /></a>
  <br />
  <a href="Package.swift"><img src="docs/assets/badges/swift.svg" height="22" alt="Swift 5 と 6" /></a>
  <a href="Package.swift"><img src="docs/assets/badges/deps-ja.svg" height="22" alt="外部の Swift パッケージに依存しません" /></a>
  <a href="LICENSE"><img src="docs/assets/badges/license.svg" height="22" alt="Apache ライセンス 2.0" /></a>
  <a href="https://github.com/cloveric/tarovoice/actions/workflows/ci.yml"><img src="https://github.com/cloveric/tarovoice/actions/workflows/ci.yml/badge.svg?branch=main" height="22" alt="main ブランチの CI ステータス" /></a>
</p>

<a href="https://github.com/cloveric/tarovoice/releases/latest"><img src="docs/assets/hero-banner-ja.png" width="100%" alt="清語で録音を始め、話した内容を入力するまで" /></a>

<a href="https://github.com/cloveric/tarovoice/releases/download/v0.8.1/QingYu-v0.8.1-arm64.dmg"><img src="docs/assets/badges/download-ja.svg" width="244" height="56" alt="清語 Mac 版をダウンロード · Apple シリコン · 5.0 MB DMG" /></a>&nbsp;&nbsp;<a href="https://github.com/cloveric/tarovoice/releases/download/v0.8.1/QingYu-v0.8.1-win-x64-setup.exe"><img src="docs/assets/badges/download-win-ja.svg" width="244" height="56" alt="清語 Windows 版をダウンロード · Windows x64 · 5.8 MB EXE" /></a>

[使い方](#使い方) &nbsp; &nbsp; [AI&nbsp;仕上げ](#ai-文章仕上げオプション) &nbsp; &nbsp; [Windows](windows/README.md) &nbsp; &nbsp; [画面紹介](#画面紹介) &nbsp; &nbsp; [ローカル設定](docs/LOCAL_ASR.md) &nbsp; &nbsp; [クラウド&nbsp;API](docs/PROVIDERS.md) &nbsp; &nbsp; [チェックサム](https://github.com/cloveric/tarovoice/releases/tag/v0.8.1) &nbsp; &nbsp; [更新履歴](CHANGELOG.md)

</div>

> **v0.8.1 の新機能** · 「ローカル認識 → [SenseVoice · 軽量](docs/LOCAL_ASR.md#sensevoice)」で「AI 用手順をコピー」を選ぶと、設定を AI に依頼できます。Qwen との併用も可能です。修正済みの履歴から固有名詞を追加で学習でき、AI 仕上げ後も表記を確認します。

## 使い方

1. **清語をインストールする**　Mac では DMG を開き、アプリを「アプリケーション」にドラッグします。Windows ではインストーラーを実行するか ZIP を展開します。更新時は先に旧版を終了してください。設定は引き継がれます。
2. **認識エンジンを選ぶ**　TaroBird のローカルサービスを利用中なら「再検出」を押します。初めて使う場合は[設定ガイド](docs/LOCAL_ASR.md)に沿って Qwen3-ASR または SenseVoice を準備します。[オンラインサービス](docs/PROVIDERS.md)を使う場合は、ご自身の API キーを入力して音声の送信を許可してください。利用料がかかる場合があります。
3. **話してみる**　マイクの使用を許可します。Mac でほかのアプリに直接入力するには、アクセシビリティの許可も必要です。入力欄で <kbd>Option ⌥</kbd> + <kbd>スペース</kbd>（Windows は <kbd>Alt</kbd> + <kbd>スペース</kbd>）を押し、話し終えたらもう一度押します。初期設定では、認識結果がそのまま入力されます。

モデルやキーがなくても、端末内で文章の整形を試せます。ようこそ画面で「スキップして試す」を選び、左の列の例文を貼り付けて「整形」を押してください。

| 音声認識の結果 | 整形後 |
| --- | --- |
| あとで Git Hub のリンクを送ります。 | あとで **GitHub** のリンクを送ります。 |
| 金曜日までに A P I の資料を共有してください。 | 金曜日までに **API** の資料を共有してください。 |
| X code で Swift UI のプロジェクトを開きます。 | **Xcode** で **SwiftUI** のプロジェクトを開きます。 |

## AI 文章仕上げ（オプション）

初期設定はオフのため、端末内ルールによる高速整形をそのまま維持します。サイドバーやフロートからオンにすると、低遅延モデルで話し言葉を自然に整えます。

- **11 のオンライン／ローカルプリセット**：**DeepSeek**、**Alibaba Qwen**、**Volcengine Doubao**、**Google Gemini Flash-Lite**、**OpenAI**、**Groq**（低遅延のため思考モードは標準オフ、ASR キー再利用に対応）に加え、**Ollama**、**LM Studio**、**llama.cpp**、**MLX**、および **OpenAI 互換エンドポイント**に対応。
- **3 段階の整理度 ＋ 6 種類のトーン**：軽め／自然（標準）／簡潔要約を選べ、温かめ・詩的・クール・フォーマル・ロマンチック・ユーモアのトーンや補足指示も設定可能。どの段階でも「言い直し」の訂正や `anti gravity → Antigravity` のような英語表記の結合に対応します。
- **柔軟なトリガー・品質チェック・チャット向け句読点**：毎回・文字数（40／60／100 字）・録音時間（10／15 秒）で自動実行し、タイムアウト時は先にローカル版を入力して後から差し替え可能。数値・日時・否定語の変化を検知し、標準／スペース区切り／ミニマルの句読点スタイルは個別に元に戻せます。

## 画面紹介

<table>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/panels-dark-ja.png" /><img src="docs/assets/panels-light-ja.png" width="100%" alt="デスクトップのフロートと最近の音声入力を表示したメニュー" /></picture>

**直前の一文をもう一度使う**

メニューバーの「最近の音声入力」から項目をクリックすると全文をコピーできます。上部のエンジン名をクリックすれば、別のサービスに切り替えられます。

</td>
<td width="50%" valign="top">
<img src="docs/assets/edit-ja.png" width="100%" alt="原文と見比べながら個別に変更を取り消す画面" />

**変更を一つずつ確認する**

「自動入力」をオフにすると、入力前に文章を編集できます。「変更」を開き、API の表記を残しながら GitHub の変更だけを取り消すこともできます。

</td>
</tr>
</table>

**履歴の修正から学習**

「履歴 → 修正」でテキストを直し、辞書に覚えさせる項目を選びます。「HY」を「AGY」に修正しても、「WHY」はそのままです。中国語で一文字だけ直した場合は前後の語を含む候補が表示されます。学習を取り消しても履歴の修正は残り、他のアプリに送信済みの文章も変わりません。

保存済みの修正を開き直すと、未学習の表記を選んで「辞書に登録」できます。「Linux Do」を「LinuxDo」に直しても、単独の「Linux」はそのままです。

キーを押している間だけ話すには「権限とキー設定」で **「右 Option 長押し」** を選びます。指を離すと録音が終わります。

<details open>
<summary><b>初期設定、認識エンジン、ユーザー辞書、お試し入力欄を見る</b></summary>

| ようこそ画面 | 認識と文章整形 |
| --- | --- |
| ![ローカル Qwen の設定](docs/assets/onboarding-light-ja.png) | ![認識エンジンの選択](docs/assets/engines-light-ja.png) |
| **ユーザー辞書** | **お試し入力** |
| ![単語と別名の管理](docs/assets/lexicon-light-ja.png) | ![認識結果と整形後の比較](docs/assets/sandbox-light-ja.png) |

人名やプロジェクト名に別名を登録し、ピンインや頭文字で検索できます。CSV や JSON の読み込み前に重複や競合を確認できます。[ライト表示](docs/assets/hud-light-ja.png) · [ダーク表示](docs/assets/hud-dark-ja.png)

</details>

## 表示言語と音声認識の言語

**表示言語**　ようこそ画面の左下かサイドバー上部の地球アイコンから、日本語、英語、簡体字中国語、またはシステムの言語を選べます。音声認識の設定はそのままです。

**音声認識の言語**　ローカルの Qwen は日本語、英語、中国語などを自動で認識します。対応言語はエンジンによって異なります。オンラインサービスによっては初期設定が中国語です。「認識と文章整形」の詳細設定で認識言語を変更できます。

## 音声とテキストの扱い

- **ローカル認識が標準です。** まずポート 8412 で動作中の Qwen3-ASR を探します。モデルと実行環境を用意すれば、ポート 18412 で清語専用のサービスを常駐させることもできます。共有サービスが復帰すると、専用サービスはモデルを解放します。
- **軽量なローカル認識。** 「認識と文章整形 → ローカル認識」で [SenseVoice](docs/LOCAL_ASR.md#sensevoice) を選べます。ポート 8412 の対応サービスは自動で検出します。Qwen と併用する場合は、別途用意した SenseVoice サービスをポート 18413 で起動してください。
- **オンライン認識はサービスごとに許可します。** Alibaba Qwen、Doubao、Google Gemini、Google Cloud STT、OpenAI、Groq、Deepgram、OpenAI 互換の接続先を選べます。キーの管理方法はキーチェーン、今回のセッションのみ、環境変数から選択できます。
- **オンライン認識には辞書を添付しません。** オンライン推敲を別途有効にすると、修正済みの本文にある語句だけを最大 10 件、表記のヒントとして添えます。プライバシー保護の対象アプリでは認識と整形をローカルで行い、入力前に確認します。履歴は残りません。自動入力に失敗した場合は、クリップボードから貼り付けられます。
- 初期設定が済むと、単体配布版はメインウインドウを開いている間、標準で 1 日に 1 回 GitHub の新しい正式版を確認します。アプリメニューで無効にできます。[セキュリティとデータの扱い](SECURITY.md)

## ビルドとテスト

SwiftUI と AppKit を使用し、サードパーティの Swift パッケージには依存していません。macOS 14 以降と Swift 6 のツールチェーンが必要です。

```sh
git clone https://github.com/cloveric/tarovoice.git
cd tarovoice
swift test
./scripts/build-app.sh release
./scripts/run.sh
```

v0.8.1 では Swift 123 件、Python 13 件、Windows Rust 118 件（共通 AI 品質ケース 173 件を含む）のテストに合格しました。クラウド API のテストにはオフラインのモックを使用しています。合成音声 16 件は回帰テスト用です。実際の認識結果は話し方や録音環境によって異なります。

[開発ガイドと CLI](docs/DEVELOPMENT.md) · [設計](docs/DESIGN.md) · [評価](eval/README.md) · [更新履歴](CHANGELOG.md) · [開発への参加](CONTRIBUTING.md)

## 謝辞

ローカルモデルの運用や中国語入力の工夫を共有してくださる **[LINUX DO コミュニティ](https://linux.do/)** の皆さまに感謝します。

清語は TaroBird のオープンソースプロジェクトです。[Apache License 2.0](LICENSE) · [著作権表示](NOTICE) · [問題を報告](https://github.com/cloveric/tarovoice/issues)
