<p align="center"><img src="../../docs/banner.svg" alt="RustyTranslationNow" width="100%"></p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-3b4a9c?style=for-the-badge" alt="Windows 10 | 11">
  <img src="https://img.shields.io/badge/macOS-14.2%2B-4c5fd0?style=for-the-badge" alt="macOS 14.2+">
  <img src="https://img.shields.io/badge/Linux-x86__64-2f8f6b?style=for-the-badge" alt="Linux x86_64">
  <img src="https://img.shields.io/badge/Rust-b7410e?style=for-the-badge&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/languages-78-2f8f6b?style=for-the-badge" alt="78 languages">
  <img src="https://img.shields.io/badge/license-all%20rights%20reserved-9c2f5c?style=for-the-badge" alt="All rights reserved">
</p>

<p align="center">
<img src="../../ui/flags/gb.svg" width="18" alt=""> <a href="../../README.md">English</a> &nbsp;
<img src="../../ui/flags/il.svg" width="18" alt=""> <a href="README.he.md">עברית</a> &nbsp;
<img src="../../ui/flags/cn.svg" width="18" alt=""> <a href="README.zh.md">中文</a> &nbsp;
<img src="../../ui/flags/jp.svg" width="18" alt=""> <b>日本語</b> &nbsp;
<img src="../../ui/flags/ru.svg" width="18" alt=""> <a href="README.ru.md">Русский</a> &nbsp;
<img src="../../ui/flags/ua.svg" width="18" alt=""> <a href="README.uk.md">Українська</a> &nbsp;
<img src="../../ui/flags/es.svg" width="18" alt=""> <a href="README.es.md">Español</a> &nbsp;
<img src="../../ui/flags/de.svg" width="18" alt=""> <a href="README.de.md">Deutsch</a> &nbsp;
<img src="../../ui/flags/pl.svg" width="18" alt=""> <a href="README.pl.md">Polski</a> &nbsp;
<img src="../../ui/flags/fr.svg" width="18" alt=""> <a href="README.fr.md">Français</a>
</p>

<h3 align="center">自分の言語で話すだけ。Discord、Zoom、ゲームの相手には相手の言語で届きます。</h3>
<p align="center">個人利用は無料。Windows、Mac、Linux 対応。お使いのパソコン上で動作し、当方のサーバーは経由しません。</p>

<p align="center"><img src="../../docs/screenshot.png" alt="RustyTranslationNow" width="820"></p>

## ⚡ 仕組み

```mermaid
flowchart LR
    A["あなたのマイク"] --> B["ノイズ除去"] --> C["リアルタイム翻訳"] --> D["仮想マイク"] --> E["Discord、Zoom、ゲーム"]
    style A fill:#3b4a9c,stroke:#3b4a9c,color:#ffffff
    style B fill:#4c5fd0,stroke:#4c5fd0,color:#ffffff
    style C fill:#b7410e,stroke:#b7410e,color:#ffffff
    style D fill:#9c2f5c,stroke:#9c2f5c,color:#ffffff
    style E fill:#2f8f6b,stroke:#2f8f6b,color:#ffffff
```

## ✨ 機能

- 🎙️ **3つのモード：** 翻訳、自分の声、ミュート。グローバルホットキーとプッシュトゥトークに対応
- 💬 **ライブ字幕**。他のウィンドウの上にも表示可能（ゲームはボーダーレスモード）
- 👂 **相手の話も理解：** 相手の発言をあなたの言語の字幕で表示（クラウドエンジン） · Windows, Linux
- 🔊 **クリアな音声：** ノイズ除去を内蔵。自分の声の確認も可能
- 📇 **ヘブライ語の名前：** ローカルエンジンでは 12,000 以上の名と姓が英語表記のまま残ります。מעיין は「泉」ではなく Maayan になります
- 🗣️ **あなたの声：** ローカルエンジンと Palabra で音声クローンに対応。内蔵の男性・女性の声も選べます
- 🎓 **自分の声を学習：** 7言語のいずれかで数分間文を読み上げると、ローカル音声があなたのPCで学習します。バックアップと削除にも対応
- 🔀 **組み合わせ：** 翻訳はクラウド、発声はあなたのPC。より自分らしい声に
- 🎛️ **管理も安心：** 有料エンジンの1日の上限、プロファイル、文字起こしの書き出し
- 🪶 **軽量：** 翻訳中にウィンドウを閉じるとメモリを解放し、アプリはトレイに残ります
- 🛟 **困ったとき：** 更新の確認と、キー・録音・文字起こしを含まない不具合レポート

