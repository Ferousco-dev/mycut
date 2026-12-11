# 0002: Developers drive MyCut from a CLI, AI agents connect over MCP, templates are data

Status: accepted (owner said yes, 2026-12-10)
Date: 2026-12-10

## What we want

MyCut is for developers first. Like people connect Claude to Blender and let it build scenes, they should connect their own AI tools (Claude Code, Cursor, scripts) to MyCut and let them edit. And they should make templates with AI, use them, and later share them with everyone.

## Decision

### 1. One engine, three doors

```
        CapCut-style app        mycut CLI         AI agents (MCP)
               \                    |                   /
                \                   |                  /
                 +------ same commands, same undo ----+
                                    |
                              MyCut engine
```

- The app, the CLI and AI agents all send the same commands (ARC-1). Anything one can do, the others can.
- **Live mode:** when the app is open, the CLI and agents edit the open project and you watch it change. Each change shows who made it ("Claude Code split 3 clips") and can be undone.
- **Headless mode:** with the app closed, the CLI loads the engine itself. Good for scripts and batch renders.

### 2. The CLI: `mycut`

Planned commands (names may change):

```bash
mycut open talk.mycut                 # open in the app
mycut import clip.mp4 --track main
mycut cut --from 00:12 --to 00:15
mycut captions --style bold-pop       # needs the speech model
mycut silence remove --min 0.4s
mycut template new lower-third        # start a template folder
mycut template check ./lower-third    # validate it
mycut template preview ./lower-third --set title="Hi"
mycut template apply lower-third --at 00:05 --set title="Feranmi"
mycut render talk.mycut -o out.mp4
mycut mcp                             # run as an MCP server for AI tools
mycut schema                          # print every command as JSON Schema
```

Every command takes `--json` and prints JSON, so scripts and agents can read results.

### 3. How agents connect

- `mycut mcp` is an MCP server. You add it to Claude Code, Cursor or any MCP client once.
- Its tools are generated from the same command schema, so they never drift from the app.
- The app listens on a Unix socket in `~/Library/Application Support/MyCut/`, readable only by your user. No network port. A new client must be approved once in the app ("Allow Claude Code to edit this project?").

This also means **v1 doesn't need a built-in agent.** Developers bring their own (Claude Code etc.) through MCP. The local agent model becomes a later add-on for people without one.

### 4. Templates are data, not code

A template is a folder:

```
lower-third/
  template.json    name, version, author, license, size, duration
  inputs.json      what the user fills in: title (text), logo (image), color
  timeline.json    tracks and elements, using {{title}} style slots
  assets/          fonts, images, sounds
  preview.mp4      optional, made by `mycut template preview`
```

- It uses the same timeline format as projects, so anything you can build in the editor can become a template ("Save selection as template").
- **No code inside templates.** Only JSON and media. A downloaded template can't run anything on your Mac, which is what makes a community library safe later.
- AI makes templates the easy way: the agent reads `mycut schema`, writes the JSON, runs `mycut template check`, looks at the preview, fixes it.
- Animated templates use keyframes and effects from the engine. If people need more power later, we add scripted templates that run in a WASM sandbox. Not in v1.

### 5. Community library (later)

Not in the first version. Designed so it fits later:
- Each template is a versioned package with a license and a hash.
- Upload, review, then publish. Downloads are checked by hash, like models (AI-3).
- `mycut template install <name>` and a browse panel in the app.

## Trade-offs

- A CLI and MCP server from day one is more work in week 1, but it's the thing that makes MyCut different.
- No code in templates limits what they can do. We take safety over power for now.
- OpenCut's rewrite plans an MCP server and headless mode too (see docs/research/opencut.md). We stand out with local models, AI-made templates and a Mac-first CapCut feel.

## Open questions

- Should the community library be free to publish to, or reviewed? Decide before building it.
- Import from other editors: OpenTimelineIO (Apache-2.0) could bring in Premiere, Resolve and Final Cut timelines. Later.
