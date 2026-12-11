// Library pages that change the selected clip: Adjust, Filters, Effects,
// Transitions, Stickers, Captions and Templates. Every change is a tool run,
// so it can be undone and Claude Code can do the same from the terminal.

import { useEffect, useState } from "react";
import type { Clip, Look, MediaAsset, Project, Snapshot, Track } from "./api";
import { FILM_LOOKS, FILTERS, NEUTRAL, api, asFailure, filmReady, loadFilm, lookCss, mediaUrl, inApp, secs } from "./api";
import { useFilms } from "./films";
import { OnlineSearch } from "./online";
import { Icon, Slider } from "./controls";

type Run = (tool: string, args?: Record<string, unknown>) => Promise<unknown>;

export interface PanelProps {
  library: string;
  project: Project;
  sel: { clip: Clip; track: Track } | null;
  run: Run;
  /** The playhead, in seconds. */
  at: () => number;
  say: (text: string, error?: boolean) => void;
  setSnap: (state: Snapshot) => void;
}

const isVisual = (c: Clip) => !(c.content.type === "media" && c.content.kind === "audio");
const pct = (v: number) => `${Math.round(v * 100)}%`;
const signed = (v: number) => `${v > 0 ? "+" : ""}${Math.round(v * 100)}`;
const sec = (v: number) => `${v.toFixed(1)} s`;

function Hint({ children }: { children: React.ReactNode }) {
  return <p className="empty">{children}</p>;
}

function createdId(result: unknown): number | null {
  if (result && typeof result === "object" && "created" in result && Array.isArray(result.created)) {
    const first: unknown = result.created[0];
    return typeof first === "number" ? first : null;
  }
  return null;
}

export function Panel(props: PanelProps) {
  switch (props.library) {
    case "adjust": return <Adjust {...props} />;
    case "filters": return <Filters {...props} />;
    case "effects": return <Effects {...props} />;
    case "transitions": return <Transitions {...props} />;
    case "stickers": return <Stickers {...props} />;
    case "captions": return <Captions {...props} />;
    case "templates": return <Templates {...props} />;
    default: return null;
  }
}

/** The selected clip if it has a picture, or a hint saying what to do. */
function useVisual(sel: PanelProps["sel"]): Clip | null {
  return sel && isVisual(sel.clip) ? sel.clip : null;
}

const PICK = "Select a video, photo or title on the timeline first.";

function Adjust({ sel, run }: PanelProps) {
  const clip = useVisual(sel);
  if (!clip) return <Hint>{PICK}</Hint>;
  const l = clip.look;
  const set = (args: Partial<Look>) => void run("clip.look", { clip: clip.id, ...args });
  return (
    <div className="rows panel-rows" key={clip.id}>
      <Slider label="Brightness" value={l.brightness} min={-1} max={1} step={0.01} show={signed} onCommit={(v) => set({ brightness: v })} />
      <Slider label="Contrast" value={l.contrast} min={0} max={2} step={0.01} show={pct} onCommit={(v) => set({ contrast: v })} />
      <Slider label="Saturation" value={l.saturation} min={0} max={2} step={0.01} show={pct} onCommit={(v) => set({ saturation: v })} />
      <Slider label="Warmth" value={l.warmth} min={-1} max={1} step={0.01} show={signed} onCommit={(v) => set({ warmth: v })} />
      <div className="row actions">
        <button className="push plain" onClick={() => void run("clip.look", { clip: clip.id, reset: true })}>Reset look</button>
      </div>
    </div>
  );
}

/** A small sample picture for the look tiles. */
function Swatch({ look, asset }: { look: Look; asset: MediaAsset | undefined }) {
  const style = { filter: lookCss(look, 160) };
  if (asset && inApp && asset.kind === "image") return <img className="swatch" src={mediaUrl(asset.path)} alt="" style={style} />;
  if (asset && inApp && asset.kind === "video") return <video className="swatch" src={`${mediaUrl(asset.path)}#t=1`} preload="metadata" muted style={style} />;
  return <span className="swatch sample" style={style} />;
}

function clipAsset(project: Project, clip: Clip | null): MediaAsset | undefined {
  if (!clip || clip.content.type !== "media") return undefined;
  const id = clip.content.media;
  return project.media.find((m) => m.id === id);
}

