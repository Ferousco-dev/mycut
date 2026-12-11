import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, asFailure, demoSnapshot, findClip, inApp, measure, projectLength, secs, ticks, timecode } from "./api";
import type { Clip, MediaAsset, Snapshot } from "./api";
import { Splitter, useLayout } from "./layout";
import { SourceViewer } from "./source";
import { Icon } from "./controls";
import { ExportSheet } from "./exporter";
import { FilmFilters } from "./films";
import { Browser, LIBRARIES, baseName } from "./library";
import { Viewer } from "./viewer";
import { Inspector } from "./inspector";
import { Timeline } from "./timeline";
import { CommandBar } from "./commandbar";

type Toast = { text: string; error: boolean } | null;

export function App() {
  const [snap, setSnap] = useState<Snapshot | null>(inApp ? null : demoSnapshot());
  const [selected, setSelected] = useState<number | null>(null);
  const [playhead, setPlayhead] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [library, setLibrary] = useState("media");
  const [pps, setPps] = useState(14);
  const [toast, setToast] = useState<Toast>(null);
  const [cmdOpen, setCmdOpen] = useState(false);
  const [preview, setPreview] = useState<MediaAsset | null>(null);
  // The video on screen drives the clock while it plays, so picture and
  // playhead never fight (seeking to catch up is what made playback stutter).
  const master = useRef<{ el: HTMLMediaElement; clip: Clip } | null>(null);
  const { layout, set: setSize, reset: resetSize, style: gridStyle, sideHidden, toggleSide } = useLayout();
  const [exportOpen, setExportOpen] = useState(false);
  const toastTimer = useRef<number>(0);

  const say = useCallback((text: string, error = false) => {
    setToast({ text, error });
    window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), error ? 3200 : 1800);
  }, []);

  const run = useCallback(async (tool: string, args: Record<string, unknown> = {}): Promise<unknown> => {
    if (!inApp) {
      say("This is a preview. Open the MyCut app to edit.", true);
      return null;
    }
    try {
      const out = await api.run(tool, args);
      setSnap(out.state);
      return out.result;
    } catch (e) {
      say(asFailure(e).message, true);
      return null;
    }
  }, [say]);

  // Load, then watch the file for edits from the terminal or an AI tool.
  useEffect(() => {
    if (!inApp) return;
    api.state().then(setSnap).catch((e: unknown) => say(asFailure(e).message, true));
    const timer = window.setInterval(() => {
      api.refresh().then((s) => { if (s) setSnap(s); }).catch(() => undefined);
    }, 1000);
    return () => window.clearInterval(timer);
  }, [say]);

  // Files dropped on the window become media.
  useEffect(() => {
    if (!inApp) return;
    const off = api.onDrop(async (files) => {
      if (files.length === 0) {
        say("MyCut can import video, audio and image files.", true);
        return;
      }
      for (const f of files) {
        const length = await measure(f.path, f.kind);
        await run("media.import", { path: f.path, kind: f.kind, length });
      }
      say(files.length === 1 ? "Imported 1 file" : `Imported ${files.length} files`);
    });
    return () => { off.then((stop) => stop()).catch(() => undefined); };
  }, [run, say]);

  const project = snap?.project ?? null;
  const length = project ? projectLength(project) : 0;
  const fps = project ? project.settings.frame_rate.num / project.settings.frame_rate.den : 30;

  // Playback clock.
  useEffect(() => {
    if (!playing) return;
    let last = performance.now();
    let frame = 0;
    const step = (now: number) => {
      const dt = (now - last) / 1000;
      last = now;
      const m = master.current;
      setPlayhead((p) => {
        const fromVideo = m && !m.el.paused && !m.el.seeking && m.el.readyState >= 2
          ? m.clip.start + (ticks(m.el.currentTime) - m.clip.source_start) / (m.clip.speed || 1)
          : null;
        // Trust the video unless it is plainly on another clip.
        const next = fromVideo !== null && m && (m.clip.speed ?? 1) > 0 && fromVideo >= m.clip.start && Math.abs(fromVideo - p) < ticks(1)
          ? Math.max(p, fromVideo)
          : p + ticks(dt);
        if (next >= length) { setPlaying(false); return length; }
        return next;
      });
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [playing, length]);

  const sel = project ? findClip(project, selected) : null;

  // Read the playhead through a ref, so the library needn't redraw on every frame.
  const playheadRef = useRef(playhead);
  playheadRef.current = playhead;
  const at = useCallback(() => secs(playheadRef.current), []);
  const addMarker = useCallback(async () => {
    await run("marker.add", { at: secs(playhead) });
  }, [run, playhead]);

  const split = useCallback(async () => {
    if (!project) return;
    const target = sel?.clip ?? project.timeline.main.clips.find((c) => c.start < playhead && playhead < c.start + c.duration);
    if (!target) { say("Put the playhead over a clip to split it.", true); return; }
    await run("clip.split", { clip: target.id, at: secs(playhead) });
  }, [project, sel, playhead, run, say]);

  const [cutting, setCutting] = useState(false);
  const [guides, setGuides] = useState(false);
  const cutPauses = useCallback(async () => {
    if (!inApp) { say("Cutting pauses works in the Mac app."); return; }
    setCutting(true);
    say("Listening for pauses…");
    try {
      const out = await api.cutPauses();
      setSnap(out.state);
      say(out.pauses === 0
        ? "No long pauses found."
        : `Cut ${out.pauses} ${out.pauses === 1 ? "pause" : "pauses"}, ${out.seconds.toFixed(1)} s in all. Press ⌘Z to undo.`);
    } catch (e) {
      say(asFailure(e).message, true);
    } finally {
      setCutting(false);
    }
  }, [say]);

  const reverse = useCallback(async (clip: number) => {
    if (!inApp) { say("Reversing works in the Mac app."); return; }
    say("Reversing the clip…");
    try {
      setSnap((await api.reverseClip(clip)).state);
      say("Reversed. The reversed copy has no sound. Press ⌘Z to undo.");
    } catch (e) {
      say(asFailure(e).message, true);
    }
  }, [say]);

  const duck = useCallback(async () => {
    if (!inApp) { say("Ducking works in the Mac app."); return; }
    say("Listening for speech…");
    try {
      const out = await api.duckMusic();
      setSnap(out.state);
      say(out.talk === 0 ? "No speech found, so the music stays as it is." : "Music now dips while someone talks. Press ⌘Z to undo.");
    } catch (e) {
      say(asFailure(e).message, true);
    }
  }, [say]);

  const remove = useCallback(async () => {
    if (selected === null) return;
    if (await run("clip.delete", { clips: [selected] })) setSelected(null);
  }, [selected, run]);

  // Keyboard shortcuts, the CapCut set (docs/DESIGN.md).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement;
      const cmd = e.metaKey || e.ctrlKey;
      const key = e.key.toLowerCase();
      if (cmd && key === "k") { e.preventDefault(); setCmdOpen(true); return; }
      if (cmd && (key === "=" || key === "+")) { e.preventDefault(); setPps((p) => Math.min(80, Math.round(p * 1.4))); return; }
      if (cmd && key === "-") { e.preventDefault(); setPps((p) => Math.max(4, Math.round(p / 1.4))); return; }
      if (cmd && key === "e") { e.preventDefault(); setPlaying(false); setExportOpen(true); return; }
      if (cmd && e.ctrlKey && key === "s") { e.preventDefault(); toggleSide(); return; }
      if (typing || cmdOpen || exportOpen) return;
      if (cmd && key === "z") { e.preventDefault(); void run(e.shiftKey ? "edit.redo" : "edit.undo"); }
      else if (cmd && key === "b") { e.preventDefault(); void split(); }
      else if (e.key === " ") { e.preventDefault(); setPlaying((p) => !p); }
      else if (e.key === "Backspace" || e.key === "Delete") { e.preventDefault(); void remove(); }
      else if (e.key === "ArrowLeft") setPlayhead((p) => Math.max(0, p - ticks(e.shiftKey ? 1 : 1 / fps)));
      else if (e.key === "ArrowRight") setPlayhead((p) => p + ticks(e.shiftKey ? 1 : 1 / fps));
      else if (e.key === "Escape") setSelected(null);
      else if (key === "m" && !cmd) void addMarker();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [run, split, remove, addMarker, cmdOpen, exportOpen, fps, toggleSide]);

  // The library redraws only when what it shows changes, not on every frame of playback.
  const previewId = preview?.id ?? null;
  const browser = useMemo(() => project && (
    <Browser
      library={library}
      project={project}
      onAddMedia={async (m) => {
        if (m.kind === "audio" && project.timeline.audio.length === 0) await run("track.add", { kind: "audio" });
        await run("clip.add", { media: m.id, at: at() });
      }}
      onAddText={() => void run("text.add", { text: "Title", at: at() })}
      onOpen={(m) => { setPlaying(false); setPreview(m); }}
      previewing={previewId}
      panel={{ library, project, sel: findClip(project, selected), run, at, say, setSnap }}
    />
  ), [library, project, selected, run, at, say, previewId]);

  if (!snap || !project) return <div className="window" style={gridStyle} />;

  const lastAgent = snap.history.find((h) => typeof h.author === "object");
  const title = baseName(snap.path);

  return (
    <div className="window" style={gridStyle}>
      {!sideHidden && <Splitter edge="x" label="Resize sidebar" size={layout.side} grow={1}
        at={{ left: layout.side - 3, top: 52, height: `calc(100% - 52px - 34px - ${layout.tl}px)` }}
        onSize={(v) => setSize("side", v)} onReset={() => resetSize("side")} />}
      <Splitter edge="x" label="Resize library" size={layout.browser} grow={1}
        at={{ left: layout.side + layout.browser - 3, top: 52, height: `calc(100% - 52px - 34px - ${layout.tl}px)` }}
        onSize={(v) => setSize("browser", v)} onReset={() => resetSize("browser")} />
      <Splitter edge="x" label="Resize inspector" size={layout.insp} grow={-1}
        at={{ right: layout.insp - 3, top: 52, height: `calc(100% - 52px - 34px - ${layout.tl}px)` }}
        onSize={(v) => setSize("insp", v)} onReset={() => resetSize("insp")} />
      <Splitter edge="y" label="Resize timeline" size={layout.tl} grow={-1}
        at={{ left: 0, right: 0, bottom: layout.tl + 34 - 3 }}
        onSize={(v) => setSize("tl", v)} onReset={() => resetSize("tl")} />
      <header className="bar" data-tauri-drag-region>
        <button className="tbtn" aria-label={sideHidden ? "Show sidebar" : "Hide sidebar"} aria-pressed={!sideHidden}
          title={sideHidden ? "Show sidebar (⌃⌘S)" : "Hide sidebar (⌃⌘S)"} onClick={toggleSide}><Icon id="sidebar" /></button>
        <span className="title" data-tauri-drag-region>
          <b>{title}</b>
          <span>{inApp ? "Saved automatically" : "Preview with sample data"}</span>
        </span>
        <span className="spacer" data-tauri-drag-region />
        <span className="group">
          <button className="tbtn" aria-label="Undo" title="Undo (⌘Z)" onClick={() => void run("edit.undo")}><Icon id="undo" /></button>
          <button className="tbtn" aria-label="Redo" title="Redo (⇧⌘Z)" onClick={() => void run("edit.redo")}><Icon id="redo" /></button>
        </span>
        {lastAgent && typeof lastAgent.author === "object" && (
          <span className="agent"><span className="dot" /><b>{lastAgent.author.agent}</b> is editing</span>
        )}
        <button className="search" onClick={() => setCmdOpen(true)}><Icon id="search" />Find a tool<kbd>⌘K</kbd></button>
        <button className="push" title="Export (⌘E)" onClick={() => { setPlaying(false); setExportOpen(true); }}>Export</button>
      </header>

      <nav className="side" aria-label="Library" hidden={sideHidden}>
        {LIBRARIES.map((g) => (
          <div key={g.group}>
            <h4>{g.group}</h4>
            {g.items.map((it) => (
              <button key={it.id} className="srow" aria-selected={library === it.id} onClick={() => setLibrary(it.id)}>
                <Icon id={it.icon} />{it.label}
                {it.id === "media" && <span className="count num">{project.media.filter((m) => m.kind !== "audio").length}</span>}
                {it.id === "audio" && <span className="count num">{project.media.filter((m) => m.kind === "audio").length}</span>}
              </button>
            ))}
          </div>
        ))}
      </nav>

      {browser}

      {preview
        ? <SourceViewer key={preview.id} asset={preview} fps={fps} icon={(id) => <Icon id={id} />}
            onClose={() => setPreview(null)}
            onAdd={async (from, len) => {
              if (preview.kind === "audio" && project.timeline.audio.length === 0) await run("track.add", { kind: "audio" });
              if (await run("clip.add", { media: preview.id, at: at(), from, length: len })) setPreview(null);
            }} />
        : <Viewer project={project} playhead={playhead} playing={playing} selected={selected} master={master} guides={guides} />}

      <Inspector snap={snap} clip={sel?.clip ?? null} track={sel?.track ?? null} fps={fps} length={length} run={run} playhead={playhead} reverse={reverse} duck={duck} />

      <div className="tools" role="toolbar" aria-label="Timeline tools">
        <button className="tbtn" aria-label={playing ? "Pause" : "Play"} title="Play (Space)" onClick={() => setPlaying((p) => !p)}>
          <Icon id={playing ? "pause" : "play"} />
        </button>
        <span className="tc num" style={{ margin: "0 8px", minWidth: 150 }}>
          <b>{timecode(playhead, fps)}</b> / {timecode(length, fps)}
        </span>
        <span className="sep" />
        <button className="tbtn" aria-label="Split at playhead" title="Split (⌘B)" onClick={() => void split()}><Icon id="split" /></button>
        <button className="tbtn" aria-label="Delete" title="Delete (⌫)" disabled={selected === null} onClick={() => void remove()}><Icon id="delete" /></button>
        <button className="tbtn" aria-label="Safe zones" aria-pressed={guides} title="Show where app buttons cover the video" onClick={() => setGuides((g) => !g)}><Icon id="safe" /></button>
        <button className="tbtn" aria-label="Cut pauses" title="Cut pauses from the speech" disabled={cutting} onClick={() => void cutPauses()}><Icon id="pauses" /></button>
        <span className="spacer" />
        <span className="zoom">
          <button className="tbtn" aria-label="Zoom out" title="Zoom out (⌘−)" onClick={() => setPps((p) => Math.max(4, Math.round(p / 1.4)))}><Icon id="zoomout" /></button>
          <input className="mac" type="range" min={4} max={80} value={pps} aria-label="Timeline zoom"
            style={{ width: 100, ["--fill-pct" as string]: `${((pps - 4) / 76) * 100}%` }}
            onChange={(e) => setPps(Number(e.target.value))} />
          <button className="tbtn" aria-label="Zoom in" title="Zoom in (⌘=)" onClick={() => setPps((p) => Math.min(80, Math.round(p * 1.4)))}><Icon id="zoomin" /></button>
        </span>
      </div>

      <Timeline
        project={project} pps={pps} playhead={playhead} selected={selected}
        onSeek={(t) => { setPlayhead(Math.max(0, t)); }}
        onSelect={setSelected}
        run={run}
      />

      <FilmFilters project={project} />
      {exportOpen && <ExportSheet project={project} length={length} onClose={() => setExportOpen(false)} />}
      {cmdOpen && <CommandBar onClose={() => setCmdOpen(false)} run={run} say={say}
        context={{ clip: selected, at: at() }} />}

      <div className={`toast ${toast ? "show" : ""} ${toast?.error ? "error-toast" : ""}`} role="status">
        {toast && <><Icon id={toast.error ? "eye" : "check"} />{toast.text}</>}
      </div>
    </div>
  );
}
