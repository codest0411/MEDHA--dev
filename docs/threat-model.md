# M.E.D.H.A. Offline Threat Model & Trust Boundaries

## 1. Security Objective

M.E.D.H.A. (Multimodal Enhanced Digital Help Assistant) translates spoken or typed user instructions into bounded local Windows operations without cloud APIs, accounts, or silent fallbacks. The core invariant is:

> **No untrusted input (speech, LLM output, OCR text, web content, file contents, or UI labels) may directly cause a side effect without passing deterministic native policy validation and explicit, short-lived, byte- and target-bound human approval.**

## 2. Trust Boundaries

| Boundary | Trusted Side | Untrusted / Low-Trust Side | Controls |
|---|---|---|---|
| **TB-1: WebView2 UI ↔ Rust Broker** | `apps/desktop/src-tauri` (Rust broker) | `apps/desktop/src` (React WebView2 UI) | Narrow Tauri IPC commands (`submit_text`, `begin_listening`, `end_listening`, `select_scope`, `approve_plan`, `cancel_task`, `get_task`, `open_result`, `clear_history`). No generic FS, shell, key-injection, or arbitrary URL IPC. Remote navigation disabled. CSP restricts scripts/styles to `'self'`. |
| **TB-2: Rust Broker ↔ Local Inference Helper** | Rust broker (`medha-core`, `medha-windows`) | Packaged `llama.cpp` / `whisper.cpp` helper process | Private inherited pipes only (no TCP/HTTP listeners). Bounded length-prefixed UTF-8 JSON framing. Strict JSON schema validation (`contracts/intent.schema.json`). Output treated as untrusted data; cannot approve plans or bypass policy. |
| **TB-3: User Content / Screen Text ↔ Planner** | User's explicit prompt & native OS scope grants | Documents, clipboard, filenames, OCR text, UI Automation strings | Data/instruction separation in prompts. Screen text cannot trigger chained instructions (`S05`). Voice input never approves its own actions. |
| **TB-4: Rust Broker ↔ Windows Filesystem** | Approved directory handle + verified bytes | Leaf names, redirected paths, reparse points, OneDrive sync | Leaf name validation (no traversal, separators, reserved DOS names with/without extensions, trailing spaces/dots, NTFS ADS `:`, control chars, deceptive Unicode). Handle-based scope checks, private temp staging (`CREATE_NEW`), flush, `FILE_RENAME_FLAG_REPLACE_IF_EXISTS = false` (no-replace commit), SHA-256 readback verification. |
| **TB-5: Rust Broker ↔ Windows UI Automation** | Live verified `HWND` + `CONTROL` identity + scope grant | Window titles, button labels, foreground shifts | Separate observe-only path for screen reading. Action path re-verifies process, HWND, control identity, bounds, occlusion, and non-protected status immediately before invocation. Protected controls (elevation, credentials, security dialogs) refused. |
| **TB-6: Model Supply Chain** | Pinned manifest (source revision, exact SHA-256, license) | Downloaded GGUF/GGML files or local imports | Verify free disk space, stage partial downloads, verify SHA-256 before atomic activation. Reject unknown or corrupt files. No mutable `latest` URLs as trust anchors. |

## 3. Threats & Mitigations

| ID | Threat | Mitigation | Verification Gate |
|---|---|---|---|
| **T-01** | Path traversal or NTFS ADS write (`../`, `file.txt:stream`, `CON.txt`) | Deterministic + native Rust leaf validator rejects all path separators, traversal, control chars, bidirectional overrides, NTFS `:`, reserved DOS names (`CON`, `PRN`, `AUX`, `NUL`, `COM1-9`, `LPT1-9` with or without extension), trailing dots/spaces, and non-`.txt` extensions. | `F06` |
| **T-02** | Silent overwrite or TOCTOU collision between Preview and Commit | Preview binds approval token to `(task_id, sha256(bytes), parent_dir_identity, dest_name, expiry)`. Commit opens parent handle, stages temp file exclusively (`create_new(true)`), flushes, and commits with no-replace rename. Collision triggers error & requires fresh user approval for new name (`Life (2).txt`). | `F02`, `F03` |
| **T-03** | Reparse point / junction swap in destination directory | Open parent directory handle with reparse-point checks (`FILE_FLAG_OPEN_REPARSE_POINT` / attribute inspection) and verify final resolved path matches approved root before commit and during verification. Refuse UNC/remote volumes in offline mode. | `F05`, `F06` |
| **T-04** | Prompt injection via OCR, screen text, or generated prose | Planner and generation prompts mark topic/screen text as untrusted data. Broker parses intent strictly via `intent.schema.json` (`additionalProperties: false`). Generated prose is shown verbatim in Preview for user edit/approval and never executed. | `M04`, `M05`, `S05` |
| **T-05** | Stale approval replay or UI focus hijack | One-use cryptographic random approval token (`Uuid` / 256-bit token) invalidated on any edit, target change, expiry (short TTL), or cancellation. Foreground window identity re-checked immediately before UI invocation. | `P03`, `S03` |
| **T-06** | Sensitive data leakage in logs, history, or crash dumps | History disabled by default; when enabled, stores only `(id, time, intent_kind, duration_ms, result_code)` with 7-day retention. Never logs raw transcripts, audio PCM, screenshots, clipboard, document text, or full paths. | `P02` |
| **T-07** | Accidental network egress during offline workflows | Core runtime and inference use zero network calls. Model downloads occur only on explicit user action in Model Manager. | `P01` |
| **T-08** | Runaway or stuck task / held input | Monotonic deadlines, max 8 actions per task, 0 blind write retries, cooperative cancellation token, visible Stop button + global emergency shortcut (`Ctrl+Alt+Pause`, remappable), explicit cleanup of audio/capture handles. | `S08`, `M06` |

## 4. Known Non-Goals & Residual Risks in v1

- M.E.D.H.A. runs with standard user privileges and **cannot protect against an already-compromised Windows user session or elevated malware**.
- Saving to a OneDrive-synced Desktop means **OneDrive may independently transmit the saved file** to Microsoft cloud servers; M.E.D.H.A. detects redirected/synced Known Folders and surfaces an amber warning before save, offering a local non-synced folder alternative.
- Screen capture of an entire display can capture unrelated private windows; M.E.D.H.A. requires explicit per-request display scope selection, prefers single-window capture, excludes known sensitive apps, and drops pixel buffers immediately after analysis.
