<div align="center">

[English](README.md) &nbsp;·&nbsp; [简体中文](README.zh-CN.md) &nbsp;·&nbsp; **日本語**

# 清語 · QingYu

Mac と Windows で多言語の音声入力。ローカルの Qwen か、お手持ちの API キーで利用できます。

<p>
  <a href="https://github.com/cloveric/tarobird-voice/releases/tag/v0.7.0"><img src="docs/assets/badges/tag.svg" height="22" alt="清語 v0.7.0" /></a>
  <a href="https://github.com/cloveric/tarobird-voice/releases/latest"><img src="docs/assets/badges/mac.svg" height="22" alt="macOS 14 以降" /></a>
  <a href="docs/PROVIDERS.md"><img src="docs/assets/badges/asr-ja.svg" height="22" alt="端末内での認識と 8 種類の API" /></a>
  <a href="https://github.com/cloveric/tarobird-voice/releases/tag/v0.7.0"><img src="docs/assets/badges/verified-ja.svg" height="22" alt="Apple 公証済み" /></a>
  <br />
  <a href="Package.swift"><img src="docs/assets/badges/swift.svg" height="22" alt="Swift 5 と 6" /></a>
  <a href="Package.swift"><img src="docs/assets/badges/deps-ja.svg" height="22" alt="外部の Swift パッケージに依存しません" /></a>
  <a href="LICENSE"><img src="docs/assets/badges/license.svg" height="22" alt="Apache ライセンス 2.0" /></a>
  <a href="https://github.com/cloveric/tarobird-voice/actions/workflows/ci.yml"><img src="https://github.com/cloveric/tarobird-voice/actions/workflows/ci.yml/badge.svg?branch=main" height="22" alt="main ブランチの CI ステータス" /></a>
</p>

<a href="https://github.com/cloveric/tarobird-voice/releases/latest"><img src="docs/assets/hero-banner-ja.png" width="100%" alt="清語で録音を始め、話した内容を入力するまで" /></a>

<a href="https://github.com/cloveric/tarobird-voice/releases/download/v0.7.0/QingYu-v0.7.0-arm64.dmg"><img src="docs/assets/badges/download-ja.svg" width="244" height="56" alt="清語 Mac 版をダウンロード · Apple シリコン · 4.7 MB DMG" /></a>&nbsp;&nbsp;<a href="https://github.com/cloveric/tarobird-voice/releases/download/v0.7.0/QingYu-v0.7.0-win-x64-setup.exe"><img src="docs/assets/badges/download-win-ja.svg" width="244" height="56" alt="清語 Windows 版をダウンロード · Windows x64 · 5.7 MB EXE" /></a>

[使い方](#使い方) &nbsp; &nbsp; [Windows](windows/README.md) &nbsp; &nbsp; [画面紹介](#画面紹介) &nbsp; &nbsp; [ローカル設定](docs/LOCAL_ASR.md) &nbsp; &nbsp; [クラウド&nbsp;API](docs/PROVIDERS.md) &nbsp; &nbsp; [チェックサム](https://github.com/cloveric/tarobird-voice/releases/tag/v0.7.0) &nbsp; &nbsp; [更新履歴](CHANGELOG.md)

</div>

> **v0.7.0 の新機能** · Mac・Windows 両対応で、軽量 AI 整形（#11・デフォルトオフ、DeepSeek / Qwen / Gemini Flash-Lite / OpenAI / Groq / Ollama など 11 プリセット、「すべて（毎回）」・文字数・録音時間の自動トリガーと項目別取り消し対応）を追加しました。配色・文字サイズ・外観モード（システムに合わせる／ライト／ダーク）と静的フロートプレビューをサイドバーの「テーマ」画面に集約し、お試し入力画面を整理（#16）。サイドバー下部と権限画面から SHA-256 検証付きでアプリ内更新できるようになり（#14）、Windows のクリック判定・初回フォーカス・録音復元バー・高 DPI 端揃えも修正しています（#13）。

## 使い方

1. **清語をインストールする**　DMG を開き、アプリを「アプリケーション」にドラッグします。更新時は先に旧版を終了してください。設定は引き継がれます。
2. **認識エンジンを選ぶ**　TaroBird のローカルサービスを利用中なら「再検出」を押します。初めて使う場合は[設定ガイド](docs/LOCAL_ASR.md)に沿って Qwen3-ASR を準備し、「常駐を有効にする」を選びます。[オンラインサービス](docs/PROVIDERS.md)を使う場合は、ご自身の API キーを入力して音声の送信を許可してください。利用料がかかる場合があります。
3. **話してみる**　マイクとアクセシビリティの使用を許可します。入力欄で <kbd>Option ⌥</kbd> + <kbd>スペース</kbd> を押し、話し終えたらもう一度押します。初期設定では、認識結果がそのまま入力されます。

モデルやキーがなくても、端末内で文章の整形を試せます。ようこそ画面で「スキップして試す」を選び、左の列の例文を貼り付けて「整形」を押してください。

| 音声認識の結果 | 整形後 |
| --- | --- |
| あとで Git Hub のリンクを送ります。 | あとで **GitHub** のリンクを送ります。 |
| 金曜日までに A P I の資料を共有してください。 | 金曜日までに **API** の資料を共有してください。 |
| X code で Swift UI のプロジェクトを開きます。 | **Xcode** で **SwiftUI** のプロジェクトを開きます。 |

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
- **オンライン認識はサービスごとに許可します。** Alibaba Qwen、Doubao、Google Gemini、Google Cloud STT、OpenAI、Groq、Deepgram、OpenAI 互換の接続先を選べます。キーの管理方法はキーチェーン、今回のセッションのみ、環境変数から選択できます。
- **ユーザー辞書の語句は端末内に残ります。** 外部サービスによる文章の推敲は別途有効にします。プライバシー保護の対象アプリでは認識と整形をローカルで行い、入力前に確認します。履歴は残りません。自動入力に失敗した場合は、クリップボードから貼り付けられます。
- 初期設定が済むと、単体配布版はメインウインドウを開いている間、標準で 1 日に 1 回 GitHub の新しい正式版を確認します。アプリメニューで無効にできます。[セキュリティとデータの扱い](SECURITY.md)

## ビルドとテスト

SwiftUI と AppKit を使用し、サードパーティの Swift パッケージには依存していません。macOS 14 以降と Swift 6 のツールチェーンが必要です。

```sh
git clone https://github.com/cloveric/tarobird-voice.git
cd tarobird-voice
swift test
./scripts/build-app.sh release
./scripts/run.sh
```

v0.7.0 では Swift 92 件、Python 11 件、Windows Rust 90 件のテストに合格しました。クラウド API のテストにはオフラインのモックを使用しています。合成音声 16 件は回帰テスト用です。実際の認識結果は話し方や録音環境によって異なります。

[開発ガイドと CLI](docs/DEVELOPMENT.md) · [設計](docs/DESIGN.md) · [評価](eval/README.md) · [更新履歴](CHANGELOG.md) · [開発への参加](CONTRIBUTING.md)

## 謝辞

ローカルモデルの運用や中国語入力の工夫を共有してくださる **[LINUX DO コミュニティ](https://linux.do/)** の皆さまに感謝します。

清語は TaroBird のオープンソースプロジェクトです。[Apache License 2.0](LICENSE) · [著作権表示](NOTICE) · [問題を報告](https://github.com/cloveric/tarobird-voice/issues)
