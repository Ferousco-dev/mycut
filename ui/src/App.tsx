import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import {
  TICKS, api, asFailure, authorName, allTracks, demoSnapshot, fadeAlpha, findClip, inApp, lookCss,
  measure, mediaUrl, projectLength, secs, textCss, ticks, timecode,
} from "./api";
import type { Clip, MediaAsset, Project, Snapshot, Tool, Track } from "./api";
import { Splitter, useLayout } from "./layout";
import { SourceViewer } from "./source";
import { Icon, Section, Slider } from "./controls";
import { ExportSheet } from "./exporter";
import { Panel } from "./panels";
import { CaptionStyle, TextStyleRows } from "./textstyle";
import { OnlineSearch } from "./online";
import { FilmFilters } from "./films";
import type { PanelProps } from "./panels";


const LIBRARIES: { group: string; items: { id: string; label: string; icon: string }[] }[] = [
  { group: "Library", items: [
    { id: "media", label: "Media", icon: "media" },
    { id: "audio", label: "Audio", icon: "audio" },
    { id: "text", label: "Text", icon: "text" },
    { id: "captions", label: "Captions", icon: "captions" },
  ] },
  { group: "Looks", items: [
    { id: "effects", label: "Effects", icon: "effects" },
    { id: "transitions", label: "Transitions", icon: "transitions" },
    { id: "filters", label: "Filters", icon: "filters" },
    { id: "adjust", label: "Adjust", icon: "adjust" },
    { id: "stickers", label: "Stickers", icon: "sticker" },
  ] },
  { group: "Made by you and AI", items: [{ id: "templates", label: "Templates", icon: "templates" }] },
];

const baseName = (path: string) => (path.split("/").pop() ?? path).replace(/\.[^.]+$/, "");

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
          ? m.clip.start + ticks(m.el.currentTime) - m.clip.source_start
          : null;
        // Trust the video unless it is plainly on another clip.
        const next = fromVideo !== null && m && fromVideo >= m.clip.start && Math.abs(fromVideo - p) < ticks(1)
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

  const at = () => secs(playhead);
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
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [run, split, remove, cmdOpen, exportOpen, fps, toggleSide]);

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

      <Browser
        library={library}
        project={project}
        onAddMedia={async (m) => {
          if (m.kind === "audio" && project.timeline.audio.length === 0) await run("track.add", { kind: "audio" });
          await run("clip.add", { media: m.id, at: at() });
        }}
        onAddText={() => void run("text.add", { text: "Title", at: at() })}
        onOpen={(m) => { setPlaying(false); setPreview(m); }}
        previewing={preview?.id ?? null}
        panel={{ library, project, sel, run, at, say, setSnap }}
      />

      {preview
        ? <SourceViewer key={preview.id} asset={preview} fps={fps} icon={(id) => <Icon id={id} />}
            onClose={() => setPreview(null)}
            onAdd={async (from, len) => {
              if (preview.kind === "audio" && project.timeline.audio.length === 0) await run("track.add", { kind: "audio" });
              if (await run("clip.add", { media: preview.id, at: at(), from, length: len })) setPreview(null);
            }} />
        : <Viewer project={project} playhead={playhead} playing={playing} selected={selected} master={master} guides={guides} />}

      <Inspector snap={snap} clip={sel?.clip ?? null} track={sel?.track ?? null} fps={fps} length={length} run={run} />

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

/** Music and sound effects found online, free for any use. */
function OnlineAudio({ panel, onAddMedia }: { panel: PanelProps; onAddMedia: (m: MediaAsset) => void | Promise<void> }) {
  const [shelf, setShelf] = useState<"music" | "effects">("music");
  return (
    <>
      <div className="seg shelf-seg" role="tablist" aria-label="Kind of sound">
        <button role="tab" aria-selected={shelf === "music"} onClick={() => setShelf("music")}>Music</button>
        <button role="tab" aria-selected={shelf === "effects"} onClick={() => setShelf("effects")}>Sound effects</button>
      </div>
      <OnlineSearch key={shelf} shelf={shelf} setSnap={panel.setSnap} say={panel.say}
        onAdded={async (media, found) => {
          await onAddMedia({ id: media, path: found.title, kind: "audio", duration: found.seconds === null ? null : ticks(found.seconds) });
          panel.say(`Added "${found.title}" at the playhead. Its credit is saved with the project.`);
        }} />
    </>
  );
}

