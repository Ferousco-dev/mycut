# Where MyCut is going

Written 2026-12-11 from the owner's own words. Built for the owner's own videos first, and open source under MIT.

## The main aim

Most of us hate recording demos. You have to show a workflow, you hit record, you make a mistake, you start again, and again. MyCut is there so your coding agent does it instead. Claude already controls the Mac, so it can record the screen while it does the work, in small pieces, explain each step in a voiceover, and edit the pieces into a clean video with its own touches instead of a plain, boring recording.

It runs headless from the CLI, the way Blender can run in the background: you ask in Claude Code, and the video gets made without the editor opening or anything bouncing in the Dock. The editor is there when you want to look or fix something by hand.

Later, Claude also makes videos from scratch with motion graphics (Remotion style).

Keep it small. Big editors took years to build; MyCut doesn't try to copy them. A feature earns its place when it helps an agent turn recordings into a good demo video.

## The goal

You tell Claude what video you want, and Claude makes it from start to finish on your Mac. Editing by hand is still there, but the main way to use MyCut is to ask.

Three examples the owner gave:

1. **"Make a video of me writing HTML in VS Code."** Claude records the screen while it drives the Mac, records each scene, then edits them together with zooms, captions, a voiceover and music. It doesn't just glue clips end to end.
2. **"Make an epic trailer, like a Spider-Man trailer."** Fast cuts timed to the music, big titles, flashes, slow motion and effects. Claude can invent a new effect when none of the ready ones fits.
3. **"Here's a video. Make a TikTok from 1:20 to 2:05."** Claude watches the video by breaking it into scenes, picks the best moments, cuts them, and times every cut and effect to the beat of the sound.

## What has to exist for that

| Piece | What it does | Status |
|---|---|---|
| Tools for every action | Claude edits through the same tools as the buttons, and one undo reverts an AI's whole change | Done (`crates/tools`, `mycut` CLI) |
| Export | Real MP4 out | Done (AVFoundation, decision 0004) |
| Captions | Speech to timed captions, word by word (karaoke, word-pop), SRT out | Built: Apple's speech recognition, or Whisper (`--whisper`) lined up with the sound |
| Pause cutting | Removes quiet parts in one step | Done |
| Open media | Music, sound effects, stickers, film looks | Done (decision 0005) |
| Voice | Claude writes a line, it's spoken in the owner's cloned voice | Built (`mycut voice`, Pocket TTS, decision 0006) |
| Edit by transcript | Cut words by number, drop fluffed takes said again | Built (`mycut words --cut`, `--retakes`) |
| Keyframes | Position, size, rotation, opacity and volume change over time, with easing, plus ready-made arrivals and exits | Built |
| Speed and ramps | Slow motion, speed ramps, freeze frames, reverse | Built |
| Sound | Detach sound, J and L cuts, markers, music that dips under speech, -14 LUFS loudness on export, your own sounds folder | Built |
| Transitions | Ten styles between main-track clips | Built; timing to beats comes with M4 |
| Screen recording | Record the screen or one window in pieces while Claude drives the Mac, with zooms that follow the cursor | Built (`mycut record`, `clip.follow`) |
| Watching a video | Split into scenes, a still from each, the words said, so Claude can choose | To build (frame differences plus captions) |
| Beat finding | Find beats and hits in music so cuts and effects land on them | To build (from the loudness the helper already measures) |
| Effects Claude invents | Claude writes a new effect as a WGSL shader with settings; MyCut checks it before it runs (DEV-8) | To build (`crates/effects`) |
| Scenes made in code | Titles, charts and motion graphics rendered to clips | Later (Remotion or Motion Canvas) |
| Plans before changes | Claude shows the plan; you approve; it runs as one undo step (AI-5) | Built for the demo recipe (`mycut demo --dry`, `edit.undo_agent`) |
| Demo recipe | "Make a video showing how this works": record in pieces, narrate, polish, export | Built (`mycut-demo` skill, `mycut demo`, `mycut mcp`) |
| Seeing the screen | The app in front as a numbered text map, so Claude drives the Mac without screenshots, moving like a person | Built (`mycut screen`) |
| Posting | Versions sized for WhatsApp, Twitter and TikTok | Built (`mycut export --for`) |

## How we build it

- Tools first, screens second. If Claude can't do it through a tool, it isn't done.
- Every piece works alone and can be tested alone, and Claude chains the pieces.
- Learn from other editors (see `docs/research/open-editors.md`). Copy code only from MIT or similar licences.
- Ask before downloads over about 50 MB (PLT-3).

## Order

1. Keyframes, speed and transitions, so the edits look made, not glued.
2. Voice tool (Pocket TTS) and Whisper captions.
3. Beat finding and "watch a video" (scenes plus stills plus words).
4. Screen recording driven by Claude.
5. Effects Claude writes itself.
6. Recipes that chain all of it: "coding tutorial", "trailer", "TikTok from this video".
