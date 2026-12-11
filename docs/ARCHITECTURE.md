# MyCut architecture

A desktop video editor you can edit by hand or by asking an agent. Everything runs on the user's Mac. Nothing is uploaded.

## The one big idea

**Every change to a project is a command.** "Split clip at 00:12", "delete range", "add caption track", "set volume". The app, the `mycut` CLI and AI agents (over MCP) all send the same commands. How the CLI, agents and templates work: [decisions/0002](decisions/0002-cli-agents-templates.md). So:

- undo and redo work the same for both
- the agent can only do what a person could do in the UI
- the agent shows its plan as a list of commands before it applies them

## Layout

```
mycut/
  app/                  Tauri app (Rust side: window, menus, IPC)
  ui/                   React + strict TypeScript
  cli/                  the `mycut` command and `mycut mcp` server
  crates/
    time/               whole-number time ticks (from OpenCut, MIT)
    project/            timeline model, commands, undo/redo, save/load (JSON)
    compositor/         wgpu renderer: WASM for preview, native for export
    control/            Unix socket so the CLI and agents can drive the open app
    tools/              the tool registry: every action, its words and schema
    templates/          template format, checks, apply
    effects/            effect, transition and text animation packages (WGSL)
    media/              probe, decode, thumbnails, waveforms, export (FFmpeg)
    ai/                 speech to text, text to speech, local language model
    agent/              turns a request into a list of commands, asks to apply
    models/             model catalog, downloads, checksum checks, storage
    hardware/           detects chip, RAM, free disk; picks a tier
  docs/
```

Rule: `project` depends on nothing else here. `agent` talks to `project` only through commands. The UI never touches files or models directly; it calls Tauri commands.

## Parts

### Project and timeline (`crates/project`)
- Tracks (video, audio, text/captions), clips, trims, speed, volume, transforms, keyframes.
- Saved as a versioned JSON file (`.mycut`). Media is linked, not copied.
- Types are shared with the UI by generating TS types from Rust (ts-rs or similar, needs approval).

### Media (`crates/media`)
- **FFmpeg** for probe, decode, thumbnails, waveforms and export. Start by bundling the FFmpeg command line tool (LGPL build) as a Tauri sidecar. Simple and reliable. Move to library bindings only if we need to.
- Export uses VideoToolbox (the Mac hardware encoder) for H.264/HEVC.

### Preview and render (`crates/compositor`)
- One Rust renderer (wgpu) takes a frame description: a list of layers with transform, opacity, blend, effects and masks.
- Preview: compiled to WASM and run in the app window (WebGPU). Export: the same code runs natively on Metal, then FFmpeg encodes.
- So preview and export can't disagree. OpenCut classic proved this works; see [research/opencut.md](research/opencut.md).
- Week 1 spike: 3 tracks at 1080p must play smoothly in the Tauri window. If not, preview frames come from native Rust instead.

### CLI, agents and templates (`cli/`, `crates/control`, `crates/templates`)
- `mycut` CLI works live (edits the open app) or headless (app closed).
- `mycut mcp` lets Claude Code, Cursor and other MCP clients edit. Tools come from the command schema.
- Templates are folders of JSON and media, no code. Details in [decisions/0002](decisions/0002-cli-agents-templates.md).
- Every action is a tool in one registry; effects are WGSL shaders plus settings; a small local model may pick tools later. Details in [decisions/0003](decisions/0003-tools-effects-small-model.md).
- What we learned from CapCut's insides: [research/capcut-under-the-hood.md](research/capcut-under-the-hood.md).

### Local AI (`crates/ai`)
| Job | Engine | Starting model | Rough download |
|---|---|---|---|
| Speech to text (captions, transcript edit) | whisper.cpp, Metal | Whisper base, then large-v3-turbo | ~150 MB / ~1.6 GB |
| Text to speech (voiceover) | ONNX Runtime | Kokoro 82M | ~100 to 330 MB |
| Agent brain | llama.cpp, Metal | small instruct model, 3 to 4B, 4-bit | ~2 to 3 GB |
| Silence and scene detection | FFmpeg filters | none | 0 |

Sizes are estimates. We measure real numbers before the wizard shows them. Each model is optional.

### Built-in agent (`crates/agent`, after v1)
Developers bring their own agent through MCP first. The built-in local agent comes later, for people without one.