<p align="center"><img src="../../docs/voice.png" alt="RustyTranslationNow" width="640"></p>

## 🚀 インストール

1. [**Releases**](../../../../releases) からお使いのシステム用のファイルをダウンロードします。

   | システム | ファイル | インストール方法 |
   |---|---|---|
   | 🪟 **Windows** 10, 11 | `x64-setup.exe` | 実行します。インストールしたくない場合は**ポータブル版**ZIPがあります。データは同じフォルダーに保存されます |
   | 🍎 **Mac**, macOS 14.2 以降 | `universal.dmg` | 開いてアプリを **Applications** にドラッグします |
   | 🐧 **Linux**, 64-bit | `amd64.deb` または `amd64.AppImage` | `.deb` をソフトウェアセンターで開くか、`.AppImage` に実行権限を付けて実行します |

2. 仮想マイク。**Windows と Mac:** 無料の [**VB-CABLE**](https://vb-audio.com/Cable/) を管理者としてインストールし、再起動します。**Linux:** インストール不要です。アプリが自動で作成します。
3. **Settings > Engine** を開き、エンジンを選んでキーを貼り付けます。
4. **Computer check** を開きます。必要なものをすべて確認し、直すべき点を示します。
5. Discord で **設定 > 音声・ビデオ > 入力デバイス** を開き、仮想マイクを選びます（Windows は **CABLE Output** または **Rusty Mic**、Mac は **VB-Cable**、Linux は **Rusty-Mic**）。そこのノイズ抑制はオフにします。

> [!WARNING]
> インストーラーにはコード署名がないため、Windows が警告を表示する場合があります。**詳細情報**、**実行** の順に選んでください。`SHA256SUMS.txt` でファイルを検証できます。
>
> **Mac:** macOS がアプリをブロックした場合は、**システム設定 > プライバシーとセキュリティ** で **このまま開く** を選びます。マイクと、ショートカット用の **入力監視** を許可してください。
>
> **Linux:** X11 セッションではゲーム中もショートカットが使えます。Wayland では一部のプログラムの上でのみ動作します。

## 🧠 翻訳エンジン

| エンジン | 料金 | 相手に届く言語数 | 必要なもの |
|---|---|:---:|---|
| 🔵 **Google Gemini** | 無料（上限あり） | **78** | 無料のキー |
| 🟢 **OpenAI** | 1時間あたり約 $2 | **13** | API キー |
| 🟣 **Palabra AI** | 1時間あたり約 $2.40 | **約 35** | API キー |
| 🟠 **自分のパソコン** | 無料（上限なし） | **26** | 8GB の NVIDIA グラフィックカード、メモリ 16GB、ディスク 25GB |

> [!NOTE]
> API キーは ChatGPT や Gemini のサブスクリプションとは別のものです。Gemini の無料枠では、Google が音声を製品の改善に使用する場合があります。キーのプロジェクトで課金が無効なら、請求は発生しません。ローカルエンジンでは、話した内容がパソコンの外に出ることはありません。
>
> **自分のパソコン** には Windows または Linux が必要です。Mac には NVIDIA カードがないため、クラウドエンジンを使ってください。Linux でのこのエンジンは新しく、実際の NVIDIA カードではまだ試していません。

## ⏱️ 遅延について

アプリによる遅延はごくわずかです。残りは翻訳サービスによるもので、文の一部を先に聞く必要があるため、およそ **1〜3秒** を見込んでください。実際の遅延はウィンドウに表示されます。

> [!TIP]
> 相手には翻訳音声であることを伝え、音声サンプルは自分の声だけを録音してください。

## 📜 ライセンス

**Copyright © 2026 EladWidawski. All rights reserved.** ソースコードは、読んで確認できるように公開しています。アプリは無料で使えますが、コードを競合製品の作成に使うこと、再配布や販売をすることはできません。条件の全文は [LICENSE](../../LICENSE) をご覧ください。サードパーティの部分にはそれぞれのライセンスが適用されます：[THIRD_PARTY.md](../../THIRD_PARTY.md)。
