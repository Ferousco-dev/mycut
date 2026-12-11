// The timeline: tracks, clips, and dragging to move and trim them.

import { useMemo, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import type { Clip, Project, Track } from "./api";
import { TICKS, allTracks, projectLength, secs, ticks } from "./api";
import { Icon } from "./controls";
import { baseName } from "./library";
import { ClipSound } from "./wave";

export function Timeline({ project, pps, playhead, selected, onSeek, onSelect, run }: {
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
  // The clips redraw when the project or a drag changes, not on every frame
  // of playback: only the playhead line moves then.
  const lanes = useMemo(() => (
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
                {c.transition && <span className="tr" aria-hidden="true" title={c.transition.kind.replace("_", " ")} style={{ width: Math.max(6, secs(c.transition.length) / 2 * pps) }} />}
                {c.keys && [...new Set(Object.values(c.keys).flat().map((k) => k.at))]
                  .filter((at) => (c.speed ?? 1) > 0 && at >= c.source_start && at <= c.source_start + c.duration * (c.speed ?? 1))
                  .map((at) => <span key={at} className="kf" aria-hidden="true" style={{ left: secs((at - c.source_start) / (c.speed ?? 1)) * pps }} />)}
                {c.content.type === "media" && (kind === "audio" || t.kind === "main")
                  && project.media.some((m) => c.content.type === "media" && m.id === c.content.media && m.kind !== "image") && (
                  <ClipSound clip={c} media={c.content.media} pps={pps} width={w} locked={t.locked} run={run} />
                )}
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
  // The drag handlers above read only these, so the list is complete.
  ), [project, pps, trim, moving, selected, run, onSelect, fps]);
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
          {lanes}
          {(project.timeline.markers ?? []).map((m) => (
            <button key={m.id} className="marker" style={{ ["--x" as string]: `${secs(m.at) * pps}px` }}
              title={m.note ? `${m.note} (Option-click to remove)` : "Marker (Option-click to remove)"} aria-label={m.note || "Marker"}
              onClick={(e) => { if (e.altKey) void run("marker.remove", { marker: m.id }); else onSeek(m.at); }} />
          ))}
          <div className="playhead" style={{ ["--x" as string]: `${secs(playhead) * pps}px` }} />
        </div>
      </div>
    </section>
  );
}
