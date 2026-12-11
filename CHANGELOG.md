# Changelog

## Unreleased
- Proposed the stack (Rust + Tauri, strict TypeScript UI) and wrote the first architecture, README and project rules.
- Rewrote the README in the same style as Lumo's, for people who want to use or help build MyCut.
- Chose the MIT license so anyone can use, change and share MyCut.
- Studied OpenCut and wrote down what to copy (time ticks, commands, timeline shape, one renderer for preview and export).
- Planned the developer side: `mycut` CLI, MCP so AI tools can edit, and templates made of JSON and media.
- Researched what a video editor needs and what CapCut offers, and picked the v1 feature list.
- Looked inside the installed CapCut app (structure only, nothing copied) and wrote down what we learned.
- Proposed one tool registry for every action, effects as WGSL shaders, and a small local model that picks tools.
- Approved decision 0003: one tool registry, effects as WGSL shaders, a small local model later.
- Approved decision 0001: Rust + Tauri 2 core with a strict TypeScript + React UI.
- Wrote down size and memory estimates, the one-heavy-model-at-a-time rule (AI-7), and a build order that keeps downloads small.
- Started the code: git hooks for branch and commit rules, a check script, the `time` crate (120,000 ticks per second, timecodes) and the `project` crate (CapCut-style tracks, commands, all-or-nothing batches, undo, and undo of everything one AI did). 22 tests.
- Wrote the CapCut-style layout spec in docs/DESIGN.md.
- MyCut is a personal tool and won't be released, so the README no longer talks about sharing it.
- Built a clickable CapCut-style editor mockup (design/mockup/editor.html) with the darkroom look: library, player, inspector, toolbar, timeline, AI plan banner, change history and a Cmd+K tool search. Fonts and icons come from files already on the Mac.
- Switched the mockup's accent to Apple system blue and added Apple-style spring motion, using the same curves and timings as stokk.
- Restyled the mockup as a native Mac app (macOS dark appearance, SF Pro, source-list sidebar, inspector, Spotlight-style command bar) and added rule UI-M1.
