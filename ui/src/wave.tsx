// A clip's sound on the timeline: its wave, a volume line you drag up and
// down, and fade handles you drag in from the corners.

import { useEffect, useRef, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import type { Clip } from "./api";
import { TICKS, api, inApp, secs, sourceAt } from "./api";
import { valueAt } from "./keys";

/** Loudness values per second in a wave (matches the Rust side). */
const PER_SECOND = 100;
/** The volume line's range: silent at the bottom, +12 dB (4x) at the top. */
const FLOOR_DB = -40;
const TOP_DB = 12;
/** Widest canvas drawn; wider clips are stretched. */
const MAX_CANVAS = 4096;

const waves = new Map<number, Promise<Uint8Array>>();

/** A pretend wave for the browser preview, steady per media id. */
function demoWave(media: number): Uint8Array {
  const out = new Uint8Array(PER_SECOND * 600);
  let seed = media * 9301 + 49297;
  for (let i = 0; i < out.length; i++) {
    seed = (seed * 9301 + 49297) % 233280;
    const phrase = Math.sin(i / 37) * 0.5 + 0.5;
    out[i] = Math.round(120 + phrase * 90 + (seed / 233280) * 40);
  }
  return out;
}

function useWave(media: number | null): Uint8Array | null {
  const [wave, setWave] = useState<Uint8Array | null>(null);
  useEffect(() => {
    if (media === null) return;
    let live = true;
    let job = waves.get(media);
    if (!job) {
      job = inApp ? api.peaks(media) : Promise.resolve(demoWave(media));
      waves.set(media, job);
      job.catch(() => waves.delete(media));
    }
    job.then((w) => { if (live) setWave(w); }, () => {});
    return () => { live = false; };
  }, [media]);
  return wave;
}

const toDb = (v: number) => (v <= 0 ? -Infinity : 20 * Math.log10(v));
const fromDb = (db: number) => (db <= FLOOR_DB ? 0 : 10 ** (db / 20));
const showDb = (v: number) => (v <= 0 ? "Silent" : `${toDb(v) >= 0 ? "+" : ""}${toDb(v).toFixed(1)} dB`);
/** Height of a volume as a share of the clip, 0 at the bottom. */
const levelOf = (v: number) => Math.max(0, Math.min(1, (toDb(v) - FLOOR_DB) / (TOP_DB - FLOOR_DB)));

/** The clip's own loudness at a timeline time: volume or volume keys, then fades. */
function gainAt(c: Clip, t: number, volume: number, fadeIn: number, fadeOut: number): number {
  let g = valueAt(c.keys?.volume, sourceAt(c, t)) ?? volume;
  const into = t - c.start;
  const left = c.start + c.duration - t;
  if (fadeIn > 0 && into < fadeIn) g *= Math.max(0, into / fadeIn);
  if (fadeOut > 0 && left < fadeOut) g *= Math.max(0, left / fadeOut);
  return g;
}

export function ClipSound({ clip, media, pps, width, locked, run }: {
  clip: Clip; media: number; pps: number; width: number; locked: boolean;
  run: (tool: string, args?: Record<string, unknown>) => Promise<unknown>;
}) {
  const wave = useWave(media);
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  // Live values while dragging, before the edit is sent.
  const [drag, setDrag] = useState<{ volume?: number; fadeIn?: number; fadeOut?: number } | null>(null);
  const volume = drag?.volume ?? clip.volume;
  const fadeIn = drag?.fadeIn ?? clip.fade_in;
  const fadeOut = drag?.fadeOut ?? clip.fade_out;
  const keyed = (clip.keys?.volume?.length ?? 0) > 0;
  const speed = clip.speed ?? 1;

  useEffect(() => {
    const el = canvas.current;
    if (!el) return;
    const w = Math.max(1, Math.min(MAX_CANVAS, Math.round(width)));
    const h = el.clientHeight || 20;
    const dpr = window.devicePixelRatio || 1;
    el.width = w * dpr;
    el.height = h * dpr;
    const g = el.getContext("2d");
    if (!g) return;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, w, h);
    if (!wave || speed === 0) return;
    const ticksPerPx = clip.duration / w;
    g.fillStyle = "rgba(255, 255, 255, .42)";
    for (let x = 0; x < w; x++) {
      const t = clip.start + x * ticksPerPx;
      const a = Math.floor(secs(sourceAt(clip, t)) * PER_SECOND);
      const b = Math.max(a + 1, Math.floor(secs(sourceAt(clip, t + ticksPerPx)) * PER_SECOND));
      let peak = 0;
      for (let i = a; i < b && i < wave.length; i++) peak = Math.max(peak, wave[i] ?? 0);
      // Peaks are -60..0 dB as 0..255; the clip's gain shifts them.
      const gain = gainAt(clip, t, volume, fadeIn, fadeOut);
      const level = gain <= 0 ? 0 : Math.max(0, Math.min(1, (peak / 255) + toDb(gain) / 60));
      if (level > 0) g.fillRect(x, h - level * h, 1, level * h);
    }
  }, [wave, clip, width, volume, fadeIn, fadeOut, speed]);

  const drag1 = (e: ReactPointerEvent<HTMLElement>, onMove: (dx: number, dy: number) => void, onUp: () => void) => {
    if (e.button !== 0 || locked) return;
    e.stopPropagation();
    e.preventDefault();
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    const x0 = e.clientX, y0 = e.clientY;
    const move = (m: PointerEvent) => onMove(m.clientX - x0, m.clientY - y0);
    const up = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
      onUp();
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
  };

  const dragVolume = (e: ReactPointerEvent<HTMLElement>) => {
    const h = box.current?.clientHeight ?? 20;
    const start = levelOf(clip.volume);
    let v = clip.volume;
    drag1(e, (_, dy) => {
      const db = FLOOR_DB + Math.max(0, Math.min(1, start - dy / h)) * (TOP_DB - FLOOR_DB);
      // Snaps to normal volume near 0 dB.
      v = Math.abs(db) < 0.6 ? 1 : Math.min(4, fromDb(db));
      setDrag({ volume: v });
    }, () => {
      setDrag(null);
      if (Math.abs(v - clip.volume) > 0.001) void run("clip.set", { clip: clip.id, volume: Number(v.toFixed(3)) });
    });
  };

  const dragFade = (e: ReactPointerEvent<HTMLElement>, end: "in" | "out") => {
    const from = end === "in" ? clip.fade_in : clip.fade_out;
    const other = end === "in" ? clip.fade_out : clip.fade_in;
    let f = from;
    drag1(e, (dx) => {
      const px = end === "in" ? dx : -dx;
      f = Math.max(0, Math.min(clip.duration - other, from + (px / pps) * TICKS));
      if (f < (6 / pps) * TICKS) f = 0;
      setDrag(end === "in" ? { fadeIn: f } : { fadeOut: f });
    }, () => {
      setDrag(null);
      if (f !== from) void run("clip.fade", { clip: clip.id, [end]: Number(secs(f).toFixed(3)) });
    });
  };

  const inPx = secs(fadeIn) * pps;
  const outPx = secs(fadeOut) * pps;
  const lineTop = `${(1 - levelOf(volume)) * 100}%`;
  return (
    <div ref={box} className="sound" aria-hidden="true">
      <canvas ref={canvas} />
      {!keyed && (
        <span className={`vol-line ${drag?.volume !== undefined ? "live" : ""}`} style={{ top: lineTop }}
          title={`Volume ${showDb(volume)}. Drag up or down.`} onPointerDown={dragVolume}>
          {drag?.volume !== undefined && <b className="num">{showDb(volume)}</b>}
        </span>
      )}
      {!locked && width > 40 && <>
        <span className="fade-knob" style={{ left: Math.max(2, inPx) }} title="Drag to fade in" onPointerDown={(e) => dragFade(e, "in")} />
        <span className="fade-knob" style={{ right: Math.max(2, outPx) }} title="Drag to fade out" onPointerDown={(e) => dragFade(e, "out")} />
      </>}
      {inPx > 1 && <svg className="fade-ramp" style={{ left: 0, width: inPx }} viewBox="0 0 10 10" preserveAspectRatio="none"><path d="M0 10 L10 0" /></svg>}
      {outPx > 1 && <svg className="fade-ramp" style={{ right: 0, width: outPx }} viewBox="0 0 10 10" preserveAspectRatio="none"><path d="M0 0 L10 10" /></svg>}
    </div>
  );
}