- Input: the user's request + a short summary of the project + the transcript.
- The model replies with tool calls that map 1:1 to project commands, checked against a schema.
- The user sees the plan ("cut 14 silences, 38 s total") and taps Apply. One undo reverts the whole plan.
- First agent skills: remove silences, add captions, cut filler words, make a voiceover from text, trim to a length.

### Setup wizard and models (`crates/models`, `crates/hardware`)
- First launch: checks the Mac, shows what it can run, lists optional downloads with sizes. Every step has **Skip**.
- Features whose model isn't installed stay visible but say "Download to use this" (from Settings later).
- Downloads resume after a drop, are checked by SHA-256, and live in `~/Library/Application Support/MyCut/models`.
- The model catalog is a signed JSON file in the app; it lists URL, size, hash, license and minimum RAM.

### Running models (`crates/ai` job queue)
- One job queue for model work. **One heavy model runs at a time**; small ones can run next to the editor.
- A model loads when its job starts and is unloaded when the job ends. The agent model stays loaded only while a chat is open.
- Before loading, check free memory (AI-4). Not enough: wait in the queue or tell the user, never crash.
- Macs with 24 GB+ may run two jobs side by side (for example captions while an export runs).

Memory estimates, to be measured:

| Running | RAM |
|---|---|
| Editor, 1080p project | 1 to 2 GB |
| Captions model, small / best | +0.3 / +2 GB |
| Voiceover model | +0.3 to 0.5 GB |
| Agent model (after v1) | +3 GB |
| Everything at once, best models, plus macOS | about 11 to 14 GB |

## Sizes (estimates, to be measured)

| What | Size |
|---|---|
| App download, no models | 30 to 50 MB (60 to 100 MB installed). CapCut 9.5 is 1.9 GB |
| Captions model | 150 MB to 1.6 GB, optional |
| Voiceover model | 100 to 330 MB, optional |
| Agent model (after v1) | 2 to 3 GB, optional |
| Effects and templates | KB to a few MB each, downloaded when used |
| Full install with every model | 2 to 5 GB |

Project files only link to media, so they stay small. The preview cache has a size limit in Settings.

## Build order (to save the owner's data)

1. **Engine first, from the terminal.** git, hooks, Rust workspace: `time`, `project`, `tools`, then the `mycut` CLI and `mycut mcp`. Few packages, about 20 to 50 MB of downloads.
2. **Render and export** with wgpu and the FFmpeg already on the dev Mac.
3. **Screens:** Tauri + React. First big download, about 400 to 700 MB in all with step 2. Ask before (PLT-3).
4. **Models:** one small captions model (150 MB) for testing, when we reach captions.

## Hardware tiers (draft, to be measured)

| Tier | Mac | Gets |
|---|---|---|
| Not supported | Intel Macs, macOS below 14 | app won't install |
| Basic | Apple Silicon, 8 GB | editing, export, small speech to text, voiceover. Agent off by default |
| Standard | 16 GB | everything with the small agent model |
| Plus | 24 GB+ | bigger speech to text and agent models |

The app checks free RAM before loading a model and refuses politely instead of crashing.

## Open source to learn from

Checked on GitHub, 2026-12-10. MyCut is MIT, so only MIT/BSD/Apache code can be copied in. GPL projects are for reading and learning only.

| Project | License | Can we copy code? | Learn from it for |
|---|---|---|---|
| OpenCut | MIT | Yes, keep its notice | CapCut-style UI, timeline in React/TS |
| Shotcut | GPL-3.0 | No | Full feature set, filters, export settings |
| Kdenlive | GPL-3.0 | No | Pro features: proxies, keyframes, effects |
| MLT (engine under Shotcut and Kdenlive) | LGPL-2.1 | Link as a library, don't paste | How a timeline engine renders |
| LosslessCut | GPL-2.0 | No | Fast cuts with FFmpeg, no re-encode |
| OpenShot | GPL-3.0 | No | Simple editor UX |
| Blender (video editor part) | GPL | No | Strips, GPU preview |
| Olive | GPL-3.0 | No | Node-based GPU design (inactive since 2024) |

- **FFmpeg**: use an LGPL build only.

## Privacy and safety
- No network calls except model downloads and update checks, both to a fixed allowlist.
- No user media or text ever leaves the Mac.
- Logs are local JSON lines, no file contents, no transcripts.
