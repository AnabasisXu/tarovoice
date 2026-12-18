<div align="center">

[English](README.md)　 ·　[简体中文](README.zh-CN.md)　 ·　**日本語**

<a href="https://github.com/cloveric/tarobird-voice/releases/latest"><img src="docs/assets/hero-banner-ja.png" width="100%" alt="清語で録音を始め、話した内容を入力するまで" /></a>

# 清語 · QingYu

**Mac で使える多言語対応の音声入力アプリ。Option とスペースを押して話し、もう一度押すとカーソルの位置に文字が入ります。**

**[v0.5.1 をダウンロード（Apple シリコン）](https://github.com/cloveric/tarobird-voice/releases/download/v0.5.1/QingYu-v0.5.1-arm64.dmg)**　 ·　[リリースノートとチェックサム](https://github.com/cloveric/tarobird-voice/releases/latest)

macOS 14 以降　 ·　約 4.1 MB　 ·　Developer ID 署名済み・Apple 公証済み　 ·　[Apache 2.0](LICENSE)

</div>

**表示言語について**　画像は開発版のものです。ようこそ画面の左下かサイドバー上部の地球アイコンから、日本語、英語、簡体字中国語、またはシステムの言語を選べます。音声認識の設定はそのままです。配布中の v0.5.1 は簡体字中国語の表示にのみ対応しています。

**音声入力の言語**　ローカルの Qwen は日本語、英語、中国語などを自動で認識します。対応言語はエンジンによって異なります。オンラインサービスによっては初期設定が中国語です。「認識と文章整形」の詳細設定で認識言語を変更できます。

## はじめての音声入力

1. **清語をインストールする**　DMG を開き、アプリを「アプリケーション」にドラッグします。更新時は先に旧版を終了してください。設定は引き継がれます。
2. **認識エンジンを選ぶ**　TaroBird のローカルサービスを利用中なら「再検出」を押します。初めて使う場合は[設定ガイド](docs/LOCAL_ASR.md)に沿って Qwen3-ASR を準備し、「常駐を有効にする」を選びます。[オンラインサービス](docs/PROVIDERS.md)を使う場合は、ご自身の API キーを入力して音声の送信を許可してください。利用料がかかる場合があります。
3. **話してみる**　マイクとアクセシビリティの使用を許可します。入力欄で <kbd>Option ⌥</kbd> + <kbd>スペース</kbd> を押し、話し終えたらもう一度押します。初期設定では、認識結果がそのまま入力されます。

モデルやキーがなくても、端末内で文章の整形を試せます。ようこそ画面で「スキップして試す」を選び、左の列の例文を貼り付けて「整形」を押してください。

| 音声認識の結果 | 整形後 |
| --- | --- |
| あとで Git Hub のリンクを送ります。 | あとで **GitHub** のリンクを送ります。 |
| 金曜日までに A P I の資料を共有してください。 | 金曜日までに **API** の資料を共有してください。 |
| X code で Swift UI のプロジェクトを開きます。 | **Xcode** で **SwiftUI** のプロジェクトを開きます。 |

## すぐに入力するか、確認してから入力するか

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

v0.5.1 では Swift 75 件、Python 11 件のテストに合格しました。クラウド API のテストにはオフラインのモックを使用しています。合成音声 16 件は回帰テスト用です。実際の認識結果は話し方や録音環境によって異なります。

[開発ガイドと CLI](docs/DEVELOPMENT.md) · [設計](docs/DESIGN.md) · [評価](eval/README.md) · [更新履歴](CHANGELOG.md) · [開発への参加](CONTRIBUTING.md)

## 謝辞

ローカルモデルの運用や中国語入力の工夫を共有してくださる **[LINUX DO コミュニティ](https://linux.do/)** の皆さまに感謝します。

清語は TaroBird のオープンソースプロジェクトです。[Apache License 2.0](LICENSE) · [著作権表示](NOTICE) · [問題を報告](https://github.com/cloveric/tarobird-voice/issues)
