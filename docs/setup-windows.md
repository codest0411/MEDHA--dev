# Windows 11 x64 Setup Guide (M.E.D.H.A.)

This guide covers setting up a clean Windows 11 x64 development and build environment for **M.E.D.H.A.** (Multimodal Enhanced Digital Help Assistant).

## Prerequisites

1. **Windows 11 x64** (standard user account; no administrator mode required at runtime).
2. **Visual Studio 2022 / 2026 Build Tools** with:
   - Desktop development with C++ (`cl.exe`, MSVC v143/v145+)
   - Windows 10/11 SDK (`10.0.22621.0` or `10.0.26100.0`)
   - CMake & Ninja (required later for `llama.cpp` and `whisper.cpp`)
3. **Rust toolchain** (pinned in `rust-toolchain.toml` to `1.85.0` or latest stable MSVC):
   - Install from https://rustup.rs/ (`x86_64-pc-windows-msvc` target)
   - Components: `rustfmt`, `clippy`
   - Note: If Windows Smart App Control / Application Control blocks an unsigned `rustup-init.exe` in `%TEMP%`, install via an administrator-approved installer or Windows Store / `winget install Rustlang.Rustup` from an interactive user terminal.
4. **Node.js 22 LTS or 24 LTS** (includes `npm`).
5. **Python 3.11+** with `jsonschema >= 4.20` (for `contracts/check.py`).
6. **Microsoft Edge WebView2 Runtime** (preinstalled on Windows 11; offline evergreen bootstrapper/standalone installer available from Microsoft for clean-VM validation).

## First-Time Repository Setup

Run from the repository root (`MEDHA`):

```powershell
# 1. Verify contract schemas
python contracts/check.py

# 2. Install frontend dependencies from committed lockfile (once generated)
npm ci

# 3. Verify Rust workspace
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 4. Run frontend checks and build
npm run check
```

Or use the provided scripts in `scripts/`:
- `scripts/setup.ps1` — verifies prerequisites and installs JS dependencies
- `scripts/dev.ps1` — runs the Tauri desktop app in development mode
- `scripts/check.ps1` — runs schema, Rust, and frontend checks in sequence
- `scripts/package-windows.ps1` — builds the production Windows installer bundle

## Offline Runtime Notes

- **Text-only start**: M.E.D.H.A. launches and supports deterministic typed commands (`write_note` literal, `open_note`, `cancel`) with zero model downloads and zero network access.
- **Model installation**: Models (`Qwen/Qwen3-4B-GGUF` Q4_K_M and `whisper.cpp` multilingual base) are not bundled in Git or the installer. They are verified by SHA-256 checksum before activation.
- **WebView2 offline path**: For air-gapped Windows 11 targets lacking WebView2, bundle or pre-install the Microsoft Edge WebView2 Fixed Version / Standalone x64 Installer before running the M.E.D.H.A. MSI/NSIS installer.
