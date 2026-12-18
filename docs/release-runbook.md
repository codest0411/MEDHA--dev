# M.E.D.H.A. Release & Cloudflare Pages Runbook

## 1. Desktop Release Artifacts (GitHub Releases)

- Host the Windows MSI/NSIS installers, SHA-256 checksums, SBOM, and signed release metadata on GitHub Releases (each asset under 2 GiB).
- Never bundle large model weights (`.gguf` / `.ggml`) into the installer or Git repository.
- Verify WebView2 Runtime offline installation path on a clean Windows 11 x64 VM before marking Stage 6 passed.

## 2. Static Website (`site/`) on Cloudflare Pages

- Keep `site/_headers` beside `site/index.html`.
- Never deploy the repository root; deploy only `site/`.
- Local preview (when Wrangler is installed):
  ```powershell
  npx wrangler pages dev site
  ```
- Direct Upload preview & production (only after explicit authorization):
  ```powershell
  npx wrangler login
  npx wrangler pages project create
  npx wrangler pages deploy site --project-name YOUR_PROJECT --branch preview
  npx wrangler pages deploy site --project-name YOUR_PROJECT --branch main
  ```
- Only add desktop download links to `site/index.html` after a real Windows release passes Stage 6 gates.
