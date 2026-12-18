# M.E.D.H.A. • Start here

Multimodal Enhanced Digital Help Assistant

This is a build kit. It contains a coding prompt, specifications, an intent contract and a static concept website. A Windows executable and model weights are outside this package.

1. Open a clean development folder in your coding assistant. Extract this kit and paste MEDHA-Master-Prompt.txt into the assistant. The six briefs contain the same instructions split by topic. Keep STATUS.md in your project between sessions.
2. To inspect the demo locally, open site/index.html in a browser. Try each sample and Reset. The examples simulate results and do not access your computer. For Cloudflare deployment read briefs/05-cloudflare.md. Publish only site/ after reviewing the preview.
3. To check the contract, install jsonschema 4.x in a Python virtual environment and run python contracts/check.py from this directory. Passing the schema is never permission to act. The Windows broker must still validate real paths and targets.
4. Use briefs/06-acceptance.md to track release readiness. Start with a disposable test folder. Keep blocked checks visible.

Suggested continuation prompt

Read STATUS.md and the master prompt. Reproduce the last passing checks, inspect the current code and continue from the first unmet gate. Preserve working behavior and unrelated changes. Report actual evidence and update STATUS.md. Do not publish externally.
