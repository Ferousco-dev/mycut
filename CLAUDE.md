# MyCut

Local-first agentic video editor for Apple Silicon Macs. Rust + Tauri 2 core, strict TypeScript + React UI.

Read `RULE.md` before working. Where it's going: `docs/VISION.md`. Architecture: `docs/ARCHITECTURE.md`. Decisions: `docs/decisions/`.

## Map
- `app/` Tauri shell (Rust)
- `ui/` React + strict TS
- `cli/` `mycut` CLI and `mycut mcp` server
- `.claude/skills/mycut-demo` the demo-video recipe Claude follows
- `crates/time` integer ticks, 120,000 per second (from OpenCut)
- `crates/project` timeline model and commands (depends on nothing but time)
- `crates/compositor` wgpu renderer, WASM preview + native export
- `crates/control` Unix socket for live CLI/agent edits
- `crates/tools` tool registry (every action, its words, schema)
- `crates/templates` template format, check, apply
- `crates/effects` effect packages (WGSL + params)
- `crates/media` export with Apple's AVFoundation via the Swift helper `mycut-av` (decision 0004)
- `crates/library` open music, sound effects, stickers and film looks (decision 0005, PLT-2, PLT-7)
- `crates/ai` whisper.cpp, ONNX (TTS), llama.cpp
- `crates/agent` request to commands
- `crates/models` catalog, downloads, hashes
- `crates/hardware` chip, RAM, disk, tier

## Commands
- `sh scripts/check.sh` runs fmt, clippy (pedantic, no unwrap/expect/panic), tests and banned patterns, offline. The pre-push hook runs it.
- Hooks live in `.githooks` (`git config core.hooksPath .githooks`).
- `pnpm -C ui dev` previews the screens in a browser with sample data. `pnpm -C ui tauri dev -c ../app/tauri.conf.json` runs the Mac app.
- `cargo run -p mycut-cli -- tools` lists every tool; `mycut run <file> <tool> name=value` edits a project file. The app watches the same file.

Open source (MIT), built for the owner's own videos first. Design: `docs/DESIGN.md`.

## Traps
- Every project edit is a command (ARC-1). Never mutate the project from anywhere else.
- No Python inside MyCut. It may call tools the owner installed (Pocket TTS, whisper-cli) as outside programs (decision 0006). Templates never contain code (DEV-4).
- OpenCut notes: `docs/research/opencut.md`.
- The owner has limited internet data: ask before downloads over ~50 MB (PLT-3). Model files are GBs.
- The viewer plays light preview copies of big videos (`crates/media/src/proxy.rs`, cached in `~/Library/Caches/dev.feranmi.mycut/previews`); export always reads the original. Anything drawn every frame during playback must not redraw the timeline or library.
- Export is AVFoundation, not FFmpeg (decision 0004). Building needs Xcode's `swiftc`. Don't copy GPL code from Shotcut, Kdenlive or Olive.
