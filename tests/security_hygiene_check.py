"""Verify Tauri security configuration, CSP, and workspace invariants."""
from pathlib import Path
import json

root = Path(__file__).resolve().parent.parent
tauri_conf = json.loads((root / "apps" / "desktop" / "src-tauri" / "tauri.conf.json").read_text(encoding="utf-8"))
cap = json.loads((root / "apps" / "desktop" / "src-tauri" / "capabilities" / "default.json").read_text(encoding="utf-8"))

csp = tauri_conf["app"]["security"]["csp"]
assert "default-src 'none'" in csp, "Tauri CSP must set default-src 'none'"
assert "script-src 'self'" in csp, "Tauri CSP must restrict script-src to 'self'"
assert "unsafe-inline" not in csp and "unsafe-eval" not in csp, "Unsafe CSP directives forbidden"

assert cap["windows"] == ["main"], "Capabilities must only apply to packaged main window"
for perm in cap["permissions"]:
    assert "fs:" not in perm and "shell:" not in perm and "http:" not in perm, (
        f"Broad plugin permission '{perm}' is forbidden"
    )

print("Tauri CSP and narrow capability checks passed.")