function Browser(props: {
  library: string; project: Project;
  onAddMedia: (m: MediaAsset) => void | Promise<void>; onAddText: () => void;
  onOpen: (m: MediaAsset) => void; previewing: number | null;
  panel: PanelProps;
}) {
  const { library, project } = props;
  const label = LIBRARIES.flatMap((g) => g.items).find((i) => i.id === library)?.label ?? "";
  let body;
  if (library === "media" || library === "audio") {
    const items = project.media.filter((m) => (library === "audio") === (m.kind === "audio"));
    body = (
      <>
        {items.length === 0 && library === "media" && (
          <div className="dropzone"><b>Drop videos and photos here</b><br />or anywhere on the window.</div>
        )}
        {library === "audio" && <OnlineAudio panel={props.panel} onAddMedia={props.onAddMedia} />}
        {library === "audio" && items.length > 0 && <h3 className="shelf-head">Your sounds</h3>}
        <div className="grid" style={{ marginTop: items.length ? 0 : 12 }}>
          {items.map((m) => (
            <div key={m.id}>
              <div className="asset" tabIndex={0} role="button" aria-pressed={props.previewing === m.id}
                title={m.kind === "image" ? "Double-click to add" : "Click to preview and trim"}
                onClick={() => { if (m.kind !== "image") props.onOpen(m); }}
                onKeyDown={(e) => { if (e.key === "Enter" && m.kind !== "image") props.onOpen(m); }}
                onDoubleClick={() => { if (m.kind === "image") void props.onAddMedia(m); }}>
                {m.kind === "video" && inApp && <video src={`${mediaUrl(m.path)}#t=1`} preload="metadata" muted />}
                {m.kind === "image" && inApp && <img src={mediaUrl(m.path)} alt="" />}
                {(m.kind === "audio" || !inApp) && <span className={`frame f${(m.id % 6) + 1}`}><span className="glyph"><Icon id={m.kind === "audio" ? "audio" : "media"} /></span></span>}
                {m.duration !== null && <span className="dur num">{Math.floor(secs(m.duration) / 60)}:{String(Math.floor(secs(m.duration) % 60)).padStart(2, "0")}</span>}
                <button className="add" aria-label={`Add all of ${baseName(m.path)} at the playhead`} title="Add all of it" onClick={(e) => { e.stopPropagation(); void props.onAddMedia(m); }}><Icon id="plus" /></button>
              </div>
              <div className="asset-name" title={m.path}>{baseName(m.path)}</div>
            </div>
          ))}
        </div>
      </>
    );
  } else if (library === "text") {
    body = (
      <div className="grid">
        <div>
          <div className="asset" tabIndex={0} onDoubleClick={props.onAddText}>
            <span className="glyph" style={{ fontWeight: 700, fontSize: 18, color: "#fff" }}>Title</span>
            <button className="add" aria-label="Add a title at the playhead" onClick={props.onAddText}><Icon id="plus" /></button>
          </div>
          <div className="asset-name">Plain title</div>
        </div>
      </div>
    );
  } else {
    body = <Panel {...props.panel} />;
  }
  return (
    <section className="browser" aria-label="Library contents">
      <div className="bhead"><b>{label}</b><span className="spacer" /></div>
      <div className="shelf" key={library} style={{ animation: "page var(--page) var(--ease)" }}>{body}</div>
    </section>
  );
}

