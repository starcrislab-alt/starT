<div align="center">

<img src="starT.png" alt="StarT logo" width="128" height="128" />

# StarT

**Windows 10 & 11용 초고속·초경량 네이티브 Linux 터미널 클라이언트**

*순수 Rust + 네이티브 Win32 API로 개발 — 단일 ~3 MB `.exe`, 외부 DLL 의존성 없음, 69 MB/s VT100/UTF-8 처리량*

[![Latest Release](https://img.shields.io/github/v/release/starcrislab-alt/starT?label=Release&color=brightgreen)](https://github.com/starcrislab-alt/starT/releases/latest)
[![Language](https://img.shields.io/badge/Language-Rust-orange?logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011-0078D6?logo=windows)](https://www.microsoft.com/windows)
[![Protocols](https://img.shields.io/badge/Protocols-SSH2%20%7C%20Telnet-22C55E)](#features)
[![UI Languages](https://img.shields.io/badge/UI-KO%20%7C%20EN%20%7C%20JA%20%7C%20ZH-60A5FA)](#multi-language-ui)
[![Size](https://img.shields.io/badge/Binary-~3.05%20MB%20Single%20EXE-blue)](#performance)
[![License](https://img.shields.io/badge/License-MIT-yellow)](LICENSE)

<br />

[English](README.md) | **한국어**

<br />

[![Download Latest starT.exe](https://img.shields.io/badge/Download_Latest-starT.exe_%28Windows_x64%29-2563EB?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/starcrislab-alt/starT/releases/latest/download/starT.exe)

**[최신 빌드 바로 다운로드 (`starT.exe`)](https://github.com/starcrislab-alt/starT/releases/latest/download/starT.exe)** · **[전체 릴리즈 보기 (Releases)](https://github.com/starcrislab-alt/starT/releases/latest)**

</div>

---

## Download

별도 설치 과정 없이 단일 실행 파일(`starT.exe`)을 다운로드하여 바로 실행할 수 있습니다.

| 항목 | 내용 |
| --- | --- |
| **최신 빌드 다운로드** | **[`starT.exe` 직접 다운로드 (Latest Release)](https://github.com/starcrislab-alt/starT/releases/latest/download/starT.exe)** |
| **릴리즈 페이지** | [GitHub Releases (`v0.1.0`)](https://github.com/starcrislab-alt/starT/releases/latest) |
| **지원 환경** | Windows 10 / 11 (64-bit, `x86_64`) |
| **배포 형태 / 크기** | 단일 포터블 실행 파일 (`~3.05 MB` / `3,195,392 bytes`) |
| **필수 런타임** | 없음 (추가 DLL, WebView2, .NET, VC++ 재배포 패키지 불필요) |
| **SHA-256 (`v0.1.0`)** | `6f2e7ebdb9ca03df0b80bab15c594e59faabe31652ba02962994b6e186485ff1` |

> **사용 안내**
> - **즉시 실행**: 다운로드한 `starT.exe`를 원하는 폴더에 두고 더블클릭하면 바로 실행됩니다. (포터블 모드는 실행 파일과 같은 폴더에 `sessions.json`을 생성해 사용)
> - **무결성 확인 (PowerShell)**: `Get-FileHash .\starT.exe -Algorithm SHA256`
> - **Windows SmartScreen**: 최초 실행 시 경고가 표시되면 [`추가 정보` → `실행`](#security--windows-smartscreen-note)을 선택해 실행할 수 있습니다.

---

## Overview

**StarT**는 Windows 10/11 환경에서 **가볍고 빠른 Linux 원격 접속**을 위해 Rust와 순수 Win32 API로 개발된 독립 실행형 멀티 탭 터미널 클라이언트입니다.  
Electron, WebView2, GTK 같은 무거운 런타임 없이 **단일 `.exe` 파일(~3.05 MB)** 만으로 즉시 실행되며, SSH2와 Telnet 접속을 기본 지원합니다.

---

## Features

### Protocols (`SSH2` & `Telnet`)
- **SSH2 (`russh` + `ring`)**
  - 비밀번호 인증 및 PAM `keyboard-interactive` 자동 폴백
  - 개인키 파일 인증: **PEM (RSA / Ed25519 / ECDSA / PKCS#8), OpenSSH, PuTTY `.ppk`** 및 암호문(Passphrase) 지원
  - 최신 OpenSSH(`rsa-sha2-256` / `rsa-sha2-512`) 우선 협상 및 구형 서버(`ssh-rsa`) 자동 폴백
  - `xterm-256color` PTY 할당, 실시간 창 크기 동기화(`window_change`), 4 MB 수신 윈도우 & TCP `nodelay`
- **Telnet (`RFC 854 / 1073 / 1091`)**
  - `IAC` 옵션 협상(`ECHO`, `SGA`, `TTYPE`, `NAWS`) 및 창 크기 자동 반영
  - 64 KB 수신 버퍼 + 제어 문자 미포함 데이터 고속 직통 경로
- **터미널 유지신호 (Keepalive)**
  - 세션별 Keepalive ON/OFF 및 전송 주기(`5~3600초`, 기본 `30초`) 설정
  - SSH(`keepalive@openssh.com`) 및 Telnet(`IAC NOP`) 모두 지원하여 방화벽/NAT 유휴 연결 끊김 방지

### Terminal Emulation & Rendering
- **VT100 / VT220 / xterm-256color / 24-bit TrueColor** (`vte` 상태 머신)
- 기본 / 대체 화면 버퍼 지원 (`vim`, `nano`, `htop`, `tmux`, `less`, `mc` 완벽 호환)
- **한글 / CJK 전각 문자 폭(`unicode-width`)** 및 **Windows IME 조합창 커서 위치 추적**
- **고속 Win32 GDI 증분 렌더링**
  - 더블 버퍼링 + 행 단위 Dirty 추적 + 부분 `BitBlt`
  - `DC_BRUSH` / `DC_PEN` 스톡 객체 활용(프레임당 GDI 핸들 할당 0회)
  - 유휴 시 0ms 즉시 에코, 대량 출력 시 120 FPS(`8ms`) 코얼레싱

### Productivity & Customization
- **멀티 탭 & 세션 프로필 관리**: 여러 서버 동시 접속, 세션 저장/복제/삭제, Windows DPAPI(`CryptProtectData`) 기반 사용자별 비밀번호 암호화 저장
- **글꼴 및 크기 설정**: PC에 설치된 고정폭/시스템 글꼴 자동 탐색, `7~36pt` 크기 조절, 실시간 미리보기 및 `Ctrl + +/-/휠` 줌
- **세션 출력 로그 기록**: ANSI 제어 시퀀스를 자동 제거한 읽기 쉬운 `.log` 파일 저장 (자동/수동 토글, 64 KB 버퍼링)
- **포터블 모드 지원**: 실행 파일 옆에 `sessions.json`이 존재하면 포터블 모드로 동작, 기본값은 `%APPDATA%\starT\sessions.json`

### Multi-Language UI
- **4개 언어 기본 내장**: 한국어 (`KR`), English (`EN`), 日本語 (`JP`), 中文简体 (`CN`)
- Windows OS 언어 자동 감지(`GetUserDefaultUILanguage`) + 상단 `[KR/EN/JP/CN]` 버튼 또는 `Shift + 우클릭` 메뉴에서 즉시 전환

---

## Performance

릴리즈 빌드(`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`) 기준 실측치입니다.

| Metric | Result |
| --- | --- |
| **Terminal Throughput** (ANSI Color + Korean UTF-8 + 5,000-line Scrollback) | **69.0 MB/s** (`10,000 lines / 1.07 MB` in `14.78 ms`, ~676k lines/sec) |
| **Binary Size** (`starT.exe`, 128×128 Multi-Res Icon + Manifest + VersionInfo) | **~3.05 MB** (`3,195,392 bytes`) |
| **External Runtime Dependencies** | **None** (Windows system DLLs only) |
| **Idle CPU Usage** | **~0%** (Event-driven `PostMessageW` wakeups, no polling) |

---

## Quick Start & CLI Usage

### GUI 실행
`starT.exe`를 실행하면 세션 관리 및 새 접속 창이 열립니다. 저장된 세션을 더블클릭하거나 호스트 정보를 입력해 바로 접속할 수 있습니다.

### CLI 빠른 접속
터미널이나 바로가기에서 인자를 전달해 즉시 접속할 수 있습니다.

```powershell
# SSH 접속 (비밀번호 / 키파일)
starT.exe ssh://root@192.168.1.10:22
starT.exe ssh://user@192.168.1.10:22 -i C:\keys\id_ed25519 -k 30
starT.exe -i C:\keys\id_ed25519 user@192.168.1.10

# Telnet 접속 (유지신호 60초)
starT.exe telnet://192.168.1.10:23 -k 60

# 유지신호 비활성화
starT.exe ssh://user@192.168.1.10 -k 0
```

| CLI Flag | Description |
| --- | --- |
| `-i`, `--key`, `--identity <path>` | SSH 개인키 파일 경로 지정 (`.pem`, OpenSSH, `.ppk`) |
| `-p`, `--port <port>` | 접속 포트 지정 |
| `-k`, `--keepalive <seconds>` | 유지신호 전송 주기(초), `0` 입력 시 비활성화 |

---

## Keyboard Shortcuts & Mouse

| Shortcut | Action |
| --- | --- |
| `Ctrl + N` / `Ctrl + T` | 새 접속 / 세션 관리 창 열기 |
| `Ctrl + W` / 탭 휠 클릭 | 현재 탭 닫기 |
| `Ctrl + Tab` / `Ctrl + Shift + Tab` | 다음 / 이전 탭 전환 |
| `Ctrl + 1` ~ `9` | 해당 번호 탭으로 이동 |
| `Ctrl + Shift + R` | 현재 탭 재접속 |
| `Ctrl + Shift + C` / `Ctrl + Insert` | 선택 영역 복사 (`Ctrl + C`는 선택 시 복사, 미선택 시 `SIGINT`) |
| `Ctrl + Shift + V` / `Shift + Insert` | 클립보드 붙여넣기 (Bracketed Paste 지원) |
| `우클릭` | 선택 영역이 있으면 복사, 없으면 붙여넣기 (PuTTY 스타일) |
| `Shift + 우클릭` | 컨텍스트 메뉴 (복사, 붙여넣기, 로그, 화면 지우기, 글꼴, 언어) |
| `Ctrl + Shift + L` | 세션 출력 로그 파일 기록 시작 / 중지 |
| `Ctrl + Shift + K` | 화면 및 스크롤백 버퍼 지우기 |
| `Ctrl + +` / `-` / `0` (또는 `Ctrl + 휠`) | 글꼴 크기 확대 / 축소 / 기본값 복원 |
| `Shift + PageUp` / `PageDown` | 스크롤백 페이지 이동 |

---

## Project Structure

```text
starT/
├── Cargo.toml                  # Crate dependencies & release profile (opt-level=3, fat LTO)
├── build.rs                    # Embeds app.rc (icon, manifest, PE VERSIONINFO) via windres
├── app.rc                      # Win32 resource script (128x128 ICO, manifest, version info)
├── app.manifest                # ComCtl32 v6 visual styles, PerMonitorV2 DPI, asInvoker
├── app.ico                     # Multi-resolution 32-bit DIB icon (16~128px)
├── starT.png                   # README logo image (240x240 PNG)
├── assets/
│   └── starT_icon.png          # Source transparent PNG logo
└── src/
    ├── main.rs                 # Entry point & CLI argument parser
    ├── i18n.rs                 # Static zero-overhead localization (KO / EN / JA / ZH)
    ├── session.rs              # SessionProfile, AppConfig JSON & Windows DPAPI encryption
    ├── logger.rs               # Buffered ANSI-stripping session file logger
    ├── terminal.rs             # VT100/xterm-256color engine, scroll recycling & dirty tracking
    ├── protocol/
    │   ├── mod.rs              # Single-thread Tokio runtime & coalesced Win32 event bridge
    │   ├── ssh.rs              # Pure-Rust SSH2 client (russh + ring)
    │   └── telnet.rs           # RFC 854/1073/1091 Telnet client + NOP keepalive
    └── ui/
        ├── mod.rs              # Main Win32 window, tab bar, incremental GDI renderer & IME
        ├── connect_dialog.rs   # Native Win32 Session Manager & Connect dialog
        ├── font_dialog.rs      # Native Win32 Font & Size picker with live preview
        ├── tab.rs              # Per-tab terminal, selection & connection state
        ├── theme.rs            # Dark theme & xterm 256-color palette
        └── win32_util.rs       # UTF-16, Clipboard, File Dialog & Icon helpers
```

---

## Build from Source

### Prerequisites
- **Windows 10 / 11 (x64)**
- **Rust 1.89+** (`x86_64-pc-windows-gnu` + MinGW-w64 GCC/windres, 또는 `x86_64-pc-windows-msvc` + VS Build Tools)

### Build & Test (MinGW / MSYS2)

```powershell
# Add MinGW GCC/windres and Cargo to PATH if not already set
$env:PATH = "C:\msys64\mingw64\bin;$env:USERPROFILE\.cargo\bin;$env:PATH"

# Run unit, integration, and throughput tests
cargo test --release -- --nocapture

# Build optimized single-file release executable
cargo build --release
```

빌드 완료 후 `target\release\starT.exe`가 생성됩니다.

---

## Security & Windows SmartScreen Note

- **비밀번호 저장**: 세션 프로필에서 비밀번호 저장을 선택한 경우 평문으로 저장하지 않고 Windows **DPAPI (`CryptProtectData`)** 로 현재 Windows 사용자 계정 전용 암호화를 적용합니다.
- **Windows SmartScreen 경고 안내**: 코드 서명 인증서가 없는 오픈소스/자체 빌드 실행 파일은 Windows 11 최초 실행 시 *"Windows의 PC 보호"* 경고가 표시될 수 있습니다. 직접 소스에서 빌드하거나 신뢰할 수 있는 릴리즈인 경우 **`추가 정보` → `실행`** 으로 실행할 수 있으며, 정식 배포 시에는 Authenticode 코드 서명(`signtool`)을 권장합니다.

---

## License

This project is licensed under the **MIT License** — see the [LICENSE](LICENSE) file for details.
