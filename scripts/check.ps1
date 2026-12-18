$ErrorActionPreference = "Stop"

Write-Host "1. Contract schema checks..."
& "C:\Users\chira\AppData\Local\Python\bin\python.exe" contracts/check.py
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "2. Static site integrity checks..."
& "C:\Users\chira\AppData\Local\Python\bin\python.exe" tests/site_check.py
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "3. Frontend lint, typecheck, unit tests, and build..."
npm run check
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "4. Rust fmt, clippy, and cargo test..."
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Warning "Rust/Cargo not found on PATH; skipping native Rust checks (BLOCKED on host)."
    exit 2
}

cargo fmt --check
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

cargo clippy --workspace --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

cargo test --workspace
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "All checks passed."