function MediaPlayer({ asset, clip, playhead, playing, muted, master, style }: {
  asset: MediaAsset; clip: Clip; playhead: number; playing: boolean; muted: boolean;
  master?: React.MutableRefObject<{ el: HTMLMediaElement; clip: Clip } | null>;
  style?: React.CSSProperties;
}) {
  const ref = useRef<HTMLVideoElement & HTMLAudioElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (!master || !el) return;
    master.current = { el, clip };
    return () => { if (master.current?.el === el) master.current = null; };
  }, [master, clip]);
  const want = secs(clip.source_start + (playhead - clip.start));
  // Sound follows the volume and the fades.
  const gain = Math.min(1, clip.volume) * (clip.opacity > 0 ? fadeAlpha(clip, playhead) / clip.opacity : 0);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.volume = Math.max(0, Math.min(1, gain));
    el.muted = muted;
    if (!playing) { el.pause(); if (Math.abs(el.currentTime - want) > 0.02) el.currentTime = want; return; }
    // While playing, only jump if far off (a new clip, or a seek by hand).
    if (Math.abs(el.currentTime - want) > (master ? 1 : 0.3)) el.currentTime = want;
    if (el.paused) void el.play().catch(() => undefined);
  }, [want, playing, muted, gain, master]);
  if (asset.kind === "audio") return <audio ref={ref} src={mediaUrl(asset.path)} preload="auto" />;
  return <video ref={ref} src={mediaUrl(asset.path)} preload="auto" playsInline style={style} />;
}

/** How a clip sits on the canvas: position, size, turn, look and fade. */
function layerStyle(c: Clip, t: number, canvasPx: number): React.CSSProperties {
  const { x, y, scale, rotation_deg } = c.transform;
  return {
    transform: `translate(${x * 50}%, ${-y * 50}%) rotate(${rotation_deg}deg) scale(${scale})`,
    filter: lookCss(c.look, canvasPx) || undefined,
    opacity: fadeAlpha(c, t),
  };
}

/**
 * Where platform buttons and captions sit on top of a video. Vertical uses
 * Meta's Reels margins (14% top, 35% bottom, 6% sides), as capcut-cli
 * documents them; other shapes get a plain 5% title-safe edge.
 */
function SafeZone({ width, height }: { width: number; height: number }) {
  const tall = height > width;
  const [top, bottom, side] = tall ? [14, 35, 6] : [5, 5, 5];
  return (
    <div className="safe" aria-hidden="true" style={{ top: `${top}%`, bottom: `${bottom}%`, left: `${side}%`, right: `${side}%` }}>
      {tall && <span className="safe-note">App buttons and captions cover the dimmed parts</span>}
    </div>
  );
}