function Filters({ sel, run, project, say }: PanelProps) {
  useFilms();
  const clip = useVisual(sel);
  const asset = clipAsset(project, clip);
  const [getting, setGetting] = useState<string | null>(null);
  const useFilm = async (name: string | null) => {
    if (!clip) return;
    if (name && !filmReady(name)) {
      setGetting(name);
      try {
        await loadFilm(name);
      } catch (e) {
        say(asFailure(e).message, true);
        return;
      } finally {
        setGetting(null);
      }
    }
    await run("clip.look", { clip: clip.id, film: name ?? "none" });
  };
  return (
    <>
      {!clip && <Hint>{PICK}</Hint>}
      <div className="grid tiles">
        {FILTERS.map((f) => (
          <div key={f.id}>
            <button className="asset tile" disabled={!clip} aria-pressed={clip?.look.filter === f.id}
              onClick={() => clip && void run("clip.look", { clip: clip.id, filter: f.id })}>
              <Swatch look={{ ...NEUTRAL, filter: f.id }} asset={asset} />
            </button>
            <div className="asset-name">{f.label}</div>
          </div>
        ))}
      </div>
      <h3 className="shelf-head">Film looks</h3>
      {clip?.look.film && (
        <div className="rows panel-rows">
          <Slider label="Strength" value={clip.look.film_amount} min={0} max={1} step={0.05} show={pct}
            onCommit={(v) => void run("clip.look", { clip: clip.id, film_amount: v })} />
        </div>
      )}
      <div className="grid tiles">
        <div>
          <button className="asset tile" disabled={!clip} aria-pressed={!!clip && !clip.look.film} onClick={() => void useFilm(null)}>
            <Swatch look={NEUTRAL} asset={asset} />
          </button>
          <div className="asset-name">No film</div>
        </div>
        {FILM_LOOKS.map((f) => (
          <div key={f.id}>
            <button className="asset tile" disabled={!clip || getting !== null} aria-pressed={clip?.look.film === f.id}
              title={filmReady(f.id) ? f.label : `${f.label}. Downloads about 1 MB the first time.`}
              onClick={() => void useFilm(f.id)}>
              <Swatch look={{ ...NEUTRAL, film: f.id, film_amount: 1 }} asset={asset} />
              {!filmReady(f.id) && <span className="fetch-dot" aria-hidden="true">{getting === f.id ? "…" : <Icon id="download" />}</span>}
            </button>
            <div className="asset-name">{f.label}</div>
          </div>
        ))}
      </div>
      <Hint>Film looks are CC0 colour tables, free for any use. Each one downloads once, about 1 MB.</Hint>
    </>
  );
}

function Effects({ sel, run, project }: PanelProps) {
  const clip = useVisual(sel);
  const asset = clipAsset(project, clip);
  const effects = [
    { id: "blur" as const, label: "Blur", on: 0.3 },
    { id: "vignette" as const, label: "Vignette", on: 0.5 },
  ];
  return (
    <>
      {!clip && <Hint>{PICK}</Hint>}
      <div className="grid tiles">
        {effects.map((fx) => {
          const active = (clip?.look[fx.id] ?? 0) > 0;
          return (
            <div key={fx.id}>
              <button className="asset tile" disabled={!clip} aria-pressed={active}
                onClick={() => clip && void run("clip.look", { clip: clip.id, [fx.id]: active ? 0 : fx.on })}>
                <Swatch look={{ ...NEUTRAL, [fx.id]: fx.on }} asset={asset} />
                {fx.id === "vignette" && <span className="vignette" style={{ opacity: fx.on }} />}
              </button>
              <div className="asset-name">{fx.label}</div>
            </div>
          );
        })}
      </div>
      {clip && (
        <div className="rows panel-rows" key={clip.id}>
          {effects.map((fx) => (
            <Slider key={fx.id} label={fx.label} value={clip.look[fx.id]} min={0} max={1} step={0.01} show={pct}
              onCommit={(v) => void run("clip.look", { clip: clip.id, [fx.id]: v })} />
          ))}
        </div>
      )}
    </>
  );
}

