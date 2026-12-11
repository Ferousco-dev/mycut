// Talking to the Rust side. The screens never change the project directly:
// they ask for a tool by id and get the new state back.

import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { CSSProperties } from "react";
import type { Fx, Keys, Prop, TransitionKind } from "./keys";
import { transitionFx, valueAt } from "./keys";

export const TICKS = 120_000;
export const secs = (ticks: number) => ticks / TICKS;
export const ticks = (seconds: number) => Math.round(seconds * TICKS);

export type MediaKind = "video" | "audio" | "image";
export type TrackKind = "main" | "overlay" | "audio";

export interface Credit { title: string; creator: string; license: string; url: string; line: string }
export interface MediaAsset { id: number; path: string; kind: MediaKind; duration: number | null; credit?: Credit }
export type Shelf = "music" | "effects" | "stickers";
export interface Found {
  id: string; shelf: Shelf; title: string; creator: string; license: string; line: string;
  page: string; file: string; preview: string; seconds: number | null; ext: string;
}
export interface Transform { x: number; y: number; scale: number; rotation_deg: number }
export type ClipContent =
  | { type: "media"; media: number; kind: MediaKind }
  | ({ type: "text" } & TextStyle);
export interface TextStyle {
  text: string; font: string; size: number; color: string;
  bold: boolean; caps: boolean;
  /** Share of the text size, 0 to 0.25. */
  outline: number; outline_color: string;
  /** 0 to 1. */
  shadow: number;
  /** "#rrggbbaa"; alpha 00 means no box. */
  background: string;
  /** When each word is spoken, in ticks of the clip's own time. */
  words?: number[];
  /** How the words appear as they're spoken. */
  animate?: WordStyle;
  /** "#rrggbbaa" for the spoken word in karaoke. */
  highlight?: string;
}
export type WordStyle = "none" | "karaoke" | "pop";
export type FilterName = "none" | "mono" | "noir" | "warm" | "cool" | "vivid" | "fade" | "chrome";
export interface Look {
  brightness: number; contrast: number; saturation: number; warmth: number;
  blur: number; vignette: number; filter: FilterName;
  film: string | null; film_amount: number;
}
export const NEUTRAL: Look = { brightness: 0, contrast: 1, saturation: 1, warmth: 0, blur: 0, vignette: 0, filter: "none", film: null, film_amount: 1 };
export interface Clip {
  id: number; content: ClipContent; start: number; duration: number; source_start: number;
  volume: number; opacity: number; transform: Transform;
  look: Look; fade_in: number; fade_out: number;
  keys?: Keys;
  /** Footage seconds per timeline second; missing means 1, 0 is a freeze frame. */
  speed?: number;
  /** The cut into this main-track clip. `length` in ticks, centred on the cut. */
  transition?: { kind: TransitionKind; length: number };
}

/**
 * Main-track clips to draw at a time: one, or two across a transition,
 * each with what the transition does to it. Matches the export plan.
 */
export function mainAt(clips: Clip[], t: number): { clip: Clip; fx: Fx | null; inside: boolean }[] {
  const half = (i: number) => {
    const c = clips[i], prev = clips[i - 1];
    if (!c?.transition || !prev) return 0;
    return Math.min(c.transition.length, prev.duration, c.duration) / 2;
  };
  const out: { clip: Clip; fx: Fx | null; inside: boolean }[] = [];
  clips.forEach((c, i) => {
    const lead = half(i), tail = half(i + 1), end = c.start + c.duration;
    if (t < c.start - lead || t >= end + tail) return;
    let fx: Fx | null = null;
    if (lead > 0 && t < c.start + lead) fx = transitionFx(c.transition!.kind, true, (t - (c.start - lead)) / (2 * lead));
    else if (tail > 0 && t >= end - tail) fx = transitionFx(clips[i + 1]!.transition!.kind, false, (t - (end - tail)) / (2 * tail));
    out.push({ clip: c, fx, inside: t >= c.start && t < end });
  });
  return out;
}

