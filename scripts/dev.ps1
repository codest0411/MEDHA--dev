$ErrorActionPreference = "Stop"

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "Rust/Cargo is required to run the Tauri desktop app."
}

Push-Location "$PSScriptRoot\..\apps\desktop\src-tauri"
try {
    cargo tauri dev
} finally {
    Pop-Location
}
