# 0006: Use the voice and speech tools already on the owner's Mac

Status: accepted (owner, 2026-12-11: "edit the rules we can use pythons pls use what we've installed")
Date: 2026-12-11

## What we wanted

Claude should narrate demo videos in the owner's own cloned voice. Pocket TTS does that offline, but it runs on Python, and decision 0001 said no Python in the app.

## Decision

- MyCut may run programs the owner installed, as outside programs: Pocket TTS (Python, in `~/Desktop/AI Models/pocket-tts`) and `whisper-cli` with `~/Desktop/AI Models/ggml-base.bin`.
- MyCut never bundles Python or installs packages. It calls the program by a fixed path, with arguments, never through a shell.
- Each path can be changed with an environment variable (`MYCUT_POCKET_TTS`, `MYCUT_WHISPER`, `MYCUT_WHISPER_MODEL`).
- Every such tool is optional (AI-2). When it is missing, the command says where it looks and what to install.
- MyCut never reads the tool's own files, such as its model cache or tokens.
- Pocket TTS checks online that its model files are current each time it runs (a few KB). Its offline mode fails with the owner's cache, so MyCut leaves that check on. The model itself is not downloaded again.

## What it changes

- 0001's "No Python in the shipped app" now means no Python inside MyCut itself. MyCut is a personal tool that is never released, so depending on the owner's installs is fine.
- If MyCut is ever shared, these become optional extras the person installs themself.
