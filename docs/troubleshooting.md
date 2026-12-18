# M.E.D.H.A. Troubleshooting & Known Limitations

## Known Limitations (Current Stage)

- **Stage 0 & Stage 1 active**: Typed literal `.txt` creation, collision suffixing (`Name (2).txt`), SHA-256 verification, `Open it.`, native file picker, and cooperative cancellation are implemented.
- **Stage 2–4 pending**: Local LLM paragraph generation (`llama.cpp`), voice input (`whisper.cpp`), and consented screen reading / safe UI control invocation are typed/stubbed and scheduled for subsequent stages.
- **v1 Scope Boundaries**: Only `.txt` creation/opening in Desktop or explicitly granted local folders is permitted. Shell execution, deleting, overwriting, emailing, purchasing, and arbitrary downloads are blocked.

## Troubleshooting

1. **Shortcut conflict (`Ctrl+Space`)**: If another Windows input method or launcher binds `Ctrl+Space`, open Settings to remap the launcher shortcut or use the system tray icon (`Show M.E.D.H.A.` / `Emergency Stop`).
2. **OneDrive sync warning**: When Windows Desktop is redirected into OneDrive, M.E.D.H.A. shows an amber warning before saving. Choose a local non-synced folder in Settings or Preview if strict offline storage is needed.
3. **WebView2 missing on offline Windows 11**: Install Microsoft Edge WebView2 Runtime (x64 Standalone Installer) before launching M.E.D.H.A.
4. **Rust / Cargo missing during source builds**: Install Rust (`x86_64-pc-windows-msvc` with `rustfmt` and `clippy`) from https://rustup.rs/ and Visual Studio C++ Build Tools + Windows SDK.
