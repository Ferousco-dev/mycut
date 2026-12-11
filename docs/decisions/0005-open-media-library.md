# 0005: Open-licence music, sound effects, stickers and film looks

Status: accepted (owner chose the sources and "free for any use", 2026-12-11)
Date: 2026-12-11

## What we wanted

The Audio, Stickers and Filters pages had nothing in them until you dropped your own files. The owner asked for open-source media to search right in the app.

## Decision

- **Music**: Jamendo, searched through the Openverse API (no key, 100 searches a minute).
- **Sound effects**: Freesound, through Openverse.
- **Stickers**: OpenMoji 15.1.0 (CC BY-SA 4.0). The list (about 2 MB) is downloaded once; each sticker is about 12 KB.
- **Film looks**: 14 CC0 colour tables from `scernst13/HaldCLUT-Cube-Files`, pinned to commit `5efa3aa`. Each downloads once, about 1 MB, the first time it is used.
- Only CC0, CC BY and CC BY-SA, so anything found can go in a video you post or earn from.
- Downloads go through the Swift helper (Apple's networking), so no new Rust dependency. https only, no redirects, a size limit, and only hosts in `crates/library` `HOSTS`.
- The app only downloads what a search returned to the screens (`Offered` in `app/src/main.rs`).
- Each file's credit is saved in the project (`MediaAsset.credit`), shown in the inspector, and written to "<video> credits.txt" next to every export that uses it.
- Searches send the words you type to Openverse. Nothing else about you or your project leaves the Mac.

## What it changes

- MyCut now goes online, but only when you search or add something on these pages.
- The preview draws film looks with an SVG colour table along the grey axis, close to the export but not exact. The export uses the full 3D table in Core Image.
