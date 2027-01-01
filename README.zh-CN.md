<img src="https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/logo.webp" width="96" alt="Claude Launcher 的标志，一个眨眼小猫形状的对话气泡">

# claude-code-launcher

[![CI](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml) [![npm](https://img.shields.io/npm/v/@barandev/claude-launcher)](https://www.npmjs.com/package/@barandev/claude-launcher) [![license](https://img.shields.io/badge/license-MIT%20%2B%20Attribution-blue)](https://github.com/BaranDev/claude-code-launcher/blob/main/LICENSE) [![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/BaranDev/claude-code-launcher/badge)](https://scorecard.dev/viewer/?uri=github.com/BaranDev/claude-code-launcher)

<p align="center"><a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.md">English</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.tr.md">Türkçe</a> · <b>简体中文</b> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.ja.md">日本語</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.ko.md">한국어</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.es.md">Español</a></p>

<p align="center"><a href="#功能">功能</a> · <a href="#主题">主题</a> · <a href="#安装">安装</a> · <a href="#安全设计">安全设计</a> · <a href="#帮助">帮助</a> · <a href="#许可证">许可证</a></p>

**几秒找回任意一个 Claude Code 会话，在正确的目录里接着干。**

这是一个非官方的社区工具，与 Anthropic 无隶属关系，也未获得 Anthropic 认可。

超过 30 天没用的会话，[Claude Code](https://docs.anthropic.com/en/docs/claude-code) 会直接删掉，而且不通知你。剩下的会话散落在你用过的各个目录里。这个启动器把所有项目的所有会话放进一个列表。选中哪个，就在它自己的目录里打开。会话快被删除时，它会提前提醒你。

```bash
npm i -g @barandev/claude-launcher
ccl
```

<sub>只想先试试？`npx @barandev/claude-launcher`</sub>

<video src="https://github.com/user-attachments/assets/67bc397b-bcb6-46b7-9049-2a243382e384" controls>
  <a href="https://github.com/BaranDev/claude-code-launcher"><img src="https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/preview.png" alt="所有项目的 Claude 会话都在一个列表里"></a>
</video>

第一次用？[看看教程视频](https://github.com/BaranDev/claude-code-launcher/blob/main/TUTORIAL.md)，一分钟学会基本用法，每个功能还有一段短片。应用和文档目前只有英文版。

## 功能

- **所有会话，一个列表。** 按名称或你输入过的内容搜索。常用的加星标，其余的分组
- **会话不会丢。** 哪些会话快要被 Claude Code 删掉，一眼就能看到，按一个键就能全部留下。已删除的会话在 30 天内可以恢复
- **一个窗口开多个会话。** 放在标签页里或左右并排，它们都会继续运行。哪个需要你处理，会弹窗提醒
- **一键重开同一批会话。** 给当前打开的标签页起个名字存下来，按 Enter 就按原来的顺序全部打开
- **撤销。** 为某个目录开启后，可以把文件退回到任意一条消息之前的状态。Shell 命令改过的文件也能退回
- **额度显示在顶部。** 随时查看 5 小时和 7 天的额度，以及重置时间
- **迁移到另一台电脑。** 会话、Skills 和设置打包成一个文件，登录信息不会放进去
- **工作和个人账号分开。** 每个账号有自己的登录信息和设置，会话在所有账号中都能看到
- **每个会话都有像素画背景。** 内置五款主题，也可以自己做

所有功能、按键、命令和设置的说明都在 [GUIDE.md](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md) 里。

## 主题

按 Ctrl+O 可以切换主题，也可以在那里自己做一款。还可以简单聊几句，让 Claude 帮你做。具体做法见 [SKINS.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SKINS.md)。

| Synthwave | Voyage |
| --- | --- |
| ![Synthwave 主题](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/synthwave-picker.webp) | ![Voyage 主题](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/voyage-picker.webp) |
| 暗色城市上空的霓虹落日，默认主题 | 藏青与金色的夜海 |

| Bubblegum Light | Bubblegum Dark |
| --- | --- |
| ![Bubblegum Light 主题](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/bubblegum-picker.webp) | ![Bubblegum Dark 主题](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/bubblegum-dark-picker.webp) |
| 白天的糖果王国，粉嫩又欢快 | 夜里的同一个王国，柔和不刺眼 |

| Medieval |
| --- |
| ![Medieval 主题](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/medieval-picker.webp) |
| 黄昏时分的城堡、骑士和一条龙 |

## 安装

<p>
<a href="https://questlog.cc">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://questlog.cc/decorations/raven-moon?title=Claude%20Launcher&amp;code=npm%20i%20-g%20%40barandev%2Fclaude-launcher&amp;time=night">
  <img src="https://questlog.cc/decorations/raven-moon?title=Claude%20Launcher&amp;code=npm%20i%20-g%20%40barandev%2Fclaude-launcher" width="100%" alt="像素画，一只叼着信的渡鸦站在大月亮前">
</picture>
</a>
</p>

想长期使用，就用 npm 安装。短命令 `ccl` 和完整命令 `claude-launcher` 都会装好。

```bash
npm i -g @barandev/claude-launcher
ccl
```

没有 Node.js？用你手头已有的包管理器就行。

| 包管理器 | 适用系统 | 命令 |
| --- | --- | --- |
| Homebrew | macOS、Linux | `brew install barandev/tap/claude-code-launcher` |
| Scoop | Windows | 先运行 `scoop bucket add barandev https://github.com/BaranDev/homebrew-tap`，再运行 `scoop install barandev/claude-code-launcher` |
| Chocolatey | Windows，需要管理员权限 | `choco install claude-code-launcher` |
| Cargo | 装了 Rust 的任意系统 | `cargo install claude-code-launcher` |
| winget | Windows | 即将支持 |

这些方式装好的是 `claude-launcher`，可以在欢迎界面里添加 `ccl`。两个命令效果相同。

也可以用一行命令安装。脚本会下载发布的二进制文件，校验 SHA256 后再安装。

```powershell
irm https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.ps1 | iex
```

```bash
curl -fsSL https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.sh | sh
```

支持 Windows x64、Linux x64、macOS arm64 和 macOS x64，需要 Claude Code 2.1.335 或更高版本。在支持真彩色的终端里显示效果最好，比如 Windows Terminal、kitty、WezTerm、iTerm2 或 GNOME Terminal。[更多安装说明](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#install)

### 更新

`ccl update` 会按你当初的安装方式装上最新版。如果是用包管理器或 `cargo install` 装的，它会给出需要运行的命令。[更多更新说明](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#update)

### 卸载

先运行 `ccl uninstall`，再按当初的安装方式删除软件包，比如 `npm rm -g @barandev/claude-launcher`。你的会话会保留。[卸载会删除哪些内容](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#uninstall)

## 安全设计

- **没有遥测。** 不做使用统计，不发崩溃报告，不做任何跟踪
- **绝不碰你的登录信息。** 启动器不读取、不复制、也不保存它
- **很少联网。** 它自己只检查有没有新版本，最多每 3 小时一次。额度则通过 Claude Code 向 Anthropic 查询。这两项都可以关掉
- **会话留在你的电脑上。** 日志里从不记录提示词和会话标题
- **发布版本可查验。** 由 GitHub Actions 从公开代码构建，附带校验和与签名的构建记录

它读取、写入和发送的[全部内容](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#safe-by-design)都列在指南里。

## 帮助

按 Ctrl+O，选择 **Report a bug or ask for a feature**。它会打开一个 GitHub 表单，相关信息已经替你填好。想改代码，请看 [CONTRIBUTING.md](https://github.com/BaranDev/claude-code-launcher/blob/main/CONTRIBUTING.md)。安全问题请按 [SECURITY.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SECURITY.md) 里的说明报告。

## 许可证

[附带署名要求的 MIT 许可证](https://github.com/BaranDev/claude-code-launcher/blob/main/LICENSE)。可以自由使用、修改和分享，只有一条要求，应用里的 barandev 署名必须保持可见。作者是 [Barandev](https://github.com/BaranDev)。

Claude 和 Claude Code 是 Anthropic 的商标。

像素风的 GitHub 图标来自 GitHub 自己的 favicon。GitHub 和 GitHub 标志是 GitHub, Inc. 的商标。

<p>
<a href="https://questlog.cc">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://questlog.cc/decorations/forest-footer?time=night">
  <img src="https://questlog.cc/decorations/forest-footer" width="100%" alt="像素画，黄昏的森林里有一只睡着的狐狸和一只猫">
</picture>
</a>
</p>

<sub><a href="https://questlog.cc">像素画横幅来自 Questlog，也是我做的！</a></sub>