/** Where in the source a timeline time falls, in ticks, with the clip's speed. */
export function sourceAt(c: Clip, t: number): number {
  return c.source_start + Math.round((t - c.start) * (c.speed ?? 1));
}
export type { Ease, Fx, Key, Keys, Prop, TransitionKind } from "./keys";
export { TRANSITIONS } from "./keys";
export { ease, valueAt } from "./keys";
export interface Track { id: number; kind: TrackKind; muted: boolean; hidden: boolean; locked: boolean; captions?: boolean; clips: Clip[] }
export interface Project {
  settings: { width: number; height: number; frame_rate: { num: number; den: number } };
  media: MediaAsset[];
  timeline: { main: Track; overlays: Track[]; audio: Track[]; markers?: Marker[] };
}
/** A note pinned to a moment. `at` in ticks. */
export interface Marker { id: number; at: number; note?: string }
export type Author = "user" | "cli" | { agent: string };
export interface Change { label: string; author: Author }
export interface Snapshot { path: string; project: Project; history: Change[] }
export interface Param { name: string; kind: string; required: boolean; help: string }
export interface Tool { id: string; title: string; kind: "edit" | "view"; words: string[]; params: Param[] }
export interface Failure { code: string; message: string }

export const inApp = "__TAURI_INTERNALS__" in window;

export const api = {
  state: () => invoke<Snapshot>("state"),
  refresh: () => invoke<Snapshot | null>("refresh"),
  run: (tool: string, args: Record<string, unknown> = {}) =>
    invoke<{ result: unknown; state: Snapshot }>("run_tool", { tool, args }),
  tools: (query: string) => invoke<Tool[]>("tools", { query }),
  onDrop: (fn: (files: { path: string; kind: MediaKind }[]) => void) =>
    listen<{ path: string; kind: MediaKind }[]>("media-dropped", (e) => fn(e.payload)),
  export: (codec: "h264" | "hevc", evenLoudness: boolean) => invoke<{ path: string }>("export", { codec, evenLoudness }),
  cancelExport: () => invoke<null>("cancel_export"),
  /** Finds pauses on the main track and cuts them, in one undo step. */
  /** Renders a silent reversed copy of a video clip and plays that instead. */
  /** How loud a media file is every 10 ms, 0 to 255, for drawing its wave. */
  peaks: (media: number) => invoke<ArrayBuffer>("peaks", { media }).then((b) => new Uint8Array(b)),
  /** The file the viewer plays for a video: a light copy when the original is big. */
  previewFile: (media: number) => invoke<string>("preview_file", { media }),
  reverseClip: (clip: number) => invoke<{ state: Snapshot }>("reverse_clip", { clip }),
  /** Lowers music on sound tracks while someone talks. */
  duckMusic: () => invoke<{ talk: number; state: Snapshot }>("duck_music"),
  cutPauses: () => invoke<{ pauses: number; seconds: number; state: Snapshot }>("cut_pauses"),
  librarySearch: (shelf: Shelf, query: string, page = 1) => invoke<Found[]>("library_search", { shelf, query, page }),
  libraryAdd: (shelf: Shelf, id: string) => invoke<{ result: unknown; state: Snapshot }>("library_add", { shelf, id }),
  /** Readies a film look (about 1 MB the first time) and returns its red, green and blue curves. */
  filmLook: (name: string) => invoke<number[][]>("film_look", { name }),
  /** Captions the timeline's speech on this Mac. Stop with cancelExport. */
  captions: () => invoke<null>("captions"),
  onCaptions: (fns: { progress: (p: number) => void; done: (lines: number, state: Snapshot) => void; failed: (f: Failure) => void }) => {
    const offs = [
      listen<number>("captions-progress", (e) => fns.progress(e.payload)),
      listen<{ lines: number; state: Snapshot }>("captions-done", (e) => fns.done(e.payload.lines, e.payload.state)),
      listen<Failure>("captions-failed", (e) => fns.failed(e.payload)),
    ];
    return () => { for (const off of offs) void off.then((f) => f()); };
  },
  reveal: (path: string) => invoke<null>("reveal", { path }),
  onExport: (fns: { progress: (p: number) => void; done: (path: string) => void; failed: (f: Failure) => void }) => {
    const offs = [
      listen<number>("export-progress", (e) => fns.progress(e.payload)),
      listen<string>("export-done", (e) => fns.done(e.payload)),
      listen<Failure>("export-failed", (e) => fns.failed(e.payload)),
    ];
    return () => { for (const off of offs) void off.then((f) => f()); };
  },
};

