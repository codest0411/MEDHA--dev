# Third-Party Notices

M.E.D.H.A. is licensed under Apache-2.0. It relies on open-source dependencies (whose exact licenses are verified via `cargo` and `npm` lockfiles before release):

- **Tauri 2** (Apache-2.0 / MIT) — desktop application shell and capability-scoped IPC
- **React / Vite / Tailwind CSS** (MIT) — accessible command palette frontend
- **SQLite / rusqlite** (MIT / Public Domain) — local per-user preferences and redacted task log
- **windows-rs** (Apache-2.0 / MIT) — Win32 Known Folders, file handles, UI Automation, and Windows Graphics Capture bindings
- **llama.cpp** (MIT) — local LLM inference runtime (Stage 2)
- **whisper.cpp** (MIT) — local speech-to-text runtime (Stage 3)
- **Qwen/Qwen3-4B-GGUF** (Apache-2.0) — candidate local writing/intent model (Stage 2, downloaded separately with user consent)
