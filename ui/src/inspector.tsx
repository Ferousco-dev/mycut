// The inspector: settings for the selected clip, or the project, and the
// list of recent changes.

import { useEffect, useState } from "react";
import type { Clip, Prop, Snapshot, Track } from "./api";
import { TRANSITIONS, authorName, pose, secs, sourceAt, ticks, timecode } from "./api";
import { Icon, Section, Slider } from "./controls";
import { CaptionStyle, TextStyleRows } from "./textstyle";
import { Select } from "./select";

/** A tool or move name as a menu label: "slide_left" reads "Slide left". */
const nice = (k: string) => k.replace("_", " ").replace(/^./, (c) => c.toUpperCase());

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

export function Inspector({ snap, clip, track, fps, length, run, playhead, reverse, duck }: {
  snap: Snapshot; clip: Clip | null; track: Track | null; fps: number; length: number;
  run: (tool: string, args?: Record<string, unknown>) => Promise<unknown>; playhead: number;
  reverse: (clip: number) => Promise<void>;
  duck: () => Promise<void>;
}) {
  const set = (args: Record<string, unknown>) => clip && void run("clip.set", { clip: clip.id, ...args });
  // Keyframes: a setting with keys edits the key at the playhead instead.
  const inside = !!clip && playhead >= clip.start && playhead <= clip.start + clip.duration;
  const now = clip ? pose(clip, inside ? playhead : clip.start) : null;
  const keyHere = (p: Prop) => {
    if (!clip || !inside) return false;
    const at = sourceAt(clip, playhead);
    return (clip.keys?.[p] ?? []).some((k) => Math.abs(k.at - at) <= ticks(0.02));
  };
  const change = (p: Prop, value: number, plain: Record<string, unknown>) => {
    if (!clip) return;
    if ((clip.keys?.[p]?.length ?? 0) > 0 && inside) void run("key.set", { clip: clip.id, prop: p, at: secs(playhead), value, ease: "in_out" });
    else set(plain);
  };
  const keyButton = (p: Prop, value: number) => clip && (
    <button className={`keybtn${keyHere(p) ? " on" : ""}${(clip.keys?.[p]?.length ?? 0) > 0 ? " has" : ""}`} disabled={!inside}
      aria-pressed={keyHere(p)} aria-label={`${keyHere(p) ? "Remove" : "Add"} ${p} keyframe at the playhead`}
      title={inside ? (keyHere(p) ? "Remove keyframe" : "Add keyframe here") : "Move the playhead over this clip to add keyframes"}
      onClick={() => void run(keyHere(p) ? "key.remove" : "key.set", { clip: clip.id, prop: p, at: secs(playhead), value, ease: "in_out" })}>
      <Icon id="key" />
    </button>
  );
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
            <Slider label="Volume" value={now!.volume} min={0} max={2} step={0.01} show={pct} onCommit={(v) => change("volume", v, { volume: v })} extra={keyButton("volume", now!.volume)} />
          )}
          {!(clip.content.type === "media" && clip.content.kind === "audio") && <>
            <Slider label="Opacity" value={now!.opacity} min={0} max={1} step={0.01} show={pct} onCommit={(v) => change("opacity", v, { opacity: v })} extra={keyButton("opacity", now!.opacity)} />
            <Slider label="Scale" value={now!.scale} min={0.1} max={4} step={0.01} show={pct} onCommit={(v) => change("scale", v, { scale: v })} extra={keyButton("scale", now!.scale)} />
            <Slider label="Rotation" value={now!.rotation} min={-180} max={180} step={1} show={(v) => `${Math.round(v)}°`} onCommit={(v) => change("rotation", v, { rotation: v })} extra={keyButton("rotation", now!.rotation)} />
            <Slider label="X" value={now!.x} min={-1} max={1} step={0.01} show={(v) => v.toFixed(2)} onCommit={(v) => change("x", v, { x: v })} extra={keyButton("x", now!.x)} />
            <Slider label="Y" value={now!.y} min={-1} max={1} step={0.01} show={(v) => v.toFixed(2)} onCommit={(v) => change("y", v, { y: v })} extra={keyButton("y", now!.y)} />
          </>}
        </Section>
      )}
      {clip && track?.kind === "main" && track.clips[0]?.id !== clip.id && (
        <Section title="Cut before">
          <div className="row wide"><label>Style</label>
            <Select label="Transition style" value={clip.transition?.kind ?? ""}
              options={[{ value: "", label: "Plain cut" }, ...TRANSITIONS.map((k) => ({ value: k, label: nice(k) }))]}
              onChange={(v) => void run("clip.transition", { clip: clip.id, kind: v || "none", length: secs(clip.transition?.length ?? ticks(0.5)) })} />
          </div>
          {clip.transition && (
            <Slider label="Length" value={secs(clip.transition.length)} min={0.1} max={2} step={0.1} show={sec}
              onCommit={(v) => void run("clip.transition", { clip: clip.id, kind: clip.transition!.kind, length: v })} />
          )}
          {clip.content.type === "media" && clip.content.kind === "video" && (
            <div className="row actions">
              <span className="note">Sound across the cut</span>
              <button className="push plain" title="This clip's sound starts 1 s before its picture"
                onClick={() => void run("cut.split", { clip: clip.id, kind: "j", length: 1 })}>J cut</button>
              <button className="push plain" title="The clip before keeps sounding 1 s into this one"
                onClick={() => void run("cut.split", { clip: clip.id, kind: "l", length: 1 })}>L cut</button>
            </div>
          )}
        </Section>
      )}
      {clip && !(clip.content.type === "media" && clip.content.kind === "audio") && (
        <Section title="Animate">
          {([["in", "Arrives", ["fade", "pop", "zoom", "slide_left", "slide_right", "slide_up", "slide_down"]],
             ["out", "Leaves", ["fade", "pop", "zoom", "slide_left", "slide_right", "slide_up", "slide_down"]],
             ["over", "Across", ["push_in", "pull_out"]]] as const).map(([arg, label, moves]) => (
            <div className="row wide" key={arg}><label>{label}</label>
              <Select label={label} value="" placeholder="Choose…"
                options={moves.map((m) => ({ value: m, label: nice(m) }))}
                onChange={(v) => void run("clip.animate", { clip: clip.id, [arg]: v })} />
            </div>
          ))}
          {clip.keys && Object.values(clip.keys).some((k) => k.length > 0) && (
            <div className="row actions">
              <button className="push plain" onClick={() => void run("key.clear", { clip: clip.id })}>Clear animation</button>
            </div>
          )}
          <p className="note">Or use the diamonds above to set your own keyframes at the playhead.</p>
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
          {clip.content.type === "media" && clip.content.kind !== "image" && (clip.speed ?? 1) > 0 && (
            <Slider label="Speed" value={clip.speed ?? 1} min={0.25} max={4} step={0.05} show={(v) => `${v.toFixed(2)}×`}
              onCommit={(v) => void run("clip.speed", { clip: clip.id, speed: v })} />
          )}
          {clip.content.type === "media" && clip.content.kind === "video" && (clip.speed ?? 1) > 0 && (
            <div className="row actions">
              <button className="push plain" disabled={!inside} title={inside ? undefined : "Move the playhead over this clip first"}
                onClick={() => void run("clip.freeze", { clip: clip.id, at: secs(playhead), length: 2 })}>Freeze frame</button>
              <button className="push plain" onClick={() => void reverse(clip.id)}>Reverse</button>
              {(clip.volume > 0 || (clip.keys?.volume?.length ?? 0) > 0) && (
                <button className="push plain" onClick={() => void run("clip.detach_audio", { clip: clip.id })}>Detach sound</button>
              )}
            </div>
          )}
          {(clip.speed ?? 1) === 0 && <p className="note">Freeze frame: holds one picture.</p>}
          {track?.kind === "audio" && (
            <div className="row actions">
              <button className="push plain" title="Lower every sound track while someone talks on the main track"
                onClick={() => void duck()}>Duck under speech</button>
            </div>
          )}
          {track && <div className="row wide"><label>Track</label><span className="field">{track.kind === "main" ? "Main" : track.kind === "audio" ? "Audio" : "Overlay"}</span></div>}
        </Section>
      )}
      {!clip && (
        <Section title="Project">
          <div className="row wide"><label>Size</label>
            <Select label="Canvas size" value={sizeKey}
              options={[
                ...(SIZES.some((z) => `${z.w}x${z.h}` === sizeKey) ? [] : [{ value: sizeKey, label: `${s.width} × ${s.height}` }]),
                ...SIZES.map((z) => ({ value: `${z.w}x${z.h}`, label: z.label })),
              ]}
              onChange={(v) => { const [w, h] = v.split("x").map(Number); void run("project.set", { width: w, height: h }); }} />
          </div>
          <div className="row wide"><label>Frame rate</label>
            <Select label="Frame rate" value={String(RATES.find((r) => Math.abs(r - rate) < 0.01) ?? rate)}
              options={RATES.map((r) => ({ value: String(r), label: `${r} fps` }))}
              onChange={(v) => void run("project.set", { fps: Number(v) })} />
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
