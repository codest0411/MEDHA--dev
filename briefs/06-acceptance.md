## Delivery order and release gates

Work in incremental, runnable commits or local change sets. Do not create a remote repository automatically.

| Stage | Deliverable | Exit evidence |
|---|---|---|
| 0 | Toolchain and architecture | Windows setup guide, pinned builds, test workspace, offline threat model |
| 1 | Typed commands | Create literal text in an approved temporary root, verify, open and cancel |
| 2 | Local writing | Real model generates a paragraph about life and a second unrelated topic offline |
| 3 | Voice | Real microphone and recorded test fixtures feed the same typed pipeline |
| 4 | Screen | Consent, selected-window and monitor reading, unique safe button invocation on a test app |
| 5 | Hardening | Fault injection, stale permissions, privacy, accessibility and performance results |
| 6 | Packaging | Windows installer, clean-machine tests, uninstall, source docs, site preview and release checklist |

### Required tests

Use temporary directories and a controlled Windows fixture application. Never test destructive cases on personal files. Use fake inference only for deterministic unit tests. Run at least one real offline integration test per model. Keep a release matrix with test ID, OS, hardware, model revision, expected, actual, evidence and pass/fail/blocked. Mark unrun cases explicitly.

- F01 Create Life.txt with the network blocked. Compare reopened bytes to approved text. F02 Precreate Life.txt and check unchanged hash. F03 Create a collision between approval and save. F04 Simulate disk full, read-only root and failure after rename. F05 Redirect Desktop to a test folder. F06 Test traversal, reserved names, streams, links and parent swaps. F07 Verify “open it” after success and after restarting with no context. F08 Confirm cancel leaves zero new files before commit.
- M01 Missing model allows literal creation. M02 Bad hash blocks activation. M03 Interrupted download leaves previous model usable. M04 Treat model-generated commands as prose. M05 Reject unknown JSON keys and unsupported actions. M06 Handle inference timeout, memory pressure and helper crash.
- V01 Deny microphone and type instead. V02 Silence creates no action. V03 Correct misheard filename before approval. V04 Check that assistant speech cannot trigger an action. V05 Test accented English and code-switching separately. Record task success and word error rate.
- S01 Revoke capture before use. S02 Handle two Save buttons. S03 Change foreground window after preview. S04 Test mixed DPI and monitors. S05 Ignore instructions embedded in the screen. S06 Refuse protected controls. S07 Verify postcondition after a safe fixture click. S08 Stop mid-task and prove no later input is injected.
- P01 Check outbound connections with networking blocked and monitor attempted requests. P02 Inspect logs and crash paths for sensitive data. P03 Replay an expired or consumed approval. P04 Verify keyboard-only use, Narrator and high contrast. P05 Install, upgrade and uninstall on a clean Windows VM without developer tools. P06 Confirm user documents survive uninstall. P07 Verify site headers and no external demo requests.

### Quality gates and handoff

Treat zero unintended writes, zero silent overwrites, zero unapproved actions and zero desktop network requests during offline workflows as release gates. Measure warm palette opening and Stop response over at least 30 trials. Aim for p95 below 300 ms to show the palette and 250 ms to acknowledge Stop, reporting actual cancellation separately. Report CPU, peak RAM, model load, transcription time and generation speed on named hardware. Targets are not results.

Provide scripts for setup, dev, checks and Windows packaging. Run Rust fmt, clippy with warnings denied, cargo test, frontend lint, typecheck, unit tests and production build. Run Windows end-to-end checks plus dependency and licence review. Document WebView2 and native runtime prerequisites including an offline installation path. Include README, CONTRIBUTING, SECURITY, PRIVACY, LICENSE, third-party notices, CHANGELOG, example commands, troubleshooting and known limitations. Keep a support table distinguishing implemented, experimental and planned.

Finish each stage by listing files changed, commands actually run, results, evidence, known limitations and next stage. Fix failures and rerun. Continue through all locally achievable gates. Never claim a Windows, model, microphone, deployment or installer check passed unless actually exercised. Begin with Stage 0 and deliver the typed file workflow first.
