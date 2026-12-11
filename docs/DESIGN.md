# MyCut design: the CapCut layout, our own look

MyCut uses the layout CapCut users already know. Panels sit where CapCut puts them, so the hands already know where to go. The look (fonts, icons, colours, spacing) is our own. Nothing is copied from CapCut: no icons, images or assets (PLT-6).

Status: first draft from memory of CapCut desktop. Check it against a screenshot of CapCut 9.5 before building the screens.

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

- **Library** (left): a row of icon tabs at the top, a grid of items below. Drag an item to the timeline or click + to add it at the playhead.
- **Player** (centre): the canvas with snap guides and transform handles on the selected clip. Below it: aspect ratio, time, play controls.
- **Inspector** (right): settings for the selected clip, in tabs. Nothing selected shows project settings (size, frame rate, background).
- **Timeline** (bottom, about 40% of the height): the main track is taller and stays gap-free. Overlays above, audio below. Playhead, snapping, thumbnails, waveforms.
- All panels can be resized, and they remember their size.

## What's ours (MyCut only)

- **AI activity**: the top bar shows which AI tools are connected. When one is editing, its changes show up with its name, and "Undo all" for that AI is one click.
- **Command bar**: Cmd+K opens a search over every tool in the registry (DEV-7). Type "split" or "remove silences" and run it. This is also where the small local model will live later.
- **Plan preview**: when an AI sends a batch, the timeline shows the changes as a ghost overlay before they apply.

## Look

- Dark theme first, like most editors, so footage colours read true. Neutral greys, one accent colour for selection and the playhead. No gradients, no glass.
- Font: Satoshi. Numbers and timecodes use tabular figures so they don't jump.
- Icons: Hugeicons. No emoji as icons.
- Dense but calm: small type (12 to 13 px) in panels, larger in the player controls.
- Every control works by keyboard, with visible focus.
- Run the anti-slop-design skill on every screen.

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
