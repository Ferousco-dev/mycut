# CapCut under the hood

Looked at on 2026-12-10, CapCut 9.5.0 for Mac (1.9 GB), installed on the owner's Mac.

**How we looked:** read-only. We listed the files inside the app, read its config and skill text files, and read only the *structure* (field names) of the owner's own CapCut projects. We did not decompile anything, and nothing from CapCut is copied into MyCut: no code, shaders, models, effects or assets (see PLT-6).

## What it's built with

| Part | What CapCut uses | What it tells us |
|---|---|---|
| Screens | Qt 6 + QML, plus an embedded Chromium for web panels, plus ByteDance's Lynx UI | Even CapCut mixes native and web screens. Tauri + React is a fair choice |
| Video engine | ByteDance's own "VE" engine (`libVECreator`, `libAGFX`), Metal, plus OpenGL ES through ANGLE | A native GPU engine under the UI. Same as our Rust + wgpu plan |
| Decoding | FFmpeg libraries + dav1d (AV1) + their own H.265 decoder | FFmpeg does the media work, as in our plan |
| Effects | `libEffectPlatform` running "AmazingFeature" packages | See below |
| On-device AI | 66 small models (186 MB) run by their own engine (`bytenn`) | See below |
| Agent | `libdeepagents` + 6 built-in skills as `SKILL.md` files | See below |

## Projects (draft files)

Each project is a folder with `draft_info.json`, a `.bak` copy for recovery, a cover image and small settings files.

```
draft_info.json
  fps, duration, canvas_config (ratio, width, height, background)
  tracks[]          type: video | audio | text | effect
    segments[]      one clip on the timeline
      target_timerange   where it sits on the timeline  {start, duration}
      source_timerange   which part of the source it uses
      material_id        the main thing (a video, a text, an effect)
      extra_material_refs  ids of extra settings: speed, canvas, animation, transition, beats...
      speed, volume, visible, reverse, clip (transform), keyframe_refs
  materials         tables by kind: videos, audios, texts, speeds, canvases,
                    transitions, material_animations, video_effects, beats, loudnesses...
  keyframes
```

**Lessons:**
- **Clip and "material" are separate.** A segment only says *where* and *which part*. Everything about *how it looks* (speed, animation, transition, text style) lives in a shared materials table, linked by id. This makes "apply this to 20 clips" and templates easy: swap the material, keep the timing.
- **Times are whole microseconds.** That doesn't divide evenly at 30 fps (a frame is 33,333.33 µs). OpenCut's 120,000 ticks per second does. We keep ticks.
- **Every clip has a `template_id` and `is_placeholder`.** Templates are normal projects where some clips are marked as slots to replace. Same idea as our `{{slot}}` plan.
- **Text is huge.** One text material has around 140 fields: font, color, stroke, shadow, background box, curved paths, karaoke color, per-word timing for captions, rich text, TTS link. Captions and text styling are a big part of what users touch.
- **Saving keeps a backup** (`draft_info.json.bak`). Crash recovery is mandatory.

## Effects

A CapCut effect is a downloaded package, about 2 MB on average (135 cached effects take 249 MB here):

```
config.json            name, version, link to the feature
amazingfeature/
  main.scene           a small 3D scene graph
  prefabs/, mesh/, rt/ reusable parts, meshes, render targets
  *.vert, *.frag       GLSL shaders
  lua/, *.js           scripts that animate it
  content.json         settings the user can change
```

**Lessons:**
- An effect is **a shader + adjustable settings + optional assets + a little animation logic**. Settings show up in the editor as sliders (`adjust_params` like `effects_adjust_size: 0.48`).
- Effects are downloaded when first used, not shipped in the app. That keeps the app small.
- CapCut runs Lua and JavaScript inside effects. For MyCut, where people and AIs will share effects, we won't run scripts inside effects. Animation comes from keyframes and shader time inputs instead (see decision 0003).

## On-device AI models

Shipped in the app: face and body tracking, hair and head segmentation, background removal (matting), person cutout, object tracking, shot and scene detection, noise reduction (rnnoise), skin retouch, 3D avatar driving, invisible watermark. Bigger generative features (AI images, AI video) run in their cloud.

**Lesson:** a pro editor needs a set of small, fast vision models, not only speech models. Background removal, tracking and scene detection are the ones people use most. Add them to our optional model catalog later.

## The agent and its skills

CapCut ships 6 agent skills as `SKILL.md` files, the same format Claude uses. Each is tiny (300 to 600 bytes) with a name, description, version and a **keyword list**. The skills (translated): find highlights, extract talking points, write a script, detect speakers, understand footage, line up background music with the video.

**Lesson:** this is your "vocabulary" idea, already shipping in CapCut. The keyword list is how the agent matches what the user typed to a skill. A small model doesn't need to know video editing. It needs to pick the right tool from a good vocabulary. See decision 0003.
