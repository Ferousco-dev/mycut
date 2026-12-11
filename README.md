<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-core-000000?logo=rust&logoColor=white">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white">
  <img alt="TypeScript" src="https://img.shields.io/badge/TypeScript-strict-3178C6?logo=typescript&logoColor=white">
  <img alt="React" src="https://img.shields.io/badge/React-61DAFB?logo=react&logoColor=black">
  <img alt="AVFoundation" src="https://img.shields.io/badge/Export-AVFoundation-555555?logo=apple&logoColor=white">
  <img alt="macOS Apple Silicon" src="https://img.shields.io/badge/macOS-Apple_Silicon-000000?logo=apple&logoColor=white">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-blue"></a>
</p>

<p align="center"><b>Edit videos by hand, or just ask. Everything stays on your Mac.</b></p>

MyCut is a free, CapCut-style video editor for Mac, made for developers. Cut and trim on a timeline like any editor, drive it from the terminal, or let your own AI tool edit for you: "remove the silences", "add captions", "make this 30 seconds". You watch every change happen, and undo takes it back.

Captions and voiceovers run on your own Mac, and MyCut never uploads your videos. If you connect an outside AI tool, it sees only what MyCut sends it: the timeline and, if you allow it, the transcript.

It's my personal tool, built for my own videos. It isn't released or shared.

> **Status:** early. The engine, the tool list, the `mycut` command and a first Mac app work. No export or AI models yet.

## What it does

| | |
|---|---|
| **Timeline** | Import clips, cut, trim, split, change speed and volume, export MP4 |
| **Captions** | Turns speech into captions you can edit, on your Mac |
| **Voiceover** | Type a script, get a voice track |
| **CLI** | `mycut` does everything the app does, from your terminal or scripts |
| **Bring your AI** | Connect Claude Code, Cursor or any MCP tool and let it edit while you watch |
| **Templates and effects** | Make templates, effects and transitions with AI, check and preview them, use them in any video |
| **Undo anything** | Every edit and every screen change, by you or an AI, can be undone |
| **Your choice of models** | Setup shows what your Mac can run. Download only what you want, or skip it all |

## What you need

- A Mac with Apple Silicon (M1 or newer), macOS 14 or newer
- 8 GB of memory to edit, 16 GB to use the agent
- The AI features are optional downloads, from about 100 MB to a few GB each

## For developers

Like connecting an AI to Blender, you can connect one to MyCut. This is the plan:

```bash
mycut import talk.mp4 --track main
mycut silence remove --min 0.4s
mycut captions --style bold-pop
mycut template apply lower-third --at 00:05 --set title="Feranmi"
mycut render talk.mycut -o talk-final.mp4
```

Add `mycut mcp` to your AI tool and it gets the same commands. Every change it makes shows up in the app and can be undone.

Templates are plain folders of JSON and media, with no code inside, so a template can't run anything on your Mac, even one an AI wrote.

Details: **[docs/decisions/0002-cli-agents-templates.md](docs/decisions/0002-cli-agents-templates.md)**.

## Quick start

You need Rust, Node and pnpm.

```bash
git config core.hooksPath .githooks   # turn on the git hooks once
pnpm -C ui install                    # the screens' packages
ui/node_modules/.bin/tauri build --debug --bundles app
open target/debug/bundle/macos/MyCut.app
```

The app opens `~/Movies/MyCut/Untitled.mycut` and saves after every change. Drop videos, audio or photos on the window to import them.

Edit the same project from the terminal, or let Claude Code do it:

```bash
cargo run -p mycut-cli -- tools cut
cargo run -p mycut-cli -- run ~/Movies/MyCut/Untitled.mycut text.add text="Hello" at=2s --as "Claude Code"
```

The open window picks up the change within a second. `sh scripts/check.sh` runs every check, the same as before a push.

## How it's built

One app, one repo. **Rust** does the heavy work (video, export, the models and the agent), **Tauri** turns it into a small Mac app, and **React with strict TypeScript** draws the screens. **Apple's AVFoundation** exports the video on the Mac's hardware. Captions use **whisper.cpp**, voiceovers use the **Kokoro** voice model, and the agent runs on **llama.cpp**, all on your Mac's GPU.

Every edit is a command. The buttons, the CLI and AI tools send the same ones, so an AI can only do what you could do yourself.

```text
mycut/
├── app/          the Mac app shell
├── ui/           the screens (React + TypeScript)
├── cli/          the mycut command and MCP server
└── crates/
    ├── project/  the timeline, edits, undo and saving
    ├── compositor/ draws frames, for preview and export
    ├── templates/ the template format
    ├── media/    import, thumbnails, export
    ├── ai/       captions, voiceover, the agent's model
    ├── agent/    turns a request into edits
    ├── models/   optional downloads
    └── hardware/ checks what your Mac can run
```

More in **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)**. Why Rust: **[docs/decisions/0001-stack.md](docs/decisions/0001-stack.md)**.

## Contributing

Help is welcome, especially from people who edit videos a lot.

1. Read **[RULE.md](RULE.md)**.
2. Create a branch named after the problem: `git switch -c fix/caption-timing-drift`.
3. Commit short and sharp: `feat: add silence removal to the agent`.
4. Push and open a pull request. Never push to `main`.

## Docs

| | |
|---|---|
| [RULE.md](RULE.md) | The project rules (start here) |
| [docs/DESIGN.md](docs/DESIGN.md) | The CapCut-style layout and our look |
| [CHANGELOG.md](CHANGELOG.md) | What changed, and when |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | How MyCut is built, and what's open |
| [docs/decisions/](docs/decisions/) | Decisions and why we made them |
| [docs/research/editor-features.md](docs/research/editor-features.md) | What a video editor needs, and what's in v1 |
| [docs/research/opencut.md](docs/research/opencut.md) | What we learned from OpenCut |
| [docs/research/capcut-under-the-hood.md](docs/research/capcut-under-the-hood.md) | How CapCut works inside |

## License

MIT. Use it, change it, share it. See [LICENSE](LICENSE).
