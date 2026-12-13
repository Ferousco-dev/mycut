


<p align="center">
  <a href="docs/media/demo.mp4"><img alt="Watch the demo: Claude makes a folder, drags it onto VS Code, writes a Go program and runs it, all narrated" src="docs/media/demo.jpg" width="900"></a>
</p>
<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-core-000000?logo=rust&logoColor=white">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white">
  <img alt="TypeScript" src="https://img.shields.io/badge/TypeScript-strict-3178C6?logo=typescript&logoColor=white">
  <img alt="AVFoundation" src="https://img.shields.io/badge/Export-AVFoundation-555555?logo=apple&logoColor=white">
  <img alt="macOS Apple Silicon" src="https://img.shields.io/badge/macOS-Apple_Silicon-000000?logo=apple&logoColor=white">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-blue"></a>
</p>

<p align="center"><b>A video editor your coding agent can use. Everything stays on your Mac.</b></p>

<p align="center"><a href="docs/media/demo.mp4">▶ Watch the 57-second demo</a>. Nobody touched the mouse: Claude Code drove the Mac, recorded it, narrated it in the owner's voice and edited it with MyCut.</p>

MyCut is a local video editor for Apple Silicon Macs. You can cut on a timeline like any editor, drive it from the terminal, or hand it to Claude Code (or any MCP tool) and ask for a demo video. The agent sees the screen as text, moves the pointer like a person, records in pieces, speaks the narration, adds captions and music, and exports versions sized for WhatsApp, X and TikTok. Every change it makes shows up in the app, and one undo takes it back.

Nothing is uploaded. Captions, voice and export all run on your Mac.

> **Status:** early, and built for one person's videos first. It works end to end, with rough edges. Issues and pull requests are welcome.

## What it does

| | |
|---|---|
| **Timeline** | Cut, trim, split, speed ramps, freeze frames, keyframes, ten transitions, text, stickers, film looks |
| **Sound** | Music that dips under speech, J and L cuts, pause removal, loudness evened to -14 LUFS |
| **Captions** | Speech to captions with Apple's recogniser or Whisper, word by word (karaoke or pop), SRT out |
| **Voice** | Type a line and it's spoken in your own cloned voice, with [Pocket TTS](https://pypi.org/project/pocket-tts/) |
| **Edit by transcript** | Cut words by number, drop a fluffed take you said again |
| **Screen recording** | Record the screen or a window in pieces, with zooms that follow the cursor where you want them |
| **Screen as text** | `mycut screen` turns the app in front into a short numbered map, so an agent can drive the Mac without screenshots |
| **Export** | MP4 through Apple's AVFoundation, plus versions for WhatsApp, X and TikTok |
| **CLI and MCP** | `mycut` does everything the app does. `mycut mcp` gives the same tools to Claude Code or any MCP client |

## Set up

You need:

- A Mac with Apple Silicon, macOS 14 or newer
- Xcode or its command line tools (`xcode-select --install`), for the Swift export helper
- [Rust](https://rustup.rs)
- [Node](https://nodejs.org) and [pnpm](https://pnpm.io), only for the app

```bash
git clone https://github.com/Ferousco-dev/mycut.git
cd mycut
cargo install --path cli          # puts `mycut` on your PATH
pnpm -C ui install                # the app's screens
```

Optional extras, each found where you installed it:

| For | Install | Where MyCut looks |
|---|---|---|
| Your own voice | [Pocket TTS](https://pypi.org/project/pocket-tts/) in a virtualenv | `~/Desktop/AI Models/pocket-tts`, or set `MYCUT_POCKET_TTS`. Put a short recording of yourself there as `my_voice.m4a` |
| Whisper captions | `brew install whisper-cpp` and a `ggml-base.bin` model | `MYCUT_WHISPER` and `MYCUT_WHISPER_MODEL` |

Without them, captions use Apple's own speech recognition and voice is skipped.

## Run the app

```bash
ui/node_modules/.bin/tauri build --bundles app
open target/release/bundle/macos/MyCut.app
```

It opens `~/Movies/MyCut/Untitled.mycut` and saves after every change. Drop videos, audio or photos on the window to import them. To open another project:

```bash
open target/release/bundle/macos/MyCut.app --args ~/Movies/MyCut/talk.mycut
```

The app watches the file, so edits from the CLI or an agent show up within a second.

## Run the CLI

```bash
mycut new talk.mycut
mycut tools                                  # every editing tool, with its words
mycut run talk.mycut media.import path=~/Movies/talk.mov kind=video length=42s
mycut run talk.mycut clip.add media=1 at=0s
mycut captions talk.mycut                    # captions from the speech
mycut run talk.mycut captions.style animate=pop
mycut quiet talk.mycut                       # cut the silences
mycut export talk.mycut --for whatsapp,twitter,tiktok
```

Making a narrated screen demo by hand:

```bash
mycut record start demo.mycut                # record the screen
mycut screen                                 # the app in front, as a numbered map
mycut screen click 12                        # glide to thing 12 and click it
mycut screen type "hello"                    # type at a person's pace
mycut record stop
mycut narrate demo.mycut "What happens in this piece, in a sentence or two."
mycut demo demo.mycut --title "Hello" --dry  # see the finishing pass, then run it without --dry
mycut export demo.mycut --for whatsapp
```

`mycut --help` and `mycut <command> --help` list everything.

## Use it from Claude Code

```bash
claude mcp add mycut -- mycut mcp
```

Then ask: *"make a video showing how to set up a Go project in VS Code"*. The [`mycut-demo` skill](.claude/skills/mycut-demo/SKILL.md) in this repo is the recipe Claude follows, with [a guide to getting around macOS](.claude/skills/mycut-demo/macos.md). Recording and driving the Mac need two permissions for the app that runs `mycut`: Screen Recording, and Accessibility. macOS asks the first time.

## How it's built

Rust does the work, Tauri makes the Mac app, and React with strict TypeScript draws the screens. Apple's AVFoundation exports the video through a small Swift helper, `mycut-av`, built with `swiftc` when you build the Rust code. There's no FFmpeg and no Python inside MyCut.

Every edit is a command. The buttons, the CLI and AI tools send the same ones, so an AI can only do what you could do yourself, and undo works the same for all of them.

```text
mycut/
├── app/            the Mac app (Tauri)
├── ui/             the screens (React + TypeScript)
├── cli/            the mycut command and MCP server
├── .claude/skills/ the demo-video recipe for Claude
└── crates/
    ├── time/       integer time, 120,000 ticks a second
    ├── project/    the timeline, edits, undo and saving
    ├── tools/      every action, its words and settings
    ├── media/      export, captions, voice, recording, the screen map
    ├── library/    open music, sound effects, stickers and looks
    └── ...         compositor, templates, effects, models, hardware
```

More in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), with the decisions in [docs/decisions](docs/decisions).

## Contributing

1. Read [RULE.md](RULE.md).
2. Turn on the git hooks once: `git config core.hooksPath .githooks`.
3. Branch from `main` and name it after the problem: `fix/caption-timing-drift`.
4. `sh scripts/check.sh` runs every check (format, lints, tests), the same as before a push.
5. Open a pull request.

## License

MIT. See [LICENSE](LICENSE).