function Transitions({ sel, run, project }: PanelProps) {
  const [length, setLength] = useState(1);
  const clip = useVisual(sel);
  const onMain = clip !== null && project.timeline.main.clips.some((c) => c.id === clip.id);
  const hasBefore = onMain && project.timeline.main.clips[0]?.id !== clip.id;
  const room = clip ? secs(clip.duration) : 0;
  const len = Math.min(length, room);
  const tiles = [
    { id: "in", label: "Fade in", ok: clip !== null, go: () => clip && run("clip.fade", { clip: clip.id, in: len }) },
    { id: "out", label: "Fade out", ok: clip !== null, go: () => clip && run("clip.fade", { clip: clip.id, out: len }) },
    { id: "dip", label: "Dip to black", ok: hasBefore, go: () => clip && run("transition.dip", { clip: clip.id, length: len * 2 }) },
  ];
  return (
    <>
      {!clip && <Hint>{PICK}</Hint>}
      {clip && !hasBefore && <Hint>Dip to black goes on a cut: select the clip after it on the main track.</Hint>}
      <div className="grid tiles">
        {tiles.map((t) => (
          <div key={t.id}>
            <button className="asset tile" disabled={!t.ok} onClick={() => void t.go()}>
              <span className={`swatch sample trans-${t.id}`} />
            </button>
            <div className="asset-name">{t.label}</div>
          </div>
        ))}
      </div>
      <div className="rows panel-rows">
        <Slider label="Length" value={length} min={0.1} max={3} step={0.1} show={sec} onCommit={setLength} />
        {clip && (clip.fade_in > 0 || clip.fade_out > 0) && (
          <div className="row actions">
            <span className="note">Fade in {sec(secs(clip.fade_in))}, out {sec(secs(clip.fade_out))}</span>
            <button className="push plain" onClick={() => void run("clip.fade", { clip: clip.id, in: 0, out: 0 })}>Remove</button>
          </div>
        )}
      </div>
    </>
  );
}

/** Finds an overlay track with room at a time, or makes one. */
async function overlayWithRoom(project: Project, run: Run, from: number, length: number): Promise<number | null> {
  const free = [...project.timeline.overlays].reverse().find((t) => !t.locked && t.clips.every(
    (c) => secs(c.start) + secs(c.duration) <= from || from + length <= secs(c.start)));
  if (free) return free.id;
  return createdId(await run("track.add", { kind: "overlay" }));
}

function Stickers({ project, run, at, say, setSnap }: PanelProps) {
  const images = project.media.filter((m) => m.kind === "image");
  const place = async (media: number) => {
    const from = at();
    const track = await overlayWithRoom(project, run, from, 3);
    if (track === null) return;
    const clip = createdId(await run("clip.add", { media, at: from, track, length: 3 }));
    if (clip !== null) {
      await run("clip.set", { clip, scale: 0.35, x: 0.55, y: 0.5 });
      say("Placed on top. Drag its ends to change how long it shows.");
    }
  };
  return (
    <>
      <OnlineSearch shelf="stickers" setSnap={setSnap} say={say} onAdded={(media) => place(media)} />
      {images.length > 0 && (
        <>
          <h3 className="shelf-head">Your pictures</h3>
          <div className="grid tiles">
            {images.map((m) => (
              <div key={m.id}>
                <button className="asset tile" onClick={() => void place(m.id)} title="Place on top of the video at the playhead">
                  {inApp ? <img src={mediaUrl(m.path)} alt="" style={{ objectFit: "contain" }} /> : <span className="frame f3" />}
                  <span className="add" aria-hidden="true"><Icon id="plus" /></span>
                </button>
                <div className="asset-name">{m.path.split("/").pop()}</div>
              </div>
            ))}
          </div>
        </>
      )}
    </>
  );
}

