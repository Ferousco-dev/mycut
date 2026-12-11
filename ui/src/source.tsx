// Source preview: look at a video or sound before it goes on the timeline,
// choose the part you want with the start and end handles (or I and O),
// then add only that part.

import { useEffect, useRef, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import type { MediaAsset } from "./api";
import { mediaUrl, secs, ticks, timecode } from "./api";

const baseName = (path: string) => (path.split("/").pop() ?? path).replace(/\.[^.]+$/, "");

type Grab = "seek" | "in" | "out";
/** Shortest part that can be added, in seconds. */
const MIN_PART = 0.1;

export function SourceViewer({ asset, fps, onAdd, onClose, icon }: {
  asset: MediaAsset; fps: number;
  onAdd: (from: number, length: number) => void | Promise<void>;
  onClose: () => void;
  icon: (id: string) => React.ReactNode;
}) {
  const ref = useRef<HTMLVideoElement & HTMLAudioElement>(null);
  const bar = useRef<HTMLDivElement>(null);
  const known = asset.duration === null ? 0 : secs(asset.duration);
  const [dur, setDur] = useState(known);
  const [time, setTime] = useState(0);
  const [inT, setIn] = useState(0);
  const [outT, setOut] = useState(known);
  const [playing, setPlaying] = useState(false);

  // Follow the element's own clock while playing; stop at the end handle.
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    if (!playing) { el.pause(); return; }
    if (el.currentTime >= outT - 0.01 || el.currentTime < inT) el.currentTime = inT;
    void el.play().catch(() => setPlaying(false));
    let frame = 0;
    const step = () => {
      if (el.currentTime >= outT) { el.pause(); el.currentTime = outT; setTime(outT); setPlaying(false); return; }
      setTime(el.currentTime);
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [playing, inT, outT]);

  const seek = (t: number) => {
    const v = Math.min(dur, Math.max(0, t));
    if (ref.current) ref.current.currentTime = v;
    setTime(v);
  };
  const setStart = (t: number) => setIn(Math.min(Math.max(0, t), outT - MIN_PART));
  const setEnd = (t: number) => setOut(Math.max(Math.min(dur, t), inT + MIN_PART));
  const add = () => void onAdd(inT, outT - inT);

  // Keys while the preview is open. The editor's own keys stand aside.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
      if (e.metaKey || e.ctrlKey) return;
      const k = e.key.toLowerCase();
      if (k === " ") { e.preventDefault(); setPlaying((p) => !p); }
      else if (k === "i") setStart(time);
      else if (k === "o") setEnd(time);
      else if (k === "enter") { e.preventDefault(); add(); }
      else if (k === "escape") onClose();
      else if (k === "arrowleft") { e.preventDefault(); seek(time - (e.shiftKey ? 1 : 1 / fps)); }
      else if (k === "arrowright") { e.preventDefault(); seek(time + (e.shiftKey ? 1 : 1 / fps)); }
      else return;
      e.stopImmediatePropagation();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  });

  const at = (clientX: number) => {
    const r = bar.current?.getBoundingClientRect();
    if (!r || r.width === 0) return 0;
    return ((clientX - r.left) / r.width) * dur;
  };
  const grab = (e: ReactPointerEvent<HTMLElement>, what: Grab) => {
    if (e.button !== 0 || dur === 0) return;
    e.preventDefault();
    e.stopPropagation();
    setPlaying(false);
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    const apply = (x: number) => {
      const t = Math.round(at(x) * fps) / fps;
      if (what === "seek") seek(t);
      else if (what === "in") { setStart(t); seek(Math.min(t, outT - MIN_PART)); }
      else { setEnd(t); seek(Math.max(t, inT + MIN_PART)); }
    };
    apply(e.clientX);
    const move = (m: PointerEvent) => apply(m.clientX);
    const up = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
  };

  const pct = (t: number) => `${dur > 0 ? (t / dur) * 100 : 0}%`;
  const tc = (t: number) => timecode(ticks(t), fps);
  const src = mediaUrl(asset.path);
  const loaded = () => {
    const d = ref.current?.duration;
    if (d && Number.isFinite(d) && d > 0) {
      setDur(d);
      setOut((o) => (o <= 0 || o > d ? d : o));
    }
  };

  return (
    <main className="viewer source" aria-label={`Preview of ${baseName(asset.path)}`}>
      <div className="srchead">
        <b title={asset.path}>{baseName(asset.path)}</b>
        <span className="spacer" />
        <button className="tbtn" onClick={onClose} title="Back to the timeline (Esc)">Done</button>
      </div>
      <div className="stage">
        {asset.kind === "audio"
          ? <div className="srcaudio"><audio ref={ref} src={src} preload="auto" onLoadedMetadata={loaded} />{icon("audio")}</div>
          : <video ref={ref} className="srcvideo" src={src} preload="auto" playsInline onLoadedMetadata={loaded} onClick={() => setPlaying((p) => !p)} />}
      </div>
      <div className="srcbar">
        <div className="scrub" ref={bar} onPointerDown={(e) => grab(e, "seek")}>
          <div className="dim" style={{ left: 0, width: pct(inT) }} />
          <div className="dim" style={{ left: pct(outT), right: 0 }} />
          <div className="part" style={{ left: pct(inT), width: `calc(${pct(outT)} - ${pct(inT)})` }} />
          <span className="handle in" style={{ left: pct(inT) }} role="slider" aria-label="Start" aria-valuenow={inT} onPointerDown={(e) => grab(e, "in")} />
          <span className="handle out" style={{ left: pct(outT) }} role="slider" aria-label="End" aria-valuenow={outT} onPointerDown={(e) => grab(e, "out")} />
          <span className="head" style={{ left: pct(time) }} />
        </div>
        <div className="srcctl">
          <button className="tbtn" aria-label={playing ? "Pause" : "Play"} title="Play (Space)" onClick={() => setPlaying((p) => !p)}>{icon(playing ? "pause" : "play")}</button>
          <span className="num tc">{tc(time)}</span>
          <span className="spacer" />
          <button className="tbtn" title="Start here (I)" onClick={() => setStart(time)}>Start here</button>
          <button className="tbtn" title="End here (O)" onClick={() => setEnd(time)}>End here</button>
          <span className="num len">{tc(outT - inT)}</span>
          <button className="push" title="Add to timeline (Return)" onClick={add} disabled={dur === 0}>Add to timeline</button>
        </div>
      </div>
    </main>
  );
}