function Viewer({ project, playhead, playing, selected, master, guides }: {
  project: Project; playhead: number; playing: boolean; selected: number | null; guides: boolean;
  master: React.MutableRefObject<{ el: HTMLMediaElement; clip: Clip } | null>;
}) {
  const canvasRef = useRef<HTMLDivElement>(null);
  const [canvasPx, setCanvasPx] = useState(960);
  useEffect(() => {
    const el = canvasRef.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setCanvasPx(el.clientWidth));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const live = (t: Track) => t.clips.find((c) => c.start <= playhead && playhead < c.start + c.duration);
  const assetOf = (c: Clip) => c.content.type === "media" ? project.media.find((m) => c.content.type === "media" && m.id === c.content.media) : undefined;
  const main = project.timeline.main.hidden ? undefined : live(project.timeline.main);
  const mainAsset = main ? assetOf(main) : undefined;
  const { width, height } = project.settings;
  const vignette = (c: Clip) => c.look.vignette > 0 && <div className="vignette" style={{ opacity: c.look.vignette * fadeAlpha(c, playhead) }} />;
  return (
    <main className="viewer">
      <div className="stage">
        <div className="canvas" ref={canvasRef} style={{ aspectRatio: `${width} / ${height}`, width: `min(100cqw, calc(100cqh * ${width / height}))`, height: "auto" }}>
          {main && mainAsset && inApp && mainAsset.kind === "image" && <img src={mediaUrl(mainAsset.path)} alt="" style={layerStyle(main, playhead, canvasPx)} />}
          {main && mainAsset && inApp && mainAsset.kind === "video" && (
            <MediaPlayer key={main.id} asset={mainAsset} clip={main} playhead={playhead} playing={playing}
              muted={project.timeline.main.muted} master={master} style={layerStyle(main, playhead, canvasPx)} />
          )}
          {main && !inApp && <div className={`frame f${(main.id % 6) + 1}`} style={layerStyle(main, playhead, canvasPx)} />}
          {main && vignette(main)}
          {!main && <div className="blank">{project.timeline.main.clips.length === 0 ? <>Drop videos on the window,<br />then press + to add them here.</> : project.timeline.main.hidden ? "The main track is hidden" : "End of the video"}</div>}
          {project.timeline.overlays.filter((t) => !t.hidden).map((t) => {
            const c = live(t);
            if (!c) return null;
            if (c.content.type === "text") {
              const { x, y, scale, rotation_deg } = c.transform;
              return (
                <div key={c.id} className="overlay-text" style={{
                  ...textCss(c.content),
                  fontSize: `${(c.content.size / width) * 100}cqw`,
                  fontFamily: `"${c.content.font}", -apple-system, BlinkMacSystemFont, sans-serif`,
                  transform: `translate(calc(-50% + ${x * 50}cqw), calc(-50% + ${(-y * 50 * height) / width}cqw)) rotate(${rotation_deg}deg) scale(${scale})`,
                  filter: lookCss(c.look, canvasPx) || undefined,
                  opacity: fadeAlpha(c, playhead), outline: c.id === selected ? "1px solid var(--accent)" : "none", outlineOffset: 6,
                }}>{c.content.text}</div>
              );
            }
            const a = assetOf(c);
            if (!a || !inApp) return null;
            const style = { ...layerStyle(c, playhead, canvasPx), outline: c.id === selected ? "1px solid var(--accent)" : "none" };
            return a.kind === "image"
              ? <img key={c.id} src={mediaUrl(a.path)} alt="" style={style} />
              : <MediaPlayer key={c.id} asset={a} clip={c} playhead={playhead} playing={playing} muted={t.muted} style={style} />;
          })}
          {project.timeline.audio.filter((t) => !t.muted).map((t) => {
            const c = live(t);
            const a = c ? assetOf(c) : undefined;
            return c && a && inApp ? <MediaPlayer key={c.id} asset={a} clip={c} playhead={playhead} playing={playing} muted={false} /> : null;
          })}
          {guides && <SafeZone width={width} height={height} />}
        </div>
      </div>
    </main>
  );
}

const SIZES: { label: string; w: number; h: number }[] = [
  { label: "Landscape 1920 × 1080", w: 1920, h: 1080 },
  { label: "Vertical 1080 × 1920", w: 1080, h: 1920 },
  { label: "Square 1080 × 1080", w: 1080, h: 1080 },
  { label: "Portrait 1080 × 1350", w: 1080, h: 1350 },
  { label: "4K 3840 × 2160", w: 3840, h: 2160 },
  { label: "720p 1280 × 720", w: 1280, h: 720 },
];
const RATES = [24, 25, 29.97, 30, 60];

/** A text box that sends its value when you press Return or leave it. */
function Field({ value, label, onCommit, multi = false }: {
  value: string; label: string; onCommit: (v: string) => void; multi?: boolean;
}) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const commit = () => { if (draft !== value && draft.trim() !== "") onCommit(draft); else setDraft(value); };
  const common = {
    className: `field input ${multi ? "multi" : "num"}`, value: draft, "aria-label": label,
    onBlur: commit,
    onKeyDown: (e: React.KeyboardEvent) => {
      if (e.key === "Escape") { setDraft(value); (e.target as HTMLElement).blur(); }
      if (e.key === "Enter" && (!multi || e.metaKey)) { e.preventDefault(); (e.target as HTMLElement).blur(); }
    },
  };
  return multi
    ? <textarea {...common} rows={3} onChange={(e) => setDraft(e.target.value)} />
    : <input {...common} onChange={(e) => setDraft(e.target.value)} />;
}

