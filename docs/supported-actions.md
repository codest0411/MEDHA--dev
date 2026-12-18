# Supported Actions & Release Matrix

Status legend: **Implemented**, **Experimental**, **Planned**.

| Workflow / Capability | Stage | Status | Notes |
|---|---|---|---|
| Typed literal note (`write_note` literal `.txt` on Desktop / approved root) | Stage 1 | Implemented (code; awaiting Rust host build/verify) | UTF-8 staging, no-replace commit, SHA-256 verification, collision suffixing `Name (2).txt`, OneDrive sync warning |
| Open last verified note (`open_note` `"it"`) & native file picker | Stage 1 | Implemented (code; awaiting Rust host build/verify) | Re-checks file identity & SHA-256 before opening in trusted plain-text viewer |
| Cancel / emergency Stop & escape preview cancellation | Stage 1 | Implemented (code; awaiting Rust host build/verify) | Cooperative cancellation, zero files left on cancel before commit |
| Local LLM paragraph generation (`write_note` generate) | Stage 2 | Planned | `llama.cpp` + `Qwen/Qwen3-4B-GGUF` Q4_K_M |
| Local push-to-talk voice input | Stage 3 | Planned | `whisper.cpp` multilingual base, 16 kHz mono PCM |
| Consented screen reading & safe UI control invocation | Stage 4 | Planned | UI Automation + Windows Graphics Capture + local OCR |
| Windows MSI/NSIS packaging & clean-VM validation | Stage 6 | Planned | GitHub Releases + WebView2 offline prerequisites |
| DOCX/XLSX/PDF export, browser automation, plugins, scheduler | v2+ | Planned | Out of v1 scope |