/** The ready-made filters, in the order the library shows them. */
export const FILTERS: { id: FilterName; label: string }[] = [
  { id: "none", label: "None" }, { id: "vivid", label: "Vivid" }, { id: "warm", label: "Warm" },
  { id: "cool", label: "Cool" }, { id: "fade", label: "Faded" }, { id: "chrome", label: "Chrome" },
  { id: "mono", label: "Mono" }, { id: "noir", label: "Noir" },
];

const FILTER_CSS: Record<FilterName, string> = {
  none: "", vivid: "saturate(1.6)", warm: "sepia(.3) saturate(1.15)", cool: "saturate(.85) hue-rotate(-12deg) brightness(1.02)",
  fade: "contrast(.85) saturate(.7) brightness(1.06)", chrome: "contrast(1.12) saturate(1.3)",
  mono: "grayscale(1)", noir: "grayscale(1) contrast(1.45)",
};

/**
 * A close CSS match for a look, for the live preview. The export uses Core
 * Image, so colours can differ a little between the two.
 */
export function lookCss(l: Look | undefined, canvasWidthPx: number): string {
  if (!l) return "";
  const parts = [l.film && filmReady(l.film) ? `url(#${filmId(l.film, l.film_amount)})` : "", FILTER_CSS[l.filter]];
  if (l.brightness !== 0) parts.push(`brightness(${1 + l.brightness * 0.6})`);
  if (l.contrast !== 1) parts.push(`contrast(${l.contrast})`);
  if (l.saturation !== 1) parts.push(`saturate(${l.saturation})`);
  if (l.warmth > 0) parts.push(`sepia(${l.warmth * 0.35})`);
  if (l.warmth < 0) parts.push(`hue-rotate(${l.warmth * 18}deg)`);
  if (l.blur > 0) parts.push(`blur(${(l.blur * 30 * canvasWidthPx) / 1920}px)`);
  return parts.filter(Boolean).join(" ");
}

/** Where a clip sits at a timeline time, with its keyframes. */
export function pose(c: Clip, t: number) {
  const s = sourceAt(c, t);
  const v = (p: Prop, base: number) => valueAt(c.keys?.[p], s) ?? base;
  return {
    x: v("x", c.transform.x), y: v("y", c.transform.y), scale: Math.max(0.0001, v("scale", c.transform.scale)),
    rotation: v("rotation", c.transform.rotation_deg), opacity: Math.min(1, Math.max(0, v("opacity", c.opacity))),
    volume: v("volume", c.volume),
  };
}

/** Opacity of a clip at a timeline time, with its keyframes and fades. */
export function fadeAlpha(c: Clip, t: number): number {
  let a = pose(c, t).opacity;
  const into = t - c.start;
  const left = c.start + c.duration - t;
  if (c.fade_in > 0 && into < c.fade_in) a *= Math.max(0, into / c.fade_in);
  if (c.fade_out > 0 && left < c.fade_out) a *= Math.max(0, left / c.fade_out);
  return a;
}

export const mediaUrl = (path: string) => (inApp ? convertFileSrc(path) : "");

