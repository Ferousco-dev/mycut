# What to learn from open-source editors

Checked on GitHub 2026-12-11. MIT code can be reused with credit. GPL and AGPL code is for reading only: copying it would put MyCut under that licence (AI-6).

| Project | Licence | What to learn |
|---|---|---|
| OpenCut | MIT | CapCut-style timeline and screens. Its tick time base is already in `crates/time`. Notes in `opencut.md`. |
| MakeMyClip editor | MIT | Made for Claude Code over MCP: silence and repeat removal, zooms, captions. Closest to our agent side; reuse ideas and small pieces freely. |
| capcut-cli | MIT | Silence cuts (done), safe zones (done), ripple captions, speaker captions, long video to shorts. |
| Motion Canvas | MIT | Animation made in code: scenes, easing, timing. A free choice for "scenes made in code". |
| OpenChatCut | AGPL-3.0 | Chat-driven editing on a real multi-track timeline: how it plans edits and shows them. Read only. |
| Kdenlive | GPL-3.0 | The full list of standard features: keyframes, transitions, masks, proxies, effects. Read only. |
| Shotcut (MLT) | GPL-3.0 | Filters, keyframe types, speed ramps, audio tools. Read only. |
| Olive | GPL-3.0 | Node-based effects and colour. No updates since 2024. Read only. |
| OpenShot | Own licence | Simple workflows. Python, read only. |
| Remotion | Own licence | Video from React code. Free for one person, paid for companies. |
| Kimu | Unclear | "Copilot" editing ideas. Read only until its licence is clear. |

Read through the GitHub API or single files, not full clones, to save data (PLT-3).