function Captions({ run, project, at, say, setSnap }: PanelProps) {
  const [busy, setBusy] = useState<number | null>(null);
  const hasSound = [project.timeline.main, ...project.timeline.overlays, ...project.timeline.audio]
    .some((t) => !t.muted && t.clips.some((c) => c.content.type === "media" && c.content.kind !== "image"));

  useEffect(() => {
    if (!inApp) return;
    return api.onCaptions({
      progress: (p) => setBusy(p),
      done: (lines, state) => {
        setBusy(null);
        setSnap(state);
        say(`Added ${lines} caption${lines === 1 ? "" : "s"} on a new track. ⌘Z takes them all away.`);
      },
      failed: (f) => { setBusy(null); if (f.code !== "cancelled") say(f.message, true); },
    });
  }, [say, setSnap]);

  const listen = async () => {
    if (!inApp) { say("Automatic captions work in the Mac app."); return; }
    try {
      setBusy(0);
      await api.captions();
    } catch (e) {
      setBusy(null);
      say(asFailure(e).message, true);
    }
  };
  const addLine = async () => {
    const from = at();
    const track = await overlayWithRoom(project, run, from, 3);
    if (track === null) return;
    const clip = createdId(await run("text.add", { text: "Caption", at: from, length: 3, track }));
    if (clip !== null) await run("clip.set", { clip, y: -0.8 });
  };

  const captionTrack = [...project.timeline.overlays].reverse().find((t) => t.captions && t.clips.length > 0) ?? null;

  return (
    <>
      {busy === null
        ? <button className="push listen-btn" disabled={!hasSound} onClick={() => void listen()}>Caption the speech</button>
        : (
          <div className="listening">
            <div className="progress" role="progressbar" aria-label="Listening" aria-valuenow={Math.round(busy * 100)} aria-valuemin={0} aria-valuemax={100}>
              <span style={{ width: `${Math.round(busy * 100)}%` }} />
            </div>
            <button className="push plain" onClick={() => void api.cancelExport()}>Stop</button>
          </div>
        )}
      <Hint>
        {hasSound
          ? "Listens on this Mac. Nothing is sent anywhere. Every line lands on its own track, ready to edit."
          : "Add a video or sound with speech first."}
      </Hint>
      <div className="grid tiles">
        <div>
          <button className="asset tile" onClick={() => void addLine()} title="Add a caption line at the playhead">
            <span className="glyph caption-sample">Caption</span>
            <span className="add" aria-hidden="true"><Icon id="plus" /></span>
          </button>
          <div className="asset-name">Blank line</div>
        </div>
      </div>
      {captionTrack && <Hint>To change how captions look, click any caption on the timeline. The settings show on the right.</Hint>}
    </>
  );
}

interface Saved { name: string; look: Look; fade_in: number; fade_out: number }
const STORE = "mycut.templates.v1";

function loadSaved(): Saved[] {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(STORE) ?? "[]");
    return Array.isArray(raw) ? raw.filter((x): x is Saved => !!x && typeof x === "object" && "look" in x && "name" in x) : [];
  } catch {
    return [];
  }
}

function Templates({ sel, run, say }: PanelProps) {
  const [saved, setSaved] = useState<Saved[]>(loadSaved);
  const clip = useVisual(sel);
  const keep = (next: Saved[]) => { setSaved(next); localStorage.setItem(STORE, JSON.stringify(next)); };
  const save = () => {
    if (!clip) return;
    keep([...saved, { name: `Look ${saved.length + 1}`, look: clip.look, fade_in: clip.fade_in, fade_out: clip.fade_out }]);
    say("Saved. Select another clip and click it to use the same look.");
  };
  const apply = async (t: Saved) => {
    if (!clip) return;
    const l = t.look;
    await run("clip.look", { clip: clip.id, reset: true, filter: l.filter, brightness: l.brightness, contrast: l.contrast,
      saturation: l.saturation, warmth: l.warmth, blur: l.blur, vignette: l.vignette });
    const fit = secs(clip.duration);
    if (t.fade_in + t.fade_out > 0 && secs(t.fade_in + t.fade_out) <= fit) {
      await run("clip.fade", { clip: clip.id, in: secs(t.fade_in), out: secs(t.fade_out) });
    }
  };
  return (
    <>
      <div className="row actions" style={{ padding: "0 0 10px" }}>
        <button className="push" disabled={!clip} onClick={save}>Save this clip's look</button>
      </div>
      {!clip && <Hint>{PICK}</Hint>}
      {saved.length === 0 && clip && <Hint>Make a look with Filters, Adjust and Effects, then save it here to reuse it.</Hint>}
      <div className="grid tiles">
        {saved.map((t, i) => (
          <div key={i}>
            <button className="asset tile" disabled={!clip} onClick={() => void apply(t)}>
              <span className="swatch sample" style={{ filter: lookCss(t.look, 160) }} />
              {t.look.vignette > 0 && <span className="vignette" style={{ opacity: t.look.vignette }} />}
            </button>
            <div className="asset-name tmpl">
              {t.name}
              <button className="tbtn mini" aria-label={`Delete ${t.name}`} onClick={() => keep(saved.filter((_, j) => j !== i))}><Icon id="delete" /></button>
            </div>
          </div>
        ))}
      </div>
    </>
  );
}
