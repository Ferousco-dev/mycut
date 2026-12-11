// The Export sheet: pick a format, watch progress, show the file in Finder.

import { useEffect, useState } from "react";
import type { Project } from "./api";
import { api, asFailure, inApp, timecode } from "./api";

type Phase =
  | { kind: "pick" }
  | { kind: "running"; progress: number; path: string }
  | { kind: "done"; path: string }
  | { kind: "failed"; message: string };

export function ExportSheet({ project, length, onClose }: { project: Project; length: number; onClose: () => void }) {
  const [codec, setCodec] = useState<"h264" | "hevc">("h264");
  const [even, setEven] = useState(true);
  const [phase, setPhase] = useState<Phase>({ kind: "pick" });
  const s = project.settings;
  const fps = s.frame_rate.num / s.frame_rate.den;

  useEffect(() => {
    if (!inApp) return;
    return api.onExport({
      progress: (p) => setPhase((ph) => (ph.kind === "running" ? { ...ph, progress: p } : ph)),
      done: (path) => setPhase({ kind: "done", path }),
      failed: (f) => setPhase(f.code === "cancelled" ? { kind: "pick" } : { kind: "failed", message: f.message }),
    });
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && phase.kind !== "running") { e.stopImmediatePropagation(); onClose(); }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [phase.kind, onClose]);

  const start = async () => {
    if (!inApp) { setPhase({ kind: "failed", message: "This is a preview. Open the MyCut app to export." }); return; }
    try {
      const { path } = await api.export(codec, even);
      setPhase({ kind: "running", progress: 0, path });
    } catch (e) {
      setPhase({ kind: "failed", message: asFailure(e).message });
    }
  };
  const name = (p: string) => p.split("/").pop() ?? p;

  return (
    <div className="sheet-wrap" role="presentation" onPointerDown={(e) => { if (e.target === e.currentTarget && phase.kind !== "running") onClose(); }}>
      <div className="sheet" role="dialog" aria-modal="true" aria-label="Export video">
        <h3>Export video</h3>
        {phase.kind === "pick" && <>
          <div className="seg" role="radiogroup" aria-label="Format">
            <button role="radio" aria-checked={codec === "h264"} onClick={() => setCodec("h264")}>H.264</button>
            <button role="radio" aria-checked={codec === "hevc"} onClick={() => setCodec("hevc")}>HEVC</button>
          </div>
          <p className="note">{codec === "h264" ? "Plays everywhere." : "About half the size. Plays on newer phones and Macs."}</p>
          <dl className="facts num">
            <dt>Size</dt><dd>{s.width} × {s.height}</dd>
            <dt>Frame rate</dt><dd>{Number.isInteger(fps) ? fps : fps.toFixed(2)} fps</dd>
            <dt>Length</dt><dd>{timecode(length, fps)}</dd>
            <dt>Saves to</dt><dd>Movies › MyCut</dd>
          </dl>
          <label className="check">
            <input type="checkbox" checked={even} onChange={(e) => setEven(e.target.checked)} />
            Even out loudness for social (-14 LUFS)
          </label>
          <div className="sheet-actions">
            <button className="push plain" onClick={onClose}>Cancel</button>
            <button className="push" onClick={() => void start()} disabled={length === 0} autoFocus>Export</button>
          </div>
        </>}
        {phase.kind === "running" && <>
          <p className="note">Saving {name(phase.path)}</p>
          <div className="progress" role="progressbar" aria-valuenow={Math.round(phase.progress * 100)} aria-valuemin={0} aria-valuemax={100}>
            <span style={{ width: `${phase.progress * 100}%` }} />
          </div>
          <div className="sheet-actions">
            <span className="num note">{Math.round(phase.progress * 100)}%</span>
            <span className="spacer" />
            <button className="push plain" onClick={() => void api.cancelExport()}>Stop</button>
          </div>
        </>}
        {phase.kind === "done" && <>
          <p className="note">Saved {name(phase.path)} in Movies › MyCut.</p>
          <div className="sheet-actions">
            <button className="push plain" onClick={() => void api.reveal(phase.path).catch(() => undefined)}>Show in Finder</button>
            <button className="push" onClick={onClose} autoFocus>Done</button>
          </div>
        </>}
        {phase.kind === "failed" && <>
          <p className="note error">{phase.message}</p>
          <div className="sheet-actions">
            <button className="push plain" onClick={onClose}>Close</button>
            <button className="push" onClick={() => setPhase({ kind: "pick" })}>Try again</button>
          </div>
        </>}
      </div>
    </div>
  );
}
