<img src="https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/logo.webp" width="96" alt="Claude Launcherのロゴ。ウインクする猫の形をした吹き出し">

# claude-code-launcher

[![CI](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml) [![npm](https://img.shields.io/npm/v/@barandev/claude-launcher)](https://www.npmjs.com/package/@barandev/claude-launcher) [![license](https://img.shields.io/badge/license-MIT%20%2B%20Attribution-blue)](https://github.com/BaranDev/claude-code-launcher/blob/main/LICENSE) [![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/BaranDev/claude-code-launcher/badge)](https://scorecard.dev/viewer/?uri=github.com/BaranDev/claude-code-launcher)

<p align="center"><a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.md">English</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.tr.md">Türkçe</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.zh-CN.md">简体中文</a> · <b>日本語</b> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.ko.md">한국어</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.es.md">Español</a></p>

<p align="center"><a href="#できること">できること</a> · <a href="#テーマ">テーマ</a> · <a href="#インストール">インストール</a> · <a href="#安全のための設計">安全のための設計</a> · <a href="#ヘルプ">ヘルプ</a> · <a href="#ライセンス">ライセンス</a></p>

**どのClaude Codeセッションにも、元のフォルダーのまま数秒で戻れます。**

非公式のコミュニティーツールです。Anthropicとは関係がなく、Anthropicの承認も受けていません。

[Claude Code](https://docs.anthropic.com/en/docs/claude-code)は、30日間使っていないセッションを通知なしに削除します。残ったセッションも、これまで作業したあちこちのフォルダーに散らばっています。このランチャーは、全プロジェクトの全セッションを1つの一覧にまとめます。選んだセッションは、そのセッションのフォルダーで開きます。削除されそうなセッションは、事前に知らせます。

```bash
npm i -g @barandev/claude-launcher
ccl
```

<sub>まず試すだけなら `npx @barandev/claude-launcher`</sub>

<video src="https://github.com/user-attachments/assets/67bc397b-bcb6-46b7-9049-2a243382e384" controls>
  <a href="https://github.com/BaranDev/claude-code-launcher"><img src="https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/preview.png" alt="全プロジェクトのClaudeセッションを1つの一覧に表示"></a>
</video>

はじめての方は[チュートリアル動画](https://github.com/BaranDev/claude-code-launcher/blob/main/TUTORIAL.md)をご覧ください。基本は1分で、機能ごとの短い動画もあります。アプリとドキュメントは、今のところ英語のみです。

## できること

- **全セッションを1つの一覧に。** 名前や入力した内容で検索できます。よく使うものにはスターを付け、残りはグループ分けできます
- **セッションを失わない。** Claude Codeがもうすぐ削除するセッションがわかり、キー1つですべて残せます。削除されたセッションも30日間は復元できます
- **1つのウィンドウで複数のセッション。** タブでも横並びでも動き続けます。対応が必要になるとポップアップで知らせます
- **同じセッションをキー1つで開き直す。** 開いているタブに名前を付けて保存すれば、Enterで同じ順番のまま全部開きます
- **元に戻す。** フォルダーごとに有効にすると、好きなメッセージの前の状態にファイルを戻せます。シェルコマンドで変更されたファイルも戻せます
- **使用制限を画面上部に表示。** 5時間と7日間の使用制限と、リセットされる時刻がわかります
- **別のパソコンへ移行。** セッション、Skills、設定を1つのファイルにまとめます。ログイン情報は含まれません
- **仕事用と個人用のアカウント。** ログイン情報と設定はアカウントごとに別々で、セッションはどのアカウントでも表示されます
- **どのセッションの背景にもピクセルアート。** テーマは5種類。自分で作ることもできます

すべての機能、キー、コマンド、設定は[GUIDE.md](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md)で説明しています。

## テーマ

Ctrl+Oでテーマを切り替えられます。同じ画面で自作もできます。Claudeと短くやり取りして作ってもらうこともできます。方法は[SKINS.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SKINS.md)をご覧ください。

| Synthwave | Voyage |
| --- | --- |
| ![Synthwaveテーマ](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/synthwave-picker.webp) | ![Voyageテーマ](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/voyage-picker.webp) |
| 暗い街の上に広がるネオンの夕焼け。標準のテーマ | 紺と金の夜の海 |

| Bubblegum Light | Bubblegum Dark |
| --- | --- |
| ![Bubblegum Lightテーマ](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/bubblegum-picker.webp) | ![Bubblegum Darkテーマ](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/bubblegum-dark-picker.webp) |
| 昼のお菓子の王国。パステルピンクで明るい雰囲気 | 同じ王国の夜。落ち着いていて目に優しい |

| Medieval |
| --- |
| ![Medievalテーマ](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/medieval-picker.webp) |
| 夕暮れの城と騎士、そしてドラゴン |

## インストール

<p>
<a href="https://questlog.cc">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://questlog.cc/decorations/raven-moon?title=Claude%20Launcher&amp;code=npm%20i%20-g%20%40barandev%2Fclaude-launcher&amp;time=night">
  <img src="https://questlog.cc/decorations/raven-moon?title=Claude%20Launcher&amp;code=npm%20i%20-g%20%40barandev%2Fclaude-launcher" width="100%" alt="大きな月の前で手紙をくわえたワタリガラスのピクセルアート">
</picture>
</a>
</p>

続けて使うならnpmでインストールしてください。短い`ccl`コマンドと、長い`claude-launcher`コマンドが使えるようになります。

```bash
npm i -g @barandev/claude-launcher
ccl
```

Node.jsがない場合は、お使いのパッケージマネージャーを利用できます。

| パッケージマネージャー | 対象 | コマンド |
| --- | --- | --- |
| Homebrew | macOS、Linux | `brew install barandev/tap/claude-code-launcher` |
| Scoop | Windows | `scoop bucket add barandev https://github.com/BaranDev/homebrew-tap`の後に`scoop install barandev/claude-code-launcher` |
| Chocolatey | Windows、管理者として実行 | `choco install claude-code-launcher` |
| Cargo | Rustがあればどの環境でも | `cargo install claude-code-launcher` |
| winget | Windows | 近日対応 |

これらの方法では`claude-launcher`がインストールされます。`ccl`はウェルカム画面から追加できます。どちらの名前でも動作は同じです。

ワンライナーでもインストールできます。リリースのバイナリをダウンロードし、SHA256を確認してからインストールします。

```powershell
irm https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.ps1 | iex
```

```bash
curl -fsSL https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.sh | sh
```

Windows x64、Linux x64、macOS arm64、macOS x64で動作します。Claude Code 2.1.335以降が必要です。Windows Terminal、kitty、WezTerm、iTerm2、GNOME Terminalなど、truecolor対応のターミナルできれいに表示されます。[インストールの詳細](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#install)

### アップデート

`ccl update`は、インストールしたときと同じ方法で最新版を入れます。パッケージマネージャーや`cargo install`で入れた場合は、実行するコマンドを表示します。[アップデートの詳細](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#update)

### アンインストール

先に`ccl uninstall`を実行してください。その後、インストールしたときと同じ方法でパッケージを削除します。npmなら`npm rm -g @barandev/claude-launcher`です。セッションは残ります。[削除されるもの](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#uninstall)

## 安全のための設計

- **テレメトリーなし。** 利用状況の分析、クラッシュレポート、トラッキングは一切ありません
- **ログイン情報には触れません。** ランチャーは読み取りも、コピーも、保存もしません
- **通信は最小限。** ランチャー自身の通信は新しいバージョンの確認だけで、多くても3時間に1回です。使用制限は、Claude Codeを通じてAnthropicに問い合わせます。どちらもオフにできます
- **セッションはパソコンの中に。** ログにプロンプトやセッション名が残ることはありません
- **検証できるリリース。** 公開コードからGitHub Actionsでビルドし、チェックサムと署名付きのビルド記録を付けています

[読み取り、書き込み、送信するすべての内容](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#safe-by-design)はガイドに載せています。

## ヘルプ

Ctrl+Oを押して**Report a bug or ask for a feature**を選んでください。必要な情報が入力済みのGitHubフォームが開きます。コードを変更する場合は[CONTRIBUTING.md](https://github.com/BaranDev/claude-code-launcher/blob/main/CONTRIBUTING.md)をご覧ください。セキュリティの問題は[SECURITY.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SECURITY.md)の手順で報告してください。

## ライセンス

[クレジット表示を条件とするMITライセンス](https://github.com/BaranDev/claude-code-launcher/blob/main/LICENSE)です。自由に使用、変更、共有できます。条件は1つだけで、アプリ内のbarandevのクレジットを見える状態のまま残すことです。作者は[Barandev](https://github.com/BaranDev)です。

ClaudeとClaude Codeは、Anthropicの商標です。

ピクセル風のGitHubマークは、GitHub自身のfaviconをもとにしています。GitHubおよびGitHubロゴは、GitHub, Inc.の商標です。

<p>
<a href="https://questlog.cc">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://questlog.cc/decorations/forest-footer?time=night">
  <img src="https://questlog.cc/decorations/forest-footer" width="100%" alt="夕暮れの森で眠るキツネとネコのピクセルアート">
</picture>
</a>
</p>

<sub><a href="https://questlog.cc">ピクセルアートのバナーはQuestlogのものです。こちらも私が作りました！</a></sub>
