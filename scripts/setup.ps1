$ErrorActionPreference = "Stop"

Write-Host "Checking M.E.D.H.A. prerequisites..."
python --version
node --version
npm --version

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "Rust/Cargo is not installed on PATH. Install from https://rustup.rs/ (x86_64-pc-windows-msvc)."
}
rustc --version
cargo --version

Write-Host "Installing npm workspace dependencies..."
npm install
Write-Host "Setup check complete."