function Inspector({ snap, clip, track, fps, length, run }: {
  snap: Snapshot; clip: Clip | null; track: Track | null; fps: number; length: number;
  run: (tool: string, args?: Record<string, unknown>) => Promise<unknown>;
}) {
  const set = (args: Record<string, unknown>) => clip && void run("clip.set", { clip: clip.id, ...args });
  const pct = (v: number) => `${Math.round(v * 100)}%`;
  const sec = (v: number) => `${v.toFixed(1)} s`;
  const s = snap.project.settings;
  const rate = s.frame_rate.num / s.frame_rate.den;
  const sizeKey = `${s.width}x${s.height}`;
  const [historyOpen, setHistoryOpen] = useState(true);
  const text = clip?.content.type === "text" ? clip.content : null;
  const credit = clip?.content.type === "media" ? snap.project.media.find((m) => clip.content.type === "media" && m.id === clip.content.media)?.credit : undefined;
  return (
    <aside className="insp" aria-label="Inspector">
      <div className="ihead"><b style={{ fontWeight: 700 }}>{clip ? (text ? (track?.captions ? "Caption" : "Text") : "Clip") : "Project"}</b></div>
      {clip && text && (
        <Section title="Text">
          <div className="row wide"><label>Words</label>
            <Field multi label="Words" value={text.text} onCommit={(v) => void run("text.set", { clip: clip.id, text: v })} />
          </div>
          {!track?.captions && <TextStyleRows style={text} apply={(change) => void run("text.set", { clip: clip.id, ...change })} />}
        </Section>
      )}
      {clip && text && track?.captions && (
        <Section title="Caption style">
          <CaptionStyle style={text} y={clip.transform.y}
            apply={(change) => void run("captions.style", { track: track.id, ...change })} />
          <p className="note">Changes every caption at once.</p>
        </Section>
      )}
      {credit && (
        <Section title="Credit">
          <p className="credit-line">{credit.line}</p>
          <p className="note">Saved next to your export as a credits file.</p>
        </Section>
      )}
      {clip && (
        <Section title="Look">
          {clip.content.type === "media" && clip.content.kind !== "image" && (
            <Slider label="Volume" value={clip.volume} min={0} max={2} step={0.01} show={pct} onCommit={(v) => set({ volume: v })} />
          )}
          {!(clip.content.type === "media" && clip.content.kind === "audio") && <>
            <Slider label="Opacity" value={clip.opacity} min={0} max={1} step={0.01} show={pct} onCommit={(v) => set({ opacity: v })} />
            <Slider label="Scale" value={clip.transform.scale} min={0.1} max={4} step={0.01} show={pct} onCommit={(v) => set({ scale: v })} />
            <Slider label="Rotation" value={clip.transform.rotation_deg} min={-180} max={180} step={1} show={(v) => `${Math.round(v)}°`} onCommit={(v) => set({ rotation: v })} />
            <Slider label="X" value={clip.transform.x} min={-1} max={1} step={0.01} show={(v) => v.toFixed(2)} onCommit={(v) => set({ x: v })} />
            <Slider label="Y" value={clip.transform.y} min={-1} max={1} step={0.01} show={(v) => v.toFixed(2)} onCommit={(v) => set({ y: v })} />
          </>}
        </Section>
      )}
      {clip && (
        <Section title="Timing">
          <div className="row wide"><label>Starts</label>
            <Field label="Starts" value={timecode(clip.start, fps)} onCommit={(v) => void run("clip.move", { clip: clip.id, start: v })} />
          </div>
          <div className="row wide"><label>Length</label>
            <Field label="Length" value={timecode(clip.duration, fps)}
              onCommit={(v) => {
                const len = parseLength(v, fps);
                if (Number.isFinite(len) && len > 0) void run("clip.trim", { clip: clip.id, end: secs(clip.start) + len });
              }} />
          </div>
          <Slider label="Fade in" value={secs(clip.fade_in)} min={0} max={Math.min(5, secs(clip.duration) - secs(clip.fade_out))} step={0.1} show={sec}
            onCommit={(v) => void run("clip.fade", { clip: clip.id, in: v })} />
          <Slider label="Fade out" value={secs(clip.fade_out)} min={0} max={Math.min(5, secs(clip.duration) - secs(clip.fade_in))} step={0.1} show={sec}
            onCommit={(v) => void run("clip.fade", { clip: clip.id, out: v })} />
          {track && <div className="row wide"><label>Track</label><span className="field">{track.kind === "main" ? "Main" : track.kind === "audio" ? "Audio" : "Overlay"}</span></div>}
        </Section>
      )}
      {!clip && (
        <Section title="Project">
          <div className="row wide"><label>Size</label>
            <select className="field input" aria-label="Canvas size" value={sizeKey}
              onChange={(e) => { const [w, h] = e.target.value.split("x").map(Number); void run("project.set", { width: w, height: h }); }}>
              {!SIZES.some((z) => `${z.w}x${z.h}` === sizeKey) && <option value={sizeKey}>{s.width} × {s.height}</option>}
              {SIZES.map((z) => <option key={z.label} value={`${z.w}x${z.h}`}>{z.label}</option>)}
            </select>
          </div>
          <div className="row wide"><label>Frame rate</label>
            <select className="field input" aria-label="Frame rate" value={String(RATES.find((r) => Math.abs(r - rate) < 0.01) ?? rate)}
              onChange={(e) => void run("project.set", { fps: Number(e.target.value) })}>
              {RATES.map((r) => <option key={r} value={String(r)}>{r} fps</option>)}
            </select>
          </div>
          <div className="row wide"><label>Length</label><span className="field num">{timecode(length, fps)}</span></div>
          <div className="row wide"><label>File</label><span className="field" title={snap.path} style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{snap.path}</span></div>
        </Section>
      )}
      <div className="group-box history">
        <button className="disclose" aria-expanded={historyOpen} onClick={() => setHistoryOpen((o) => !o)}><Icon id="chevron" />Recent changes</button>
        {historyOpen && <ul className="rows">
          {snap.history.length === 0 && <li><span className="who">Nothing yet.</span></li>}
          {snap.history.slice(0, 8).map((h, i) => {
            const agent = typeof h.author === "object" ? h.author.agent : null;
            return (
              <li key={i}>
                <span>{h.label}</span>
                {agent && i === 0 ? <button className="push plain" onClick={() => void run("edit.undo_agent", { name: agent })}>Undo all</button> : <span />}
                <span className={`who ${agent ? "ai" : ""}`}>{authorName(h.author)}</span>
              </li>
            );
          })}
        </ul>}
      </div>
    </aside>
  );
}

