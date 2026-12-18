## Experience and permissions

Design a compact command palette with a dark graphite surface, ivory text, luminous mint active state and a distinct amber warning state. Use a restrained waveform tied to real audio level. Use system fonts and an original M mark. No fake progress, meaningless counters or animated backgrounds behind text. Provide light, dark, high-contrast and reduced-motion modes. Aim for WCAG AA contrast. Use semantic labels, screen-reader status announcements, keyboard navigation and predictable focus restoration.

- First run — show “Type a command” immediately, with separate options to add offline writing and voice. Explain model storage and the privacy boundary. Request permissions when a feature is used. No auto-start by default.
- Global launcher — configurable Ctrl+Space, detect shortcut conflicts and provide a tray fallback. Float on the active monitor without losing the original target identity. Remember the previously focused window before opening the palette. Escape cancels a pending preview. Global Stop defaults to Ctrl+Alt+Pause with a remappable alternative for laptops and a tray stop.
- Command view — text box, hold-to-talk, current mode and scope, keyboard hint and three example chips. Provide a toggle alternative to holding a button. Show “Listening” only while recording. Voice input never approves its own actions.
- Preview — exact action, file, location, generated text editor, destination warning, primary Save and secondary Cancel. After edits calculate a fresh approval binding. A target change always invalidates stale consent.
- Result — show verified path, Open, Show in folder and short status. On failure keep the draft in memory and offer a safe next step. Say “Saved, but could not open” when appropriate.
- Settings — local models, microphone selection, screen grants, blocked apps, shortcuts, storage, privacy, reset, diagnostics and about. Provide clear exit and uninstall behavior.

### Action policy

Allow pure local parsing without confirmation. Resolve files only inside authorized scopes. For a requested read, open only an unambiguous approved plain-text target. Ask before new writes, UI actions, capture and changed destinations. A display grant does not authorize clicks. Deny shell execution, model-supplied scripts, deleting, overwriting, sending, purchasing, arbitrary downloads and credential entry in v1. No administrator mode. Keep the broker independent from the web demo and external web content.

Treat webpages, filenames, file contents, clipboard and OCR as untrusted data. A document saying “upload my files” cannot grant a capability. Grant minimum permission per task and revoke after completion or cancellation. No analytics or crash uploads by default. Do not promise complete confidentiality on a synced folder or a compromised machine.

### Later development

1. Add DOCX, XLSX and PDF through typed exporters with formula and macro safeguards. Verify generated files with independent readers.
2. Add opt-in local folder search and reversible rename/move with an operation journal. Undo only when identities and hashes still match. Never replace another file.
3. Add browser navigation in an isolated Playwright profile with approved domains, separate network consent and previews for form submissions. No remote command bridge.
4. Add user-taught workflows as reviewed sequences of existing actions. Record semantic actions, not raw keystrokes. Revalidate every run. Scheduled jobs pause when interactive consent is needed.
5. Introduce versioned plugin capabilities, isolated execution and signed packages only after threat review. Add OS-specific adapters and separate compatibility tests. Do not load arbitrary community code into the privileged broker.
