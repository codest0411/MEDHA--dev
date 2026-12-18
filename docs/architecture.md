# M.E.D.H.A. Architecture & Design Decisions

## Monorepo Layout

- `apps/desktop/src` — React 19, TypeScript (strict), Vite, Tailwind CSS accessible command palette UI.
- `apps/desktop/src-tauri` — Tauri 2 native Windows broker (`medha-desktop`), global shortcut, system tray, narrow IPC, and packaging.
- `crates/core` (`medha-core`) — Deterministic command parser, typed intent validation against `contracts/intent.schema.json` rules, immutable execution plan, short-lived one-use approval binding, policy engine, cooperative cancellation, and request lifecycle state machine.
- `crates/windows` (`medha-windows`) — Windows Known Folders resolution (`FOLDERID_Desktop`), OneDrive/sync detection, native file picker, safe exclusive staging + no-replace rename + SHA-256 verification, UI Automation, window identity, and consented screen capture.
- `crates/inference` (`medha-inference`) — Pinned `llama.cpp` and `whisper.cpp` typed interfaces, model manifest & SHA-256 verification, and bounded helper pipe framing.
- `crates/storage` (`medha-storage`) — Parameterized SQLite migrations (`preferences`, `model_inventory`, optional `task_log` with 7-day retention, off by default).
- `contracts` — Versioned JSON schemas (`intent.schema.json`) and positive/negative fixtures.
- `tests` — Unit, integration, adversarial, accessibility, Windows E2E, and offline fixtures.
- `site` — Static Cloudflare Pages landing page and simulation demo (strictly independent of the desktop broker).
- `docs` — Threat model, Windows setup, supported actions matrix, privacy, troubleshooting, and release runbook.

## Request Lifecycle State Machine

`Idle` → `Listening` / `Typing` → `Understanding` → `Clarifying` (if needed) → `Preview` → `Approved` → `Running` → `Verifying` → `Completed`

Distinct terminal/interrupted outcomes:
- `Failed` — exact error code, safe recovery hint, draft preserved in memory.
- `Cancelled` — cooperative cancellation triggered via UI Stop or `Ctrl+Alt+Pause`; resources released; zero writes after cancel.
- `Partial` — uncertain commit boundary (e.g., failure after rename); broker inspects destination before recommending next step.

Invariants:
- Maximum **8 actions** per task, **1 bounded re-observation** for stale UI reads, **0 blind write retries**.
- Short-lived one-use approval token bound to `(task_id, action_list, exact_bytes_sha256, parent_dir_identity, dest_name, target_identity, scope, expires_at)`.
- Policy re-checked immediately before every side effect.

## Narrow IPC Surface

`apps/desktop/src-tauri` exposes only:
1. `submit_text`
2. `begin_listening`
3. `end_listening`
4. `select_scope`
5. `approve_plan`
6. `cancel_task`
7. `get_task`
8. `open_result`
9. `clear_history`

Additional read/settings commands for the desktop UI (read-only/preferences/draft edit) remain strictly typed and never expose generic filesystem, shell, raw key injection, or arbitrary URL access.
