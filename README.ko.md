<img src="https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/logo.webp" width="96" alt="윙크하는 고양이 모양의 말풍선, Claude Launcher 로고">

# claude-code-launcher

[![CI](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml) [![npm](https://img.shields.io/npm/v/@barandev/claude-launcher)](https://www.npmjs.com/package/@barandev/claude-launcher) [![license](https://img.shields.io/badge/license-MIT%20%2B%20Attribution-blue)](https://github.com/BaranDev/claude-code-launcher/blob/main/LICENSE) [![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/BaranDev/claude-code-launcher/badge)](https://scorecard.dev/viewer/?uri=github.com/BaranDev/claude-code-launcher)

<p align="center"><a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.md">English</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.tr.md">Türkçe</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.zh-CN.md">简体中文</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.ja.md">日本語</a> · <b>한국어</b> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.es.md">Español</a></p>

<p align="center"><a href="#주요-기능">주요 기능</a> · <a href="#테마">테마</a> · <a href="#설치">설치</a> · <a href="#안전한-설계">안전한 설계</a> · <a href="#도움말">도움말</a> · <a href="#라이선스">라이선스</a></p>

**어떤 Claude Code 대화든 몇 초 만에, 원래 폴더에서 이어 가세요.**

Anthropic과 제휴 관계가 없고 Anthropic의 보증도 받지 않은 비공식 커뮤니티 도구입니다.

[Claude Code](https://docs.anthropic.com/en/docs/claude-code)는 30일 동안 쓰지 않은 대화를 알림 없이 삭제합니다. 남은 대화도 지금까지 작업한 폴더마다 흩어져 있습니다. 이 런처는 모든 프로젝트의 대화를 한 목록에 모읍니다. 대화를 고르면 원래 폴더에서 열고, 삭제되기 전에 미리 알려 줍니다.

```bash
npm i -g @barandev/claude-launcher
ccl
```

<sub>먼저 써 보기만 하려면 `npx @barandev/claude-launcher`</sub>

<video src="https://github.com/user-attachments/assets/67bc397b-bcb6-46b7-9049-2a243382e384" controls>
  <a href="https://github.com/BaranDev/claude-code-launcher"><img src="https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/preview.png" alt="모든 프로젝트의 Claude 대화를 모은 하나의 목록"></a>
</video>

처음이신가요? [튜토리얼 영상](https://github.com/BaranDev/claude-code-launcher/blob/main/TUTORIAL.md)을 보세요. 기본은 1분이면 되고, 기능마다 짧은 영상도 있습니다. 앱과 가이드는 아직 영어로만 제공합니다.

## 주요 기능

- **모든 대화를 한 목록에.** 이름이나 직접 입력한 내용으로 검색하고, 필요한 대화에는 별표를 달고, 나머지는 그룹으로 묶습니다
- **대화를 잃지 않게.** Claude Code가 곧 삭제할 대화를 확인하고 키 하나로 모두 보관합니다. 삭제한 대화는 30일 안에 되살릴 수 있습니다
- **창 하나에 여러 대화.** 대화는 탭이나 분할 화면에서 계속 작업하고, 확인이 필요한 대화가 생기면 팝업으로 알려 줍니다
- **키 하나로 같은 대화 다시 열기.** 열어 둔 탭을 이름 붙여 저장해 두면 Enter 한 번으로 같은 순서 그대로 다시 열립니다
- **되돌리기.** 폴더에서 켜 두면 원하는 메시지를 보내기 전 상태로 파일을 되돌립니다. 셸 명령으로 바뀐 파일도 되돌립니다
- **사용 한도는 맨 위에.** 5시간 한도와 7일 한도, 초기화 시점을 보여 줍니다
- **다른 컴퓨터로 옮기기.** 대화, 스킬, 설정을 파일 하나에 담습니다. 로그인 정보는 담지 않습니다
- **업무용 계정과 개인 계정.** 계정마다 로그인과 설정이 따로 있고, 대화는 모든 계정에서 보입니다
- **모든 대화 뒤에 픽셀 아트.** 기본 테마 5개가 있고 직접 만들 수도 있습니다

모든 기능, 단축키, 명령, 설정은 [GUIDE.md](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md)에 정리되어 있습니다.

## 테마

Ctrl+O에서 테마를 바꾸거나 직접 만들 수 있습니다. 짧은 대화로 Claude에게 만들어 달라고 해도 됩니다. 방법은 [SKINS.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SKINS.md)를 보세요.

| Synthwave | Voyage |
| --- | --- |
| ![Synthwave 테마](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/synthwave-picker.webp) | ![Voyage 테마](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/voyage-picker.webp) |
| 어두운 도시 위로 지는 네온빛 노을, 기본 테마 | 남색과 금색의 밤바다 |

| Bubblegum Light | Bubblegum Dark |
| --- | --- |
| ![Bubblegum Light 테마](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/bubblegum-picker.webp) | ![Bubblegum Dark 테마](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/bubblegum-dark-picker.webp) |
| 낮의 사탕 왕국, 밝고 경쾌한 파스텔 핑크 | 같은 왕국의 밤, 차분하고 눈이 편한 색 |

| Medieval |
| --- |
| ![Medieval 테마](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/medieval-picker.webp) |
| 해 질 녘의 성과 기사들, 그리고 용 |

## 설치

<p>
<a href="https://questlog.cc">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://questlog.cc/decorations/raven-moon?title=Claude%20Launcher&amp;code=npm%20i%20-g%20%40barandev%2Fclaude-launcher&amp;time=night">
  <img src="https://questlog.cc/decorations/raven-moon?title=Claude%20Launcher&amp;code=npm%20i%20-g%20%40barandev%2Fclaude-launcher" width="100%" alt="큰 달 앞에서 편지를 물고 있는 까마귀 픽셀 아트">
</picture>
</a>
</p>

계속 쓰려면 npm으로 설치하세요. 짧은 `ccl` 명령과 긴 `claude-launcher` 명령이 함께 설치됩니다.

```bash
npm i -g @barandev/claude-launcher
ccl
```

Node.js가 없나요? 이미 쓰는 패키지 관리자로 설치할 수 있습니다.

| 패키지 관리자 | 대상 | 명령 |
| --- | --- | --- |
| Homebrew | macOS, Linux | `brew install barandev/tap/claude-code-launcher` |
| Scoop | Windows | `scoop bucket add barandev https://github.com/BaranDev/homebrew-tap` 실행 후 `scoop install barandev/claude-code-launcher` |
| Chocolatey | Windows, 관리자 권한 | `choco install claude-code-launcher` |
| Cargo | Rust가 있는 모든 시스템 | `cargo install claude-code-launcher` |
| winget | Windows | 지원 예정 |

이렇게 설치하면 `claude-launcher`가 설치되고, 시작 화면에서 `ccl`을 추가할 수 있습니다. 두 이름의 기능은 같습니다.

한 줄 명령으로도 설치할 수 있습니다. 릴리스 바이너리를 내려받고 설치 전에 SHA256 값을 확인합니다.

```powershell
irm https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.ps1 | iex
```

```bash
curl -fsSL https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.sh | sh
```

Windows x64, Linux x64, macOS arm64, macOS x64에서 동작하며 Claude Code 2.1.335 이상이 필요합니다. Windows Terminal, kitty, WezTerm, iTerm2, GNOME Terminal 같은 트루컬러 터미널에서 가장 보기 좋습니다. [설치 자세히 보기](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#install)

### 업데이트

`ccl update`는 처음 설치한 방식 그대로 최신 버전을 설치합니다. 패키지 관리자나 `cargo install`로 설치했다면 실행할 명령을 알려 줍니다. [업데이트 자세히 보기](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#update)

### 제거

먼저 `ccl uninstall`을 실행한 다음, 설치한 방식대로 패키지를 지우세요. npm이라면 `npm rm -g @barandev/claude-launcher`입니다. 대화는 그대로 남습니다. [제거되는 항목](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#uninstall)

## 안전한 설계

- **텔레메트리 없음.** 사용 분석, 오류 보고, 추적이 없습니다
- **로그인 정보는 그대로.** 런처는 로그인 정보를 읽거나 복사하거나 저장하지 않습니다
- **네트워크 사용은 최소한.** 런처가 스스로 하는 일은 새 버전 확인뿐이고, 많아야 3시간에 한 번입니다. 사용 한도는 Claude Code가 Anthropic에 확인합니다. 둘 다 끌 수 있습니다
- **대화는 내 컴퓨터에.** 로그에는 프롬프트나 대화 제목이 남지 않습니다
- **검증할 수 있는 릴리스.** GitHub Actions가 공개된 코드로 빌드하며, 체크섬과 서명된 빌드 기록을 함께 제공합니다

[런처가 읽고 쓰고 보내는 모든 것](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#safe-by-design)은 가이드에 정리되어 있습니다.

## 도움말

Ctrl+O를 누르고 **Report a bug or ask for a feature**를 선택하세요. 세부 정보가 채워진 GitHub 양식이 열립니다. 코드를 고치고 싶다면 [CONTRIBUTING.md](https://github.com/BaranDev/claude-code-launcher/blob/main/CONTRIBUTING.md)를 보세요. 보안 문제는 [SECURITY.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SECURITY.md)에 안내된 방법으로 알려 주세요.

## 라이선스

[출처 표시 조건이 있는 MIT](https://github.com/BaranDev/claude-code-launcher/blob/main/LICENSE) 라이선스입니다. 자유롭게 사용하고 수정하고 공유할 수 있습니다. 조건은 하나입니다. barandev 표시가 앱에 계속 보여야 합니다. 만든 사람은 [Barandev](https://github.com/BaranDev)입니다.

Claude와 Claude Code는 Anthropic의 상표입니다.

픽셀 GitHub 마크는 GitHub의 파비콘에서 가져왔습니다. GitHub와 GitHub 로고는 GitHub, Inc.의 상표입니다.

<p>
<a href="https://questlog.cc">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://questlog.cc/decorations/forest-footer?time=night">
  <img src="https://questlog.cc/decorations/forest-footer" width="100%" alt="해 질 녘 숲에서 잠든 여우와 고양이 픽셀 아트">
</picture>
</a>
</p>

<sub><a href="https://questlog.cc">픽셀 아트 배너는 Questlog에서 가져왔습니다. Questlog도 제가 만들었습니다!</a></sub>
