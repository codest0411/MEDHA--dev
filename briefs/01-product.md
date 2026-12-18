# M.E.D.H.A. — Multimodal Enhanced Digital Help Assistant
## Master implementation prompt • Windows-first edition

Act as the lead desktop engineer, UX designer and QA engineer for this open-source project. Build the working application in the current repository. Use M.E.D.H.A. in the interface and medha in code, paths and package names. Keep the exact expansion above. Create an original visual identity. The supplied static website is a separate concept demo. Deliver a real Windows app with real operations.

Start by inspecting the repository, its instructions, environment and existing work. Preserve unrelated changes. Record milestones and test commands in STATUS.md and update it after every milestone. Execute the stages below in order, running the checks as you go. A plan, a screenshot or a simulated result does not satisfy an implementation gate. On a non-Windows host, implement and test portable logic, prepare Windows CI and identify exactly which native checks remain unverified. Do not publish, push, sign, purchase services or provision cloud resources without authorization.

### User promise

Speak or type an instruction from any ordinary Windows app. Review what M.E.D.H.A. understood. Let it carry out a bounded task and show verifiable evidence. Require no account, paid AI API, cloud transcription or subscription. After models are installed, work without a network connection. Internet actions like visiting websites naturally need connectivity. Explain any dependency before use. No silent cloud fallback.

Primary audience includes students on 16 GB integrated-graphics laptops, keyboard-only users and people who prefer voice. Target Windows 11 x64, standard user privileges, one active task at a time. Plan macOS and Linux adapters only after the Windows release passes its gates.

### First real demo

User says “Create a file and add a paragraph about life and save it to my desktop.” Accept common variants such as “abt life” and “save it into desktop”. If no filename was supplied, suggest Life.txt visibly. Generate a fresh, coherent, plain-language paragraph locally. Show its full text, resolved destination and any sync warning. Allow Edit, Save or Cancel. Save exactly the approved text in UTF-8, reopen and verify bytes, then offer Open and Show in folder. Do not open automatically unless requested. If Life.txt exists, propose Life (2).txt or the next free suffix. Require approval of the changed plan. Never silently overwrite.

Next say “Open it.” Resolve the last verified file in this session, recheck identity and open it in a trusted text viewer. “Open a file” with no name shows the native file picker. “Find my project notes” displays ranked matches within granted folders and asks for a choice if unclear. “Explain this screen” requests a window or display, extracts visible content locally and answers with uncertainty where text is unclear. “Click Save” requires a fresh, unique, visible control and a preview of the effect.

### Release boundaries

First vertical slice = typed literal note → confirmed save → verification → open. Next ship generated notes, voice, and then screen reading and constrained actions. Version 1 includes these five workflows. Treat general browsing, arbitrary application automation, office formats, plugins and task scheduling as separate later releases. Publish a support matrix. Never market universal control or guaranteed accuracy.
