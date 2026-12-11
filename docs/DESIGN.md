# MyCut design: the CapCut layout, our own look

MyCut uses the layout CapCut users already know. Panels sit where CapCut puts them, so the hands already know where to go. The look (fonts, icons, colours, spacing) is our own. Nothing is copied from CapCut: no icons, images or assets (PLT-6).

Status: first mockup built: open `design/mockup/editor.html` in a browser. CapCut's home screen was checked on 2026-12-11; its editor screen still needs a side-by-side check.

Rebuild the mockup after editing `design/mockup/index.html`:

```bash
cd design && node build-icons.mjs <path to @hugeicons/core-free-icons>
```

## Direction

**A native Mac app.** MyCut should feel like it belongs next to Final Cut Pro and iMovie: Apple's macOS design rules (the Human Interface Guidelines) in dark appearance, CapCut's layout and tools inside it. Footage is the loudest thing on screen.

This project overrides two of the owner's global design rules (RULE.md UI-M1):
- **Font:** SF Pro, the Mac's system font, not Satoshi. It ships with macOS and the web view gets it through `-apple-system`, so nothing is bundled or downloaded.
- **Materials:** translucent blur is used only where macOS uses it: floating panels like the command bar. It turns off with "Reduce transparency".

| Token | Value | Use |
|---|---|---|
| Surfaces | title bar #2c2c2e · sidebar #29292b · content #1e1e1e · viewer #121212 | macOS dark system colours. Areas are split by black hairlines, as in AppKit |
| Text | white at 86% / 56% / 42% | Label, secondary label, quiet text |
| Fills | white at 8% / 14% / 24% | Fields and wells / buttons / selected segment |
| `--accent` | #0a84ff (systemBlue, dark) | Selection, sidebar icons, the active tool, AI changes |
| `--accent-fill` | #0071e3 | Filled buttons like Export and Apply. White text on it passes AA |
| Playhead | #ff453a (systemRed) | As in Final Cut and Logic |
| Clip colours | blue #27466a video · amber #6a4a1c text · green #1f5236 audio · teal #1d5560 effects | Apple system hues, dimmed |
| Sizes | title bar 52 px · controls 22 px · toolbar buttons 28 px · sidebar rows 28 px | macOS regular control size |
| Radius | 5 px controls · 6 px thumbnails and toolbar buttons · 12 px floating panels | |
| Type | SF Pro 13 px, 11 to 12 px for secondary text, bold for headings, tabular figures for all times | |
| `--spring` | cubic-bezier(.34, 1.32, .64, 1) | Spring with a small overshoot. From stokk `Springs.soft` |
| `--ease` | cubic-bezier(.33, 1, .68, 1) | Ease-out cubic for fades. From stokk `Springs.ease` |
| Durations | 90 press · 180 small · 280 panels · 420 page | Same range stokk uses |

### Mac parts used

- Unified title bar with window buttons, a sidebar toggle, the project name with "Edited just now" under it, then toolbar items.
- A **source-list sidebar** (Library, Looks, Made by you and AI) with blue icons and a grey pill for the selected row, like Finder and Final Cut.
- A **browser column** for the selected library, then the viewer, then an **inspector** with a segmented control and collapsible sections with right-aligned labels.
- macOS sliders (blue fill, white knob), pop-up buttons, push buttons, colour wells.
- The command bar looks and works like Spotlight. The AI plan shows as an inline banner with Skip and Apply.

### Motion (from stokk)

- **Press:** buttons and thumbnails shrink to 0.96 (play to 0.88) for 90 ms.
- **Library change:** new content fades in from scale 1.03 over 420 ms.
- **Command bar:** scales up from 0.96 with the spring over 280 ms.
- **AI plan:** the banner rises in with the spring. Apply turns the striped plan clip into a real clip and shows "Applied. Undo with ⌘Z".
- **Reduce motion** turns every animation off.

### Icons

Hugeicons, stroke 1.5, which sits close to SF Symbols' regular weight. SF Symbols themselves can't be used: Apple licenses them only inside native Apple UI, and the editor's screens are a web view.

## Layout

```
+---------------------------------------------------------------------------------+
| Top bar: project name · undo/redo · AI tools connected · Export                 |
+-----------------+-------------------------------------------+-------------------+
| Library         |                                           | Inspector         |
| tabs:           |               Player                      | for what's        |
|  Media          |     (canvas, safe guides, handles)        | selected:         |
|  Audio          |                                           |  Video / Audio /  |
|  Text           |   ratio · time 00:12:03 / 01:04 · fit     |  Text / Speed /   |
|  Stickers       |   play · step · fullscreen                |  Animation /      |
|  Effects        |                                           |  Adjust           |
|  Transitions    |                                           |                   |
|  Captions       |                                           |                   |
|  Filters        |                                           |                   |
|  Adjust         |                                           |                   |
|  Templates      |                                           |                   |
+-----------------+-------------------------------------------+-------------------+
| Toolbar: select · split · delete · freeze · reverse · crop · ... · zoom slider  |
+---------------------------------------------------------------------------------+
| Timeline                                                                        |
|   overlay tracks (text, stickers, picture in picture, effects)                  |
|   MAIN TRACK (taller, with cover thumbnail at the left)                         |
|   audio tracks                                                                  |
+---------------------------------------------------------------------------------+
```

- **Library** (left): a sidebar list of libraries, and a browser column with a grid of items. Drag an item to the timeline or click + to add it at the playhead.
- **Player** (centre): the canvas with snap guides and transform handles on the selected clip. Below it: aspect ratio, time, play controls.
- **Inspector** (right): settings for the selected clip, in tabs. Nothing selected shows project settings (size, frame rate, background).
- **Timeline** (bottom, about 40% of the height): the main track is taller and stays gap-free. Overlays above, audio below. Playhead, snapping, thumbnails, waveforms.
- All panels can be resized, and they remember their size.

## What's ours (MyCut only)

- **AI activity**: the top bar shows which AI tools are connected. When one is editing, its changes show up with its name, and "Undo all" for that AI is one click.
- **Command bar**: Cmd+K opens a search over every tool in the registry (DEV-7). Type "split" or "remove silences" and run it. This is also where the small local model will live later.
- **Plan preview**: when an AI sends a batch, the timeline shows the changes as a ghost overlay before they apply.

## Look

- Dark appearance first, so footage colours read true. A light appearance can follow macOS later.
- Every control works by keyboard, with visible focus.
- Run the anti-slop-design skill on every screen, with UI-M1 taking priority.

## Keyboard (CapCut-like defaults, all changeable)

| Key | Action |
|---|---|
| Space | Play / pause |
| J K L | Back, pause, forward |
| ← → | Step one frame |
| Cmd+B | Split at playhead |
| Delete | Delete selection |
| Cmd+Z / Cmd+Shift+Z | Undo / redo |
| Cmd+K | Command bar |
| Cmd + / Cmd - | Zoom timeline |
| N | Snapping on/off |
