# Security Policy

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities in M.E.D.H.A.

Report security issues privately to the maintainers using GitHub Private Vulnerability Reporting (Security Advisories) or the project security contact listed in the repository settings. Include:

- Affected version, commit hash, and Windows build
- Reproduction steps and proof-of-concept input
- Expected vs. actual trust-boundary behavior (see `docs/threat-model.md`)

## Security Design Guarantees (v1)

- Local-only Rust action broker with narrow IPC commands
- No shell execution, arbitrary downloads, silent overwrites, or credential entry
- One-use short-lived approval tokens bound to exact bytes, parent directory identity, destination name, and target handle
- Zero telemetry, analytics, or silent cloud fallback
