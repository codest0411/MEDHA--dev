# Contributing to M.E.D.H.A.

Thank you for helping build **M.E.D.H.A.** (Multimodal Enhanced Digital Help Assistant).

## Principles

1. **Safety first**: Never weaken path validation, approval token binding, or IPC narrowness.
2. **Evidence over claims**: Update `STATUS.md` and run all checks (`scripts/check.ps1`) before submitting changes.
3. **Keep models out of Git**: Never commit `.gguf`, `.ggml`, `.bin`, or `.onnx` weights.
4. **Code style**:
   - Rust: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (no `unwrap()` or `expect()` in production code).
   - TypeScript/React: strict mode, `eslint`, `tsc --noEmit`, `vitest`, WCAG AA accessible markup.
   - Contracts: validate `contracts/intent.schema.json` with `python contracts/check.py`.
