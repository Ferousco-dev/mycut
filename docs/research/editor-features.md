# What a video editor needs

Researched on 2026-12-10, from CapCut's own pages, third-party reviews, and what Premiere, Resolve, Final Cut, Shotcut and Kdenlive all share. Where sources disagreed, it says so. Sources at the bottom.

Legend: **V1** = first version (the 2 weeks). **Next** = soon after. **Later** = after that. "CapCut Pro" means CapCut charges for it, so it's a chance for a free tool to stand out.

## 1. The must-haves every serious editor has

| Feature | When |
|---|---|
| Multiple video and audio tracks; lock, mute, hide per track | V1 |
| Main track that closes gaps (CapCut style), snapping to playhead and clip edges, timeline zoom | V1 |
| Split, trim, delete, ripple delete, move | V1 |
| Thumbnails and audio waveforms on clips | V1 |
| Full undo and redo, with a history list | V1 |
| Autosave, backup copy, crash recovery | V1 |
| Keyboard shortcuts, J/K/L playback, frame step | V1 |
| Transform on every clip: position, scale, rotate, crop, opacity, flip | V1 |
| Speed change, freeze frame, reverse | Next |
| Keyframes with easing | Next |
| Detach audio from video (for J and L cuts) | Next |
| Markers with notes and colors | Next |
| Media bin with search; relink missing media | Next |
| Proxies (small copies of big files for smooth editing) and a render cache | Next |
| Audio: volume, fades, keyframes, loudness meter, normalize | Next |
| Basic color: exposure, contrast, saturation, temperature; LUT import (.cube) | Next |
| Roll, slip and slide edits; insert and overwrite; in and out points | Later |
| Scopes: waveform, vectorscope, histogram | Later |
| Export queue and background rendering | Later |
| Exchange formats: EDL, XML, OpenTimelineIO (CapCut has none, developers will love it) | Later |

## 2. What CapCut adds on top

**Editing:** speed curves (presets and custom), masks (line, circle, rectangle, heart, star, with feather), chroma key, picture in picture, blend modes, stabilization, auto reframe for other aspect ratios (Pro).

**Text and captions:** auto captions (Pro on desktop), caption editing, bilingual captions, SRT import and export, karaoke captions with word highlight, text styles (font, stroke, shadow, background box, curved text), text in, out and loop animations, text to speech.

**Audio:** beat detection and beat markers, noise reduction (Pro), voice changer, vocal isolation (Pro), extract audio, music and sound effect library, voiceover recording.

**Look:** effects, body effects, filters, transitions, stickers, in/out/combo animations for clips, text and stickers. Color: HSL, curves, color wheels, saved presets.

**AI (almost all Pro):** background removal, long video to shorts, script to video, avatars, face and body retouch, upscaling, remove filler words and silences, relight, AI music and images. New in 2026: AI video generation (Aug) and **EditPilot** (Oct), which edits the timeline from plain-language requests on desktop. So CapCut now has its own AI editing, but it's closed, paid and cloud-based. MyCut's angle is open, local and connectable to your own AI.

**Templates:** a locked project where video, image and text clips are marked as slots to replace. Effects, timing, transitions and music stay fixed.

**Export:** 480p up to 4K and 8K, 24 to 60 fps, H.264 or HEVC, MP4 or MOV, bitrate presets or custom, HDR options, audio-only, GIF, captions as SRT/TXT.

**Project:** aspect ratios 16:9, 9:16, 1:1, 4:3, 3:4, 21:9, 2.35:1 and custom; canvas background as color, blur or image.

## 3. MyCut's first version, in one list

V1 must be small enough for 2 weeks:

1. Import video, audio and images; thumbnails and waveforms
2. Timeline: main track + overlay tracks + audio tracks; split, trim, move, delete, ripple, snapping, zoom
3. Transform, opacity, volume, fades
4. Text clips with basic style
5. Preview that plays smoothly; export MP4 (H.264/HEVC, up to 4K, 24 to 60 fps)
6. Aspect ratio and canvas background
7. Undo/redo, autosave, crash recovery
8. Tool registry + `mycut` CLI + `mycut mcp` (the thing that makes MyCut different)
9. Captions from speech (local whisper), with SRT export
10. Effects and templates as packages, with `check` and `preview`, plus a handful of built-in ones

Everything else in this file goes to Next or Later.

## Not verified

- Exact free vs Pro split in CapCut: sources disagree.
- Whether CapCut stabilization and auto ducking are free.
- CapCut's exact HDR export options.

## Sources

- capcut.com/resource/capcut-standard-vs-pro
- capcut.com/newsroom/capcut-world-la
- capcut.com/tools/edit-pilot
- capcut.com/resource/seedance-2-5-is-now-on-capcut-pc
- Third-party reviews: pixflow.net, vidpros.com, fluxnote.io
- Draft format: github.com/GuanYixuan/pyJianYingDraft (Apache-2.0), github.com/sun-guannan/CapCutAPI (Apache-2.0)
- Our own look inside CapCut: [capcut-under-the-hood.md](capcut-under-the-hood.md)
