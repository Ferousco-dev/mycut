# 0001: Stack is Rust + Tauri, with a strict TypeScript UI

Status: accepted (owner said yes, 2026-12-11)
Date: 2026-12-10

## Decision

- **Core in Rust.** Media, timeline, export, local AI models, the agent and the model downloader.
- **Desktop shell: Tauri 2.** Uses the Mac's own WebKit view, so the app stays small (tens of MB, not hundreds).
- **UI in TypeScript, strict mode,** React + Vite inside Tauri.
- **No Python in the shipped app.** (Since 0006: MyCut may call Python tools the owner installed, as outside programs.)
- First target: macOS 14+ on Apple Silicon only.

## Why not the others

**Python only.** Fine for trying models, bad for shipping. Users would need a Python runtime and usually PyTorch, which is gigabytes, slow to start and hard to package and sign for macOS. It also can't draw a good native editor UI.

**TypeScript only (Electron).** Electron ships a whole Chromium (about 150 MB+), and the heavy parts (decoding, encoding, running models) still need native code. We'd end up writing native code anyway, just with more glue.

**Rust.** Fast, safe, small app, and the local AI engines we want already have Rust bindings that use the Mac GPU (Metal):
- speech to text: whisper.cpp
- text to speech: ONNX Runtime (Kokoro voice model)
- agent brain: llama.cpp (small local language model)

The dev machine (M4 Pro, 24 GB) builds Rust fine. The first build downloads a few hundred MB of crates and npm packages once; later builds reuse them.

## Trade-offs we accept

- Rust is slower to write than Python at first.
- Two languages (Rust + TS), joined by Tauri commands with shared types.
- Python can still be used on the dev machine for quick model experiments, never in the app.

## What would change this

If the preview spike (see ARCHITECTURE.md) shows the webview can't play a multi-track timeline smoothly, the preview moves into Rust (wgpu on Metal). The stack stays the same.
