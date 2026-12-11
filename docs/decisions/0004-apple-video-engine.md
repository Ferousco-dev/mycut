# 0004: Export with Apple's video engine, not FFmpeg

Status: accepted (owner chose it, 2026-12-11)
Date: 2026-12-11

## What we needed

A working Export button, without a 50 to 80 MB FFmpeg download on a limited data plan (PLT-3), and without GPL code.

## Decision

Export uses **AVFoundation and Core Image**, which ship with macOS.

- `crates/media/helper/main.swift` is a small Swift program, `mycut-av`. `crates/media/build.rs` compiles it with the system `swiftc`, and the Rust crate carries its bytes. On first use it is written to `~/Library/Caches/dev.feranmi.mycut/` under a name that includes its hash, then run.
- Rust turns the checked project into a plain JSON plan (`crates/media/src/plan.rs`). The helper only reads the plan: it never sees the project file and has no other inputs.
- The helper builds an `AVMutableComposition`, draws every frame with a custom compositor (fit, scale, turn, position, filters, adjustments, blur, vignette, fades, text) and encodes with `AVAssetExportSession` on the Mac's hardware encoder. H.264 or HEVC, MP4.
- A one-frame black movie, stretched under the whole timeline, makes sure there is a frame to draw on where only titles or photos are.

## Why

- No download, and hardware encoding is fast: an 8 second 1080p test exported in about 2 seconds.
- MyCut is Mac only, so a Mac-only engine costs nothing.
- Later, captions can use the Mac's built-in speech recognition in the same helper.

## What it changes

- FFmpeg is no longer planned for export. If a format AVFoundation can't read ever matters, revisit this.
- The live preview uses CSS filters that are close to, not identical to, the Core Image filters in the export.
- Clip volume above 100% plays at 100% in exports (AVFoundation's audio mix can't boost).
- Xcode or its command line tools must be installed to build MyCut.

## Captions (added 2026-12-11)

Automatic captions use the same helper: `mycut-av transcribe` mixes the timeline's sound and runs macOS's `SpeechTranscriber` on it. It runs fully on the Mac and uses the speech models macOS already keeps for dictation, so there is no model download. Rust groups the words into short lines (`crates/media/src/captions.rs`) and adds them with one `AddCaptions` command, so one undo removes them all. whisper.cpp stays an option for languages macOS doesn't cover.
