# 0003: Everything is a tool, effects are shaders, a small local model picks tools

Status: accepted (owner said yes, 2026-12-11)
Date: 2026-12-10

## What we want

- Thousands of tools inside the editor, and AI can use every one of them.
- Not just templates: effects, transitions, animations, text styles, even opening and closing panels.
- Connect Claude (or any AI) and say "make a glitch effect that flickers on the beat", and it builds the effect.
- AI can undo anything it did.
- Later, a very small local model that only knows our "vocabulary": it maps what you say to the right tools. When it doesn't understand, it says so and offers to hand the request to Claude or another AI you have installed.

## Decision

### 1. One tool registry

Every action in MyCut is a **tool** with:

```
id            timeline.split, effect.create, panel.open, captions.generate
title         "Split clip"
words         split, cut, slice, chop, break      (the vocabulary)
inputs        JSON Schema
kind          edit | view | job
```

- **edit** tools change the project. They are commands (ARC-1), saved, and undoable.
- **view** tools change the screen: open or close a panel, zoom the timeline, play, seek, select. They are undoable too, in a separate view history, so "undo" after an AI rearranged your screen puts it back without touching your edits.
- **job** tools run long work: captions, render, background removal. They report progress, can be cancelled, and their result lands as one undoable edit.

The app's buttons, menus and shortcuts call tools. The CLI, MCP and the small model are generated from the same registry (DEV-1). One list, so "thousands of tools" stays one list, not three.

Every AI session's changes are grouped. "Undo everything Claude did" is one action.

### 2. Effects are shaders plus settings, no scripts

An effect is a folder, like templates:

```
glitch-flicker/
  effect.json     name, version, author, license, kind (effect | transition | text-animation | filter)
  params.json     sliders and pickers: intensity 0..1, color, speed
  shader.wgsl     the look, in WGSL (the shader language of our renderer)
  assets/         optional textures or LUTs
  preview.mp4     made by `mycut effect preview`
```

- The shader gets time, beat info, the frame and the params. Movement comes from those plus keyframes, so no scripts are needed.
- WGSL runs only on the GPU. It can't read files or use the network, which makes AI-made and shared effects safe to run.
- `mycut effect check` validates the shader before it ever runs (the wgpu shader compiler does this), and the renderer stops any effect that takes too long on a frame.
- An AI makes an effect by writing these files, running `check`, looking at `preview`, and fixing what's wrong. Claude Code can do this today with no extra work from us.

Transitions, text animations, filters and LUTs use the same package shape with a different `kind`.

### 3. The small local model (later, after v1)

- A tiny model (well under 1 GB) that runs on the Mac. Its only job: read what you typed and pick tools plus their inputs from the registry. It doesn't write essays or think hard.
- The registry's `words` lists are its vocabulary. CapCut's own agent skills work this way: each has a keyword list.
- When it isn't sure, it doesn't guess. It says: "I'm not sure how to do that. Open this in Claude?" and hands the request, with the project context, to an AI you've connected through MCP.
- Speech to text in front of it gives voice commands for free.

We try the cheap version first: match words with simple search over the registry, then add the model only where search falls short.

## Trade-offs

- No scripts in effects means some CapCut effects (3D scenes, particles with logic) are harder to make. Shaders plus keyframes cover most of what people use. If we need more, a WASM sandbox comes later.
- A view history is extra work, but you asked for undo on everything.
- Thousands of tools need good names and words. Each tool's `words` gets reviewed like code.

## Open questions

- Pick the small model after we have the tool registry and real requests to test with.
- Effects and templates share one community library later (decision 0002, part 5).
