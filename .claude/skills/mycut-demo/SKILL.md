---
name: mycut-demo
description: Make a demo or walkthrough video of a feature or workflow with MyCut. Use when asked to "make a video showing how X works", "record a demo", "walk through this feature on video", or to film what you just built. You see the Mac as a text map, drive it the way a person presents, record it in pieces, narrate in the owner's voice, and edit it with your own choices, all from the `mycut` CLI.
---

# Making a demo video

You drive the Mac, MyCut records it, and you narrate and edit it. The person gets a video they'd be happy to show others. Everything runs from the CLI; nothing needs the MyCut window.

`mycut` is `target/debug/mycut` in the MyCut repo (or `cargo run -q -p mycut-cli --`). The same commands are MCP tools when the `mycut` server is connected.

## There is no template

Each video is yours to direct. Read the person's request and decide what this video needs: its length, pace, mood, how pieces meet, whether there's music, whether a title helps, how captions look. A quick bug-fix clip and a launch walkthrough should not look alike. Do what the person asked for even when it differs from anything here. The steps below are tools, not a recipe.

Zoom is one of those tools, not a default. Zoom only when something is too small to read at full size, like a tiny button, a line of code, or a setting in a long list. A wide view is often better: it shows where things are.

## 1. Plan the story, then get an OK

Write the beats: one piece of footage per beat, each with a passage of narration. Talk the way a person shows a friend something, in whole sentences that flow ("Okay, so this is the settings page. The one we want is down here, under Sound."), not labels ("Settings page."). For each beat, also note what you'll do on screen and any edit you have in mind.

Show the person the beats and wait for their OK. Recording moves their mouse and shows their screen.

## 2. See the screen as text

Read `macos.md` next to this file before driving the Mac: how to reach the desktop from a full-screen app, make folders, use the Dock, and set up VS Code and Terminal for a clean recording.


```bash
mycut screen                    # the app in front
mycut screen --app Safari       # another app
```

You get a short numbered map: `- [12] button "Export" @840,52`. Act on the numbers. Don't take screenshots to find things; the map is faster and cheaper. Pictures on screen come with a cut-out file (`(picture: /…/20.png)`). Open one only when you need to say what's in it. Read the map again after anything changes the screen, since the numbers change. An empty map means the app doesn't support accessibility; only then look at a screenshot.

## 3. Present like a person

Viewers follow the pointer, so move it the way a calm presenter does:

```bash
mycut screen point 12           # glide there and rest
mycut screen circle 12          # circle it: "look here"
mycut screen click 12           # glide, then click
mycut screen click 12 --double
mycut screen drag 7 31          # press on 7, carry it to 31, let go
mycut screen type "hello"       # human typing pace
mycut screen key cmd+s
mycut screen scroll 30 5        # smooth scroll at thing 30; -5 goes up
```

- Point at a thing before you talk about it, then rest on it. Don't click the instant you arrive.
- Circle small things the viewer might miss. Don't circle what's already obvious.
- One move at a time, with a short pause between (`--rest` sets it). No jumping around.
- Leave the pointer still while explaining. A wandering pointer pulls the eye.
- Type for real at human pace. Never paste long text on camera.

## 4. Record each beat as its own piece

```bash
mycut new demo.mycut                     # once, in a folder the person picks
mycut record start demo.mycut            # the whole display; --window <id> for one window (mycut record windows)
# ...do the beat with mycut screen...
mycut record stop --as claude
```

- Each `stop` puts the piece at the end of the main track.
- A piece went wrong? Record it again and delete the bad clip: `mycut run demo.mycut clip.delete clips=<id>`.

## 5. Narrate

One passage per piece, in order:

```bash
mycut narrate demo.mycut "First passage..." "Second passage..." "Third..." --as claude
```

Each passage is spoken in one go in the owner's cloned voice, with long pauses shortened, and each piece is slowed, sped up or trimmed to fit its passage. `--voice alba` uses a built-in voice. For a single extra line, use `mycut voice demo.mycut "..." --at 12s`.

To fix a fluffed line, delete that voice clip and narrate it again. Don't use `mycut words --retakes` here: it cuts time from every track, footage included.

## 6. Edit with your own choices

All the editing tools are open to you (`mycut tools` lists them): speed ramps, freeze frames, transitions, text, stickers, film looks, keyframes, sound effects, music. Pick what serves this video.

`mycut demo` is a quick finishing pass you can tailor:

```bash
mycut demo demo.mycut --dry                                  # see the plan
mycut demo demo.mycut --title "Search in MyCut" --join push_left --zoom 5 --words pop
```

- `--zoom 5,7` zooms only those clips onto the cursor. Leave it out for no zooms.
- `--join` is a transition: dissolve, dip_black, dip_white, slide_left, slide_right, push_left, push_right, zoom, wipe_left, wipe_right, or `none` for cuts.
- `--words` is karaoke, pop, or none for plain captions.
- Music from the open library: `mycut library search music calm piano`, then `mycut library add demo.mycut music calm piano --pick 2 --as claude`. `mycut demo` lowers it under the voice.

The pass runs under the name `polish`, so `mycut run demo.mycut edit.undo_agent name=polish` takes it back without touching recordings or narration.

## 7. Export and check

```bash
mycut export demo.mycut --for whatsapp,twitter,tiktok
```

`--for` also makes a version for each place it'll be posted: WhatsApp (720p, under 16 MB so it isn't squeezed again; tell the person to send it in HD), Twitter (1080p) and TikTok (1080 by 1920, the video fitted in the middle over a soft blur). Respect any length the person gives.

Watch your own work before saying it's done:

- Pull a few frames with ffmpeg and look at them. Is what matters visible? Are captions readable?
- `mycut words demo.mycut` should read like your script.
- Listen for long silences: `ffmpeg -i demo.mp4 -af silencedetect=n=-40dB:d=0.8 -f null -`.
- Tell the person what you checked and what you didn't.

`mycut srt demo.mycut` saves captions for video sites.
