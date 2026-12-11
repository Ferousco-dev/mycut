# What we learned from OpenCut

Read online on 2026-12-10, nothing cloned. OpenCut is MIT, so we may copy code if we keep its copyright notice (see PLT-5).

## Two OpenCut repos

| Repo | State | What's in it |
|---|---|---|
| [opencut-classic](https://github.com/opencut-app/opencut-classic) | Archived May 2026. The full editor, 1,128 files | Next.js + React web editor, Rust crates compiled to WASM for time and GPU rendering |
| [OpenCut](https://github.com/OpenCut-app/OpenCut) (main) | Rewrite from scratch, last push Sep 2026. "Right now this is just a window that opens" | Native Rust desktop app with GPUI, bundled LGPL FFmpeg 8.1 |

**The rewrite's plan is close to ours:** an Editor API, plugins, an MCP server for AI agents, a headless mode for batch rendering, and a scripting tab. It's very early. This means two things: our idea is a real need, and we should stand out with what they don't plan: local models (captions, voice, agent), templates made by AI from the command line, and a Mac-first, CapCut-style feel.

## Worth copying (MIT, keep the notice)

**1. Time as whole numbers, never floats.** `rust/crates/time` stores time as `MediaTime(i64)` ticks, with 120,000 ticks per second. This divides evenly by 24, 25, 30, 60 and 48 kHz, so cuts never drift by a frame. It also has frame rounding and timecode parsing. Copy this crate almost as is.

**2. Commands with undo, plus batches.** Every edit is a `Command` with `execute`, `undo` and `redo`. A `BatchCommand` runs a list and undoes it in reverse. That's exactly our ARC-1, and the batch is how one undo reverts a whole agent plan. Their command list is a good checklist for ours: insert, move, split, delete, duplicate elements; add/remove/mute/hide tracks; effects; keyframes; masks; paste.

**3. Timeline shape.**
- A project has scenes. A scene has `tracks: { main, overlay[], audio[] }`.
- One **main** video track (the CapCut way: the story goes here), overlay tracks above for text, stickers, picture in picture and effects, audio tracks below.
- Every element has `startTime`, `duration`, `trimStart`, `trimEnd`, and `params`, plus optional effects, masks, animations (keyframes) and retime (speed, keep pitch).

**4. One renderer for preview and export.** `rust/crates/compositor` (wgpu) takes a `FrameDescriptor`: a plain list of layers, each with texture, transform, opacity, blend mode, effects and masks. The same Rust code renders in the browser (compiled to WASM, WebGPU or WebGL) and could render natively. This answers our preview question: build the compositor once in Rust, run it as WASM in the Tauri window for preview, and natively for export. Preview and export can't disagree.

Also useful: blur and mask feather shaders (`effects`, `masks` crates), snapping and ripple edit logic, keybinding store.

## Not for us

- Next.js, auth, Postgres, Redis, rate limiting: it was a website. MyCut is local.
- Lucide icons (we use Hugeicons) and their shadcn look. Our UI is our own CapCut-style design.
- Export through the browser's encoder (mediabunny). We export natively with FFmpeg and VideoToolbox.
- Browser speech models (`@huggingface/transformers`). We run whisper.cpp natively, which is faster.

## Not checked

- I read the key files, not the whole codebase. Ripple edit, snapping and keyframe code are unread.
- I didn't run either repo.
