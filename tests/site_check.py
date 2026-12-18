"""Verify static site/ security headers and offline demo isolation (P07)."""
from pathlib import Path
import re

site_dir = Path(__file__).resolve().parent.parent / "site"
headers_text = (site_dir / "_headers").read_text(encoding="utf-8")
index_text = (site_dir / "index.html").read_text(encoding="utf-8")
demo_text = (site_dir / "demo.js").read_text(encoding="utf-8")

assert "default-src 'none'" in headers_text, "Missing default-src 'none' in _headers"
assert "script-src 'self'" in headers_text, "Missing script-src 'self' in _headers"
assert "style-src 'self'" in headers_text, "Missing style-src 'self' in _headers"
assert "connect-src 'none'" in headers_text, "Missing connect-src 'none' in _headers"
assert "frame-ancestors 'none'" in headers_text, "Missing frame-ancestors 'none' in _headers"

# Ensure no external scripts/styles/fetch/XHR/WebSocket calls in static site
assert not re.search(r"https?://", index_text), "External URL found in site/index.html"
assert not re.search(r"https?://|fetch\(|XMLHttpRequest|WebSocket|getUserMedia|getDisplayMedia", demo_text), (
    "Forbidden network or media API call found in site/demo.js"
)
assert "SIMULATION" in index_text, "Demo must clearly label simulated actions"

print("site/ static isolation and CSP header checks passed (P07).")