/** Reads a length typed as a timecode (00:00:05:12), "5s" or plain seconds. */
function parseLength(text: string, fps: number): number {
  const t = text.trim();
  const parts = t.split(":").map(Number);
  if (parts.length === 4 && parts.every(Number.isFinite)) {
    const [h = 0, m = 0, sec = 0, f = 0] = parts;
    return h * 3600 + m * 60 + sec + f / fps;
  }
  const n = parseFloat(t.replace(/s$/, ""));
  return Number.isFinite(n) ? n : NaN;
}

function Timeline({ project, pps, playhead, selected, onSeek, onSelect, run }: {
  project: Project; pps: number; playhead: number; selected: number | null;
  onSeek: (t: number) => void; onSelect: (id: number | null) => void;
  run: (tool: string, args?: Record<string, unknown>) => Promise<unknown>;
}) {
  const tracks = allTracks(project);
  // A clip edge being dragged: which clip, which end, and how far (px).
  const [trim, setTrim] = useState<{ id: number; edge: "start" | "end"; dx: number } | null>(null);
  const fps = project.settings.frame_rate.num / project.settings.frame_rate.den;
  const startTrim = (e: ReactPointerEvent<HTMLSpanElement>, c: Clip, edge: "start" | "end") => {
    if (e.button !== 0) return;
    e.stopPropagation();
    e.preventDefault();
    onSelect(c.id);
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    const from = e.clientX;
    // Can't pull the start before 0, or pull either edge past the other.
    const lo = edge === "start" ? -secs(c.start) * pps : -(secs(c.duration) * pps - 4);
    const hi = edge === "start" ? secs(c.duration) * pps - 4 : Infinity;
    let dx = 0;
    document.body.classList.add("resizing-x");
    const move = (m: PointerEvent) => {
      dx = Math.min(hi, Math.max(lo, m.clientX - from));
      setTrim({ id: c.id, edge, dx });
    };
    const up = () => {
      document.body.classList.remove("resizing-x");
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
      setTrim(null);
      if (Math.abs(dx) < 1) return;
      const edgeAt = secs(edge === "start" ? c.start : c.start + c.duration) + dx / pps;
      const snapped = Math.round(edgeAt * fps) / fps;
      void run("clip.trim", { clip: c.id, [edge]: snapped });
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
  };
  // A clip being dragged to a new time or track.
  const [moving, setMoving] = useState<{ id: number; dx: number; dy: number } | null>(null);
  const startMove = (e: ReactPointerEvent<HTMLDivElement>, c: Clip, t: Track) => {
    e.stopPropagation();
    onSelect(c.id);
    if (e.button !== 0 || t.locked) return;
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    const x0 = e.clientX, y0 = e.clientY;
    let dx = 0, dy = 0, dragging = false;
    const move = (m: PointerEvent) => {
      dx = m.clientX - x0; dy = m.clientY - y0;
      if (!dragging && Math.hypot(dx, dy) < 4) return;
      dragging = true;
      dx = Math.max(dx, -secs(c.start) * pps);
      setMoving({ id: c.id, dx, dy });
    };
    const up = (u: PointerEvent) => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
      setMoving(null);
      if (!dragging) return;
      // Which lane is under the pointer? Hide the dragged clip from the hit test.
      el.style.pointerEvents = "none";
      const lane = document.elementFromPoint(u.clientX, u.clientY)?.closest<HTMLElement>("[data-track]");
      el.style.pointerEvents = "";
      const target = lane ? Number(lane.dataset.track) : t.id;
      const start = Math.max(0, Math.round((secs(c.start) + dx / pps) * fps) / fps);
      if (target === t.id && Math.abs(dx) < 1) return;
      void run("clip.move", target === t.id ? { clip: c.id, start } : { clip: c.id, start, track: target });
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
  };
  const total = Math.max(projectLength(project) + 30 * TICKS, 120 * TICKS);
  const width = secs(total) * pps;
  const step = pps >= 40 ? 1 : pps >= 15 ? 5 : pps >= 7 ? 10 : 30;
  const marks = useMemo(() => Array.from({ length: Math.ceil(secs(total) / step) }, (_, i) => i * step), [total, step]);
  const nameOf = (c: Clip) => c.content.type === "text" ? c.content.text
    : baseName(project.media.find((m) => c.content.type === "media" && m.id === c.content.media)?.path ?? "Missing file");
  const seek = (e: ReactPointerEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    onSeek(ticks((e.clientX - rect.left) / pps));
  };
  return (
    <section className="tl" aria-label="Timeline">
      <div className="ruler-pad" />
      <div className="heads">
        {tracks.map((t) => (
          <div key={t.id} className={`head ${t.kind === "main" ? "main" : ""}`}>
            <button className="tbtn" aria-label={t.locked ? "Unlock track" : "Lock track"} aria-pressed={t.locked} style={{ color: t.locked ? "var(--accent)" : undefined }}
              onClick={() => void run("track.set", { track: t.id, locked: !t.locked })}><Icon id="lock" /></button>
            {t.kind === "audio" || t.kind === "main"
              ? <button className="tbtn" aria-label={t.muted ? "Unmute track" : "Mute track"} style={{ color: t.muted ? "var(--accent)" : undefined }}
                  onClick={() => void run("track.set", { track: t.id, muted: !t.muted })}><Icon id="volume" /></button>
              : <button className="tbtn" aria-label={t.hidden ? "Show track" : "Hide track"} style={{ color: t.hidden ? "var(--accent)" : undefined }}
                  onClick={() => void run("track.set", { track: t.id, hidden: !t.hidden })}><Icon id="eye" /></button>}
          </div>
        ))}
      </div>
      <div className="scroller">
        <div style={{ width, position: "relative", minHeight: "100%" }}>
          <div className="ruler num" onPointerDown={seek} onPointerMove={(e) => { if (e.buttons === 1) seek(e); }}>
            {marks.map((m) => (
              <span key={m}><i style={{ left: m * pps }} /><span style={{ left: m * pps }}>{Math.floor(m / 60)}:{String(m % 60).padStart(2, "0")}</span></span>
            ))}
          </div>
          <div className="lanes" onPointerDown={(e) => { if (e.target === e.currentTarget) onSelect(null); }}>
            {tracks.map((t) => (
              <div key={t.id} data-track={t.id} className={`lane ${t.kind === "main" ? "main" : ""} ${t.hidden ? "hidden-track" : ""} ${t.muted ? "muted-track" : ""}`}
                onPointerDown={(e) => { if (e.target === e.currentTarget) onSelect(null); }}>
                {t.clips.map((c) => {
                  const kind = c.content.type === "text" ? "text" : c.content.kind === "audio" ? "audio" : "video";
                  const t0 = trim?.id === c.id ? trim : null;
                  const left = secs(c.start) * pps + (t0?.edge === "start" ? t0.dx : 0);
                  const w = secs(c.duration) * pps + (t0 ? (t0.edge === "start" ? -t0.dx : t0.dx) : 0);
                  return (
                    <div key={c.id} tabIndex={0} role="button"
                      className={`clip ${kind} ${t.locked ? "locked" : ""} ${moving?.id === c.id ? "dragging" : ""}`}
                      aria-selected={c.id === selected}
                      style={{ left, width: Math.max(2, w - 2), transform: moving?.id === c.id ? `translate(${moving.dx}px, ${moving.dy}px)` : undefined }}
                      title={nameOf(c)}
                      onPointerDown={(e) => startMove(e, c, t)}>
                      <span className="label">{nameOf(c)}</span>
                      {!t.locked && <>
                        <span className="trim trim-start" aria-hidden="true" onPointerDown={(e) => startTrim(e, c, "start")} />
                        <span className="trim trim-end" aria-hidden="true" onPointerDown={(e) => startTrim(e, c, "end")} />
                      </>}
                    </div>
                  );
                })}
              </div>
            ))}
          </div>
          <div className="playhead" style={{ ["--x" as string]: `${secs(playhead) * pps}px` }} />
        </div>
      </div>
    </section>
  );
}

function CommandBar({ onClose, run, say, context }: {
  onClose: () => void; run: (tool: string, args?: Record<string, unknown>) => Promise<unknown>;
  say: (text: string, error?: boolean) => void; context: { clip: number | null; at: number };
}) {
  const [q, setQ] = useState("");
  const [list, setList] = useState<Tool[]>([]);
  const [active, setActive] = useState(0);
  useEffect(() => {
    if (!inApp) return;
    api.tools(q).then((t) => { setList(t.filter((x) => x.kind === "edit")); setActive(0); }).catch(() => setList([]));
  }, [q]);

  const fill = (tool: Tool): { args: Record<string, unknown>; missing: string[] } => {
    const args: Record<string, unknown> = {};
    const missing: string[] = [];
    for (const p of tool.params.filter((x) => x.required)) {
      if (p.name === "clip" && context.clip !== null) args.clip = context.clip;
      else if (p.name === "clips" && context.clip !== null) args.clips = [context.clip];
      else if ((p.name === "at" || p.name === "start") && p.kind === "time") args[p.name] = context.at;
      else missing.push(p.name);
    }
    return { args, missing };
  };
  const go = async (tool: Tool | undefined) => {
    if (!tool) return;
    const { args, missing } = fill(tool);
    if (missing.length) { say(`${tool.title} needs: ${missing.join(", ")}. Select a clip first, or ask Claude Code.`, true); return; }
    onClose();
    if ((await run(tool.id, args)) !== null) say(`${tool.title}: done`);
  };
  return (
    <div className="scrim open" onPointerDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="palette" role="dialog" aria-label="Find a tool">
        <div className="q"><Icon id="search" />
          <input autoFocus value={q} placeholder="What do you want to do?" aria-label="Search tools"
            onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") onClose();
              else if (e.key === "ArrowDown") { e.preventDefault(); setActive((a) => Math.min(list.length - 1, a + 1)); }
              else if (e.key === "ArrowUp") { e.preventDefault(); setActive((a) => Math.max(0, a - 1)); }
              else if (e.key === "Enter") void go(list[active]);
            }} />
        </div>
        <ul>
          {!inApp && <li><span /><span className="words">Tool search runs in the app.</span><span /></li>}
          {list.map((t, i) => {
            const { missing } = fill(t);
            return (
              <li key={t.id} className={i === active ? "active" : ""} onPointerEnter={() => setActive(i)} onClick={() => void go(t)}>
                <Icon id="cursor" />
                <span>{t.title}<div className="words">{t.words.slice(0, 4).join(", ")}</div></span>
                <span className="needs">{missing.length ? `needs ${missing.join(", ")}` : ""}</span>
              </li>
            );
          })}
        </ul>
      </div>
    </div>
  );
}