export function asFailure(e: unknown): Failure {
  if (e && typeof e === "object" && "message" in e && typeof e.message === "string") {
    const code = "code" in e && typeof e.code === "string" ? e.code : "error";
    return { code, message: e.message };
  }
  return { code: "error", message: "Something went wrong. Try again." };
}

export const authorName = (a: Author) =>
  a === "user" ? "You" : a === "cli" ? "Terminal" : a.agent;

export function allTracks(p: Project): Track[] {
  return [...[...p.timeline.overlays].reverse(), p.timeline.main, ...p.timeline.audio];
}

export function findClip(p: Project, id: number | null): { track: Track; clip: Clip } | null {
  if (id === null) return null;
  for (const track of allTracks(p)) {
    const clip = track.clips.find((c) => c.id === id);
    if (clip) return { track, clip };
  }
  return null;
}

export function projectLength(p: Project): number {
  return Math.max(0, ...allTracks(p).flatMap((t) => t.clips.map((c) => c.start + c.duration)));
}

export function timecode(t: number, fps: number): string {
  const total = Math.max(0, t) / TICKS;
  const f = Math.floor((total % 1) * fps);
  const s = Math.floor(total);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(Math.floor(s / 3600))}:${pad(Math.floor(s / 60) % 60)}:${pad(s % 60)}:${pad(f)}`;
}

/** Reads a media file's length in the web view, since there's no FFmpeg yet. */
export function measure(path: string, kind: MediaKind): Promise<number | null> {
  if (kind === "image") return Promise.resolve(null);
  return new Promise((resolve) => {
    const el = document.createElement(kind === "video" ? "video" : "audio");
    el.preload = "metadata";
    el.onloadedmetadata = () => resolve(Number.isFinite(el.duration) ? el.duration : null);
    el.onerror = () => resolve(null);
    el.src = mediaUrl(path);
  });
}

/** A sample project, so the screens can be previewed in a plain browser. */
export function demoSnapshot(): Snapshot {
  const t = (s: number) => s * TICKS;
  const clip = (id: number, content: ClipContent, start: number, len: number, from = 0): Clip => ({
    id, content, start: t(start), duration: t(len), source_start: t(from), volume: 1, opacity: 1,
    transform: { x: 0, y: 0, scale: 1, rotation_deg: 0 },
    look: { ...NEUTRAL }, fade_in: 0, fade_out: 0,
  });
  const text = (s: string, cap = false): ClipContent => ({
    type: "text", text: s, font: cap ? "System" : "Satoshi", size: cap ? 56 : 64, color: "#ffffffff",
    bold: true, caps: false, outline: cap ? 0.08 : 0, outline_color: "#000000ff", shadow: cap ? 0.5 : 0.6, background: "#00000000",
  });
  const cap = (id: number, s: string, start: number, len: number): Clip =>
    ({ ...clip(id, text(s, true), start, len), transform: { x: 0, y: -0.8, scale: 1, rotation_deg: 0 } });
  const vid = (m: number): ClipContent => ({ type: "media", media: m, kind: "video" });
  return {
    path: "~/Movies/MyCut/Untitled.mycut",
    project: {
      settings: { width: 1920, height: 1080, frame_rate: { num: 30, den: 1 } },
      media: [
        { id: 2, path: "Intro wide.mov", kind: "video", duration: t(18) },
        { id: 3, path: "Screen record.mov", kind: "video", duration: t(41) },
        { id: 4, path: "Desk close.mov", kind: "video", duration: t(9) },
        { id: 5, path: "Low hum bed.wav", kind: "audio", duration: t(130) },
      ],
      timeline: {
        main: { id: 1, kind: "main", muted: false, hidden: false, locked: false,
          clips: [clip(10, vid(2), 0, 18), { ...clip(11, vid(3), 18, 22), transition: { kind: "push_left", length: t(1) } }, clip(12, vid(4), 40, 9)] },
        overlays: [{ id: 6, kind: "overlay", muted: false, hidden: false, locked: false,
          clips: [{ ...clip(13, text("Local AI"), 3, 12), keys: {
            scale: [{ at: t(0), value: 0.3, ease: "pop" }, { at: t(0.4), value: 1, ease: "in_out" }, { at: t(12), value: 1.15 }],
            opacity: [{ at: t(0), value: 0, ease: "out" }, { at: t(0.4), value: 1 }] } }, clip(14, text("So here's the thing about local AI"), 19, 15)] },
          { id: 8, kind: "overlay", muted: false, hidden: false, locked: false, captions: true,
            clips: [cap(16, "Everything here runs on this Mac.", 0.5, 2.5), cap(17, "No uploads, no waiting.", 3.2, 2)] }],
        audio: [{ id: 7, kind: "audio", muted: false, hidden: false, locked: false,
          clips: [clip(15, { type: "media", media: 5, kind: "audio" }, 0, 49)] }],
      },
    },
    history: [
      { label: "Split clip", author: { agent: "Claude Code" } },
      { label: "Add clip", author: "user" },
      { label: "Import media", author: "cli" },
    ],
  };
}

/** A "#rrggbbaa" colour as CSS rgba(). */
export function rgba(hex: string): string {
  const n = (i: number) => parseInt(hex.slice(i, i + 2), 16);
  const a = hex.length >= 9 ? n(7) / 255 : 1;
  return `rgba(${n(1)}, ${n(3)}, ${n(5)}, ${a.toFixed(3)})`;
}

/** How a text clip looks, close to how the export draws it. Sizes are in em. */
export function textCss(t: TextStyle): CSSProperties {
  const box = parseInt(t.background.slice(7, 9) || "00", 16) > 0;
  return {
    color: rgba(t.color),
    fontWeight: t.bold ? 700 : 400,
    textTransform: t.caps ? "uppercase" : "none",
    WebkitTextStroke: t.outline > 0 ? `${t.outline * 2}em ${rgba(t.outline_color)}` : undefined,
    paintOrder: "stroke fill",
    textShadow: t.shadow > 0 ? `0 0.03em 0.12em rgba(0, 0, 0, ${t.shadow})` : "none",
    background: box ? rgba(t.background) : undefined,
    padding: box ? "0.12em 0.3em" : undefined,
    borderRadius: box ? "0.18em" : undefined,
  };
}

/** The CC0 film looks, in the order the Filters page shows them. */
export const FILM_LOOKS: { id: string; label: string }[] = ([
  ["portra_160", "Portra 160"], ["portra_160_plus", "Portra 160+"], ["portra_400", "Portra 400"],
  ["portra_400_plus", "Portra 400+"], ["portra_800", "Portra 800"], ["portra_800_plus", "Portra 800+"],
  ["kodachrome_64", "Kodachrome 64"], ["kodachrome_200", "Kodachrome 200"],
  ["ektachrome_100_gx", "Ektachrome GX"], ["ektachrome_100_vs", "Ektachrome VS"],
  ["elite_chrome_200", "Elite Chrome 200"], ["elite_chrome_400", "Elite Chrome 400"],
  ["elite_color_200", "Elite Color 200"], ["elite_color_400", "Elite Color 400"],
] as const).map(([id, label]) => ({ id, label }));

// Film look curves loaded so far, shared by every screen. The preview draws
// them as an SVG colour table, close to the export but not exact.
const curves = new Map<string, number[][]>();
const listeners = new Set<() => void>();
export const filmReady = (name: string) => curves.has(name);
export const filmCurves = () => curves;
export const filmId = (name: string, amount: number) => `film-${name}-${Math.round(amount * 20) * 5}`;
export function onFilms(fn: () => void): () => void { listeners.add(fn); return () => { listeners.delete(fn); }; }
export async function loadFilm(name: string): Promise<void> {
  if (curves.has(name) || !inApp) return;
  curves.set(name, await api.filmLook(name));
  for (const fn of listeners) fn();
}

/** Seconds as m:ss. */
export const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
