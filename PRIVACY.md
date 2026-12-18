# Privacy Notice

M.E.D.H.A. (Multimodal Enhanced Digital Help Assistant) is designed to work offline after optional local model setup.

- **No account or subscription** required.
- **No cloud AI or transcription**: speech and text processing run locally on your machine.
- **No analytics or crash uploads** by default.
- **Redacted storage**: task history is **off by default**. When opted in, only `(id, time, intent_kind, duration_ms, result_code)` is stored in per-user SQLite with a 7-day retention window and a one-click **Clear now** button. Raw transcripts, audio PCM, screenshots, clipboard data, document text, and full paths are never written to logs or history.
- **OneDrive / cloud sync warning**: if your Windows Desktop folder is redirected to OneDrive or another sync provider, files saved to Desktop may be uploaded by that sync software independently. M.E.D.H.A. detects synced destinations and warns you before saving.
- **Website independence**: the static `site/` demo runs completely separately from the desktop app and never receives prompts, files, audio, or screenshots from your computer.
