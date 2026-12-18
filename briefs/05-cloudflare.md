## Cloudflare Pages and distribution

Use Cloudflare Pages for the static public landing page, demo, help and privacy information. The desktop product works if the site is down. Never send user prompts, files, screenshots, audio, history, model output or local RPC traffic to Cloudflare. A web visit still involves ordinary HTTP request data. No Workers AI, D1, R2, tunnel, database, analytics, account login or paid plan is required for the desktop runtime. An operator needs a Cloudflare account to publish the site.

Use the supplied site/ or create an equivalent static page when only this prompt is available. It must label simulated actions clearly. No microphone, capture, file writes, external scripts or tracking in the public demo. Keep _headers beside index.html, restrict script and style to self, disallow framing and network connections from page scripts. Keep analytics injection off. Only add download links after a real release has been verified.

### Operator runbook

From the folder containing site/, install Node.js and a compatible reviewed Wrangler release. For a persistent project pin the reviewed version in devDependencies, commit its lockfile and use npm ci. For a one-off operator preview with Wrangler available run

    npx wrangler pages dev site

Check the printed local URL, mobile layout, all demo states, 404 page and response headers. Pick Direct Upload or Git integration at creation. Direct Upload projects cannot later switch to Git integration in place. For Direct Upload, after explicit authorization, run

    npx wrangler login
    npx wrangler pages project create
    npx wrangler pages deploy site --project-name YOUR_PROJECT --branch preview

Replace YOUR_PROJECT with the actual available name chosen during creation. Select main as the production branch at creation. Inspect the returned preview URL before publishing. Confirm the site contains only intended public assets. After approval deploy production with

    npx wrangler pages deploy site --project-name YOUR_PROJECT --branch main

Verify HTTPS, the actual assigned pages.dev address, security headers, missing routes, demo behavior and zero unexpected requests. To roll back redeploy the previous reviewed site directory to main. For Git integration instead connect the chosen repository directly to Pages, select main, no framework, no build step for plain HTML and output directory site. Keep deployment secrets out of code, client bundles and logs. Never deploy the repository root.

### Release engineering

Pages limits a single asset to 25 MiB. Host the Windows installer, checksums, software bill of materials and signed release metadata on GitHub Releases with each asset under 2 GiB. Obtain large model weights separately from their reviewed publisher or a local file. Keep downloaded models out of the installer. No automatic installation from unsigned metadata. Initially offer manual updates. Verify signatures with a pinned public key before any later in-app updater. Distinguish project signatures from Windows Authenticode. A trusted signing certificate, custom domain, bandwidth beyond service allowances or external CI may incur costs. Never guarantee permanent free hosting.

Maintain an Apache-2.0 project licence for original code, attribution notices, dependency and model inventory and contributor guide. Check name availability before public launch. Document how to report security issues privately. Do not claim affiliation with any commercial assistant.

### Primary references

- https://developers.cloudflare.com/pages/platform/limits/
- https://developers.cloudflare.com/pages/get-started/direct-upload/
- https://developers.cloudflare.com/pages/configuration/headers/
- https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases
- https://github.com/ggml-org/llama.cpp
- https://huggingface.co/Qwen/Qwen3-4B-GGUF
- https://github.com/ggml-org/whisper.cpp
- https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-uiautomationoverview
- https://v2.tauri.app/security/capabilities/

Recheck version-sensitive setup, licensing, free-tier limits and platform documentation before each release.
