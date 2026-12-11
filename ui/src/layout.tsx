// Resizable panels. Every panel edge can be dragged; sizes are remembered
// on this Mac and a double-click puts an edge back where it started.

import { useCallback, useEffect, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";

export interface Layout { side: number; browser: number; insp: number; tl: number }
type Key = keyof Layout;

const DEFAULTS: Layout = { side: 200, browser: 300, insp: 290, tl: 330 };
const STORE = "mycut.layout.v1";
/** Room the viewer always keeps, so no drag can squash it away. */
const VIEWER_MIN = 360;
const TOP_MIN = 240;
const BAR = 52;
const TOOLS = 34;

const LIMITS: Record<Key, [number, number]> = {
  side: [150, 340],
  browser: [200, 560],
  insp: [240, 460],
  tl: [150, 900],
};

function clampAll(l: Layout): Layout {
  const lim = (k: Key, v: number) => Math.min(LIMITS[k][1], Math.max(LIMITS[k][0], Math.round(v)));
  const out = { side: lim("side", l.side), browser: lim("browser", l.browser), insp: lim("insp", l.insp), tl: lim("tl", l.tl) };
  // Shrink the side panels if the window is too narrow for the viewer.
  const spare = window.innerWidth - VIEWER_MIN - out.side - out.browser - out.insp;
  if (spare < 0) out.browser = Math.max(LIMITS.browser[0], out.browser + spare);
  out.tl = Math.min(out.tl, Math.max(LIMITS.tl[0], window.innerHeight - BAR - TOOLS - TOP_MIN));
  return out;
}

function load(): Layout {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(STORE) ?? "null");
    if (raw && typeof raw === "object") {
      const pick = (k: Key) => {
        const v = (raw as Record<string, unknown>)[k];
        return typeof v === "number" && Number.isFinite(v) ? v : DEFAULTS[k];
      };
      return clampAll({ side: pick("side"), browser: pick("browser"), insp: pick("insp"), tl: pick("tl") });
    }
  } catch { /* a bad saved value just means the defaults */ }
  return clampAll(DEFAULTS);
}

export function useLayout() {
  const [layout, setLayout] = useState<Layout>(load);
  useEffect(() => { localStorage.setItem(STORE, JSON.stringify(layout)); }, [layout]);
  useEffect(() => {
    const fit = () => setLayout((l) => clampAll(l));
    window.addEventListener("resize", fit);
    return () => window.removeEventListener("resize", fit);
  }, []);
  const [sideHidden, setSideHidden] = useState(() => localStorage.getItem(`${STORE}.side-hidden`) === "1");
  useEffect(() => { localStorage.setItem(`${STORE}.side-hidden`, sideHidden ? "1" : "0"); }, [sideHidden]);
  const toggleSide = useCallback(() => setSideHidden((h) => !h), []);
  const set = useCallback((k: Key, v: number) => setLayout((l) => clampAll({ ...l, [k]: v })), []);
  const reset = useCallback((k: Key) => setLayout((l) => clampAll({ ...l, [k]: DEFAULTS[k] })), []);
  const style = {
    gridTemplateColumns: `${sideHidden ? 0 : layout.side}px ${layout.browser}px minmax(0, 1fr) ${layout.insp}px`,
    gridTemplateRows: `${BAR}px minmax(0, 1fr) ${TOOLS}px ${layout.tl}px`,
  };
  const shown = { ...layout, side: sideHidden ? 0 : layout.side };
  return { layout: shown, set, reset, style, sideHidden, toggleSide };
}

/**
 * A thin, invisible handle on a panel edge. `grow` is +1 when dragging
 * right (or down) makes the panel bigger, -1 when it makes it smaller.
 */
export function Splitter({ edge, at, size, grow, label, onSize, onReset }: {
  edge: "x" | "y"; at: React.CSSProperties; size: number; grow: 1 | -1; label: string;
  onSize: (v: number) => void; onReset: () => void;
}) {
  const start = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    const from = edge === "x" ? e.clientX : e.clientY;
    const base = size;
    document.body.classList.add(edge === "x" ? "resizing-x" : "resizing-y");
    const move = (m: PointerEvent) => onSize(base + grow * ((edge === "x" ? m.clientX : m.clientY) - from));
    const up = () => {
      document.body.classList.remove("resizing-x", "resizing-y");
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
  };
  const step = edge === "x" ? ["ArrowLeft", "ArrowRight"] : ["ArrowUp", "ArrowDown"];
  return (
    <div
      className={`split split-${edge}`}
      style={at}
      role="separator"
      aria-orientation={edge === "x" ? "vertical" : "horizontal"}
      aria-label={label}
      aria-valuenow={size}
      tabIndex={0}
      title="Drag to resize. Double-click to reset."
      onPointerDown={start}
      onDoubleClick={onReset}
      onKeyDown={(e) => {
        const i = step.indexOf(e.key);
        if (i < 0) return;
        e.preventDefault();
        onSize(size + grow * (i === 0 ? -16 : 16));
      }}
    />
  );
}
