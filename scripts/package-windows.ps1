$ErrorActionPreference = "Stop"

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "Rust/Cargo is required for Windows MSI/NSIS packaging."
}

Push-Location "$PSScriptRoot\..\apps\desktop\src-tauri"
try {
    cargo tauri build --bundles msi,nsis
} finally {
    Pop-Location
}
