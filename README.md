<div align="center">

<img src="starT.png" alt="StarT logo" width="128" height="128" />

# StarT

**Ultra-Fast, Lightweight Native Linux Terminal Client for Windows 10 & 11**

*Written in pure Rust + Native Win32 API — Single ~3 MB `.exe`, Zero External DLL Dependencies, 69 MB/s VT100/UTF-8 Throughput*

[![Latest Release](https://img.shields.io/github/v/release/starcrislab-alt/starT?label=Release&color=brightgreen)](https://github.com/starcrislab-alt/starT/releases/latest)
[![Language](https://img.shields.io/badge/Language-Rust-orange?logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011-0078D6?logo=windows)](https://www.microsoft.com/windows)
[![Protocols](https://img.shields.io/badge/Protocols-SSH2%20%7C%20Telnet-22C55E)](#features)
[![UI Languages](https://img.shields.io/badge/UI-KO%20%7C%20EN%20%7C%20JA%20%7C%20ZH-60A5FA)](#multi-language-ui)
[![Size](https://img.shields.io/badge/Binary-~3.05%20MB%20Single%20EXE-blue)](#performance)
[![License](https://img.shields.io/badge/License-MIT-yellow)](LICENSE)

<br />

**English** | [한국어](README.ko.md)

<br />

[![Download Latest starT.exe](https://img.shields.io/badge/Download_Latest-starT.exe_%28Windows_x64%29-2563EB?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/starcrislab-alt/starT/releases/latest/download/starT.exe)

**[Download Latest Build (`starT.exe`)](https://github.com/starcrislab-alt/starT/releases/latest/download/starT.exe)** · **[View All Releases](https://github.com/starcrislab-alt/starT/releases/latest)**

</div>

---

## Download

Download the standalone `starT.exe` binary and run it immediately — no installer required.

| Item | Details |
| --- | --- |
| **Latest Build** | **[Direct Download `starT.exe` (Latest Release)](https://github.com/starcrislab-alt/starT/releases/latest/download/starT.exe)** |
| **Releases Page** | [GitHub Releases (`v0.1.0`)](https://github.com/starcrislab-alt/starT/releases/latest) |
| **Supported OS** | Windows 10 / 11 (64-bit, `x86_64`) |
| **Distribution / Size** | Single portable executable (`~3.05 MB` / `3,195,392 bytes`) |
| **Runtime Requirements** | None (no extra DLLs, WebView2, .NET, or VC++ Redistributable required) |
| **SHA-256 (`v0.1.0`)** | `6f2e7ebdb9ca03df0b80bab15c594e59faabe31652ba02962994b6e186485ff1` |

> **Notes**
> - **Instant Launch**: Place `starT.exe` in any folder and double-click to launch. (To enable portable mode, place a `sessions.json` file alongside the executable.)
> - **Verify Checksum (PowerShell)**: `Get-FileHash .\starT.exe -Algorithm SHA256`
> - **Windows SmartScreen**: If Windows shows a warning on first run, see [`More info` → `Run anyway`](#security--windows-smartscreen-note).

---

## Overview

**StarT** is a standalone, multi-tab Linux terminal client for Windows 10 & 11 built with pure Rust and the native Win32 API.  
With **no Electron, no WebView2, no GTK, and no external DLLs**, it launches instantaneously from a **single ~3.05 MB `.exe`** and provides native SSH2 and Telnet connectivity out of the box.

---

## Features

### Protocols (`SSH2` & `Telnet`)
- **SSH2 (`russh` + `ring`)**
  - Password authentication with automatic PAM `keyboard-interactive` fallback
  - Private key authentication: **PEM (RSA / Ed25519 / ECDSA / PKCS#8), OpenSSH, PuTTY `.ppk`** with passphrase support
  - Prefers modern OpenSSH algorithms (`rsa-sha2-256` / `rsa-sha2-512`) with automatic fallback to legacy `ssh-rsa` servers
  - `xterm-256color` PTY allocation, real-time window resize sync (`window_change`), 4 MB receive window & TCP `nodelay`
- **Telnet (`RFC 854 / 1073 / 1091`)**
  - `IAC` option negotiation (`ECHO`, `SGA`, `TTYPE`, `NAWS`) and automatic terminal size synchronization
  - 64 KB receive buffer with a fast-path passthrough for plain data without control bytes
- **Terminal Keepalive**
  - Per-session Keepalive ON/OFF toggle and configurable interval (`5–3600s`, default `30s`)
  - Supports both SSH (`keepalive@openssh.com`) and Telnet (`IAC NOP`) to prevent firewall/NAT idle disconnects

### Terminal Emulation & Rendering
- **VT100 / VT220 / xterm-256color / 24-bit TrueColor** powered by the `vte` state machine
- Primary and alternate screen buffers (full compatibility with `vim`, `nano`, `htop`, `tmux`, `less`, `mc`)
- **Korean / CJK wide-character width (`unicode-width`)** and **Windows IME composition window cursor tracking**
- **High-Speed Incremental Win32 GDI Renderer**
  - Double buffering + per-row dirty tracking + partial `BitBlt`
  - Uses stock `DC_BRUSH` / `DC_PEN` objects (zero GDI handle allocations per frame)
  - 0 ms immediate echo when idle, 120 FPS (`8 ms`) coalescing under heavy output

### Productivity & Customization
- **Multi-Tab & Session Profile Manager**: Connect to multiple servers simultaneously; save, duplicate, and delete sessions; encrypt saved passwords per Windows user account via Windows DPAPI (`CryptProtectData`)
- **Font & Size Customization**: Automatic discovery of installed monospace/system fonts, `7–36pt` sizing, live preview, and `Ctrl + +/-/Wheel` zoom
- **Session Output Logging**: Save readable `.log` files with ANSI control sequences automatically stripped (auto/manual toggle, 64 KB buffering)
- **Portable Mode**: Runs in portable mode if `sessions.json` exists next to `starT.exe`; otherwise stores settings in `%APPDATA%\starT\sessions.json`

### Multi-Language UI
- **4 Built-In Languages**: Korean (`KR`), English (`EN`), Japanese (`JP`), Simplified Chinese (`CN`)
- Automatic Windows OS locale detection (`GetUserDefaultUILanguage`) + instant switching via the top `[KR/EN/JP/CN]` button or `Shift + Right-Click` menu

---

## Performance

Measured on a release build (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`):

| Metric | Result |
| --- | --- |
| **Terminal Throughput** (ANSI Color + Korean UTF-8 + 5,000-line Scrollback) | **69.0 MB/s** (`10,000 lines / 1.07 MB` in `14.78 ms`, ~676k lines/sec) |
| **Binary Size** (`starT.exe`, 128×128 Multi-Res Icon + Manifest + VersionInfo) | **~3.05 MB** (`3,195,392 bytes`) |
| **External Runtime Dependencies** | **None** (Windows system DLLs only) |
| **Idle CPU Usage** | **~0%** (Event-driven `PostMessageW` wakeups, no polling) |

---

## Quick Start & CLI Usage

### GUI Launch
Launch `starT.exe` to open the Session Manager & Quick Connect dialog. Double-click a saved session or enter host details to connect immediately.

### CLI Quick Connect
Pass connection arguments from a terminal or Windows shortcut to connect directly:

```powershell
# SSH connection (password / key file)
starT.exe ssh://root@192.168.1.10:22
starT.exe ssh://user@192.168.1.10:22 -i C:\keys\id_ed25519 -k 30
starT.exe -i C:\keys\id_ed25519 user@192.168.1.10

# Telnet connection (60s keepalive)
starT.exe telnet://192.168.1.10:23 -k 60

# Disable keepalive
starT.exe ssh://user@192.168.1.10 -k 0
```

| CLI Flag | Description |
| --- | --- |
| `-i`, `--key`, `--identity <path>` | Path to SSH private key file (`.pem`, OpenSSH, `.ppk`) |
| `-p`, `--port <port>` | Target connection port |
| `-k`, `--keepalive <seconds>` | Keepalive interval in seconds (`0` to disable) |

---

## Keyboard Shortcuts & Mouse

| Shortcut | Action |
| --- | --- |
| `Ctrl + N` / `Ctrl + T` | Open New Connection / Session Manager dialog |
| `Ctrl + W` / Middle-click tab | Close current tab |
| `Ctrl + Tab` / `Ctrl + Shift + Tab` | Switch to next / previous tab |
| `Ctrl + 1` – `9` | Jump to tab by index |
| `Ctrl + Shift + R` | Reconnect current tab |
| `Ctrl + Shift + C` / `Ctrl + Insert` | Copy selection (`Ctrl + C` copies when text is selected, otherwise sends `SIGINT`) |
| `Ctrl + Shift + V` / `Shift + Insert` | Paste from clipboard (supports Bracketed Paste) |
| `Right-Click` | Copy if text is selected, otherwise paste (PuTTY style) |
| `Shift + Right-Click` | Context menu (Copy, Paste, Log, Clear Screen, Font, Language) |
| `Ctrl + Shift + L` | Start / stop session output log recording |
| `Ctrl + Shift + K` | Clear screen and scrollback buffer |
| `Ctrl + +` / `-` / `0` (or `Ctrl + Wheel`) | Zoom font size in / out / reset to default |
| `Shift + PageUp` / `PageDown` | Scroll up / down through scrollback buffer |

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
- **Rust 1.89+** (`x86_64-pc-windows-gnu` + MinGW-w64 GCC/windres, or `x86_64-pc-windows-msvc` + VS Build Tools)

### Build & Test (MinGW / MSYS2)

```powershell
# Add MinGW GCC/windres and Cargo to PATH if not already set
$env:PATH = "C:\msys64\mingw64\bin;$env:USERPROFILE\.cargo\bin;$env:PATH"

# Run unit, integration, and throughput tests
cargo test --release -- --nocapture

# Build optimized single-file release executable
cargo build --release
```

After building, the release binary is located at `target\release\starT.exe`.

---

## Security & Windows SmartScreen Note

- **Password Storage**: When saving a password in a session profile, StarT never stores it in plaintext — it encrypts it using Windows **DPAPI (`CryptProtectData`)** scoped exclusively to the current Windows user account.
- **Windows SmartScreen Notice**: Unsigned open-source or self-built executables may trigger a *"Windows protected your PC"* SmartScreen prompt on first launch in Windows 11. If you built from source or downloaded from the official releases page, click **`More info` → `Run anyway`** to proceed. For public enterprise distribution, Authenticode code signing (`signtool`) is recommended.

---

## License

This project is licensed under the **MIT License** — see the [LICENSE](LICENSE) file for details.
