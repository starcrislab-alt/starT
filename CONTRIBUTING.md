# Contributing to StarT

Thank you for your interest in contributing to **StarT**!  
Both **English** and **한국어** are welcome across Issues, Discussions, and Pull Requests.

---

## Ways to Contribute / 참여 방법

- **Share Feedback & Ideas (의견 및 Q&A):** Visit [GitHub Discussions](https://github.com/starcrislab-alt/starT/discussions) to ask questions, share tips, or discuss new ideas.
- **Report Bugs (버그 제보):** Open an issue using the [Bug Report](https://github.com/starcrislab-alt/starT/issues/new?template=bug_report.yml) template.
- **Request Features (기능 제안):** Open an issue using the [Feature Request](https://github.com/starcrislab-alt/starT/issues/new?template=feature_request.yml) template.
- **Improve Documentation (문서 개선):** Help improve `README.md`, `README.ko.md`, or suggest additions to the [Wiki](https://github.com/starcrislab-alt/starT/wiki).
- **Submit Code (코드 기여):** Fork the repository and submit a Pull Request.

---

## Building from Source / 소스 빌드

**Requirements:**
- Windows 10 / 11 (`x86_64`)
- [Rust toolchain](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`)

```bash
git clone https://github.com/starcrislab-alt/starT.git
cd starT
cargo build --release
```

The compiled single executable will be generated at `target\release\starT.exe`.

---

## Pull Request Guidelines / PR 가이드라인

1. Create a focused branch from `main` (e.g., `fix/ime-cursor` or `feat/sftp-browser`).
2. Keep dependencies minimal — **StarT** aims to remain a lightweight, zero-DLL native Win32 binary.
3. Run `cargo fmt` and verify `cargo build --release` succeeds without warnings.
4. Clearly describe what changed and how it was tested in your PR description.

---

## Code of Conduct

Please review and follow our [Code of Conduct](CODE_OF_CONDUCT.md) in all project interactions.
