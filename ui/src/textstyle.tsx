// Text style controls, shared by the Text inspector (one line) and the
// Captions page (every caption line at once).

import { useRef } from "react";
import type { TextStyle } from "./api";
import { textCss } from "./api";
import { Slider } from "./controls";
import { Select } from "./select";

export const FONTS = ["System", "Helvetica Neue", "Avenir Next", "Futura", "Georgia", "Menlo", "Impact"];

type Apply = (change: Record<string, unknown>) => void;

const pct = (v: number) => `${Math.round(v * 100)}%`;
const alphaOf = (hex: string) => parseInt(hex.slice(7, 9) || "ff", 16) / 255;
const withAlpha = (rgb: string, a: number) =>
  `${rgb.slice(0, 7)}${Math.round(Math.max(0, Math.min(1, a)) * 255).toString(16).padStart(2, "0")}`;

/** A colour well that sends one edit after you stop picking. */
function Colour({ label, value, onPick }: { label: string; value: string; onPick: (rgb: string) => void }) {
  const timer = useRef(0);
  return (
    <div className="row wide"><label>{label}</label>
      <input type="color" className="swatch-input" aria-label={label} key={value} defaultValue={value.slice(0, 7)}
        onChange={(e) => {
          const v = e.target.value;
          window.clearTimeout(timer.current);
          timer.current = window.setTimeout(() => onPick(v), 350);
        }} />
    </div>
  );
}

function Toggles({ style, apply }: { style: TextStyle; apply: Apply }) {
  return (
    <div className="row wide"><label>Style</label>
      <div className="seg" role="group" aria-label="Text style">
        <button aria-pressed={style.bold} aria-selected={style.bold} onClick={() => apply({ bold: !style.bold })}><b>Bold</b></button>
        <button aria-pressed={style.caps} aria-selected={style.caps} onClick={() => apply({ caps: !style.caps })}>CAPS</button>
      </div>
    </div>
  );
}

/** Font, size, colour, bold, capitals, outline, shadow and box. */
export function TextStyleRows({ style, apply }: { style: TextStyle; apply: Apply }) {
  const fonts = FONTS.includes(style.font) ? FONTS : [style.font, ...FONTS];
  const boxAlpha = alphaOf(style.background);
  return (
    <>
      <div className="row wide"><label>Font</label>
        <Select label="Font" value={style.font} onChange={(font) => apply({ font })}
          options={fonts.map((f) => ({ value: f, label: f === "System" ? "System (SF Pro)" : f, ...(f === "System" ? {} : { style: { fontFamily: f } }) }))} />
      </div>
      <Slider label="Size" value={style.size} min={12} max={400} step={1} show={(v) => `${Math.round(v)}`}
        onCommit={(v) => apply({ size: v })} />
      <Colour label="Colour" value={style.color} onPick={(v) => apply({ color: v })} />
      <Toggles style={style} apply={apply} />
      <Slider label="Outline" value={style.outline} min={0} max={0.25} step={0.01} show={(v) => (v === 0 ? "Off" : pct(v * 4))}
        onCommit={(v) => apply({ outline: v })} />
      {style.outline > 0 && <Colour label="Outline colour" value={style.outline_color} onPick={(v) => apply({ outline_color: v })} />}
      <Slider label="Shadow" value={style.shadow} min={0} max={1} step={0.05} show={(v) => (v === 0 ? "Off" : pct(v))}
        onCommit={(v) => apply({ shadow: v })} />
      <Slider label="Box" value={boxAlpha} min={0} max={1} step={0.05} show={(v) => (v === 0 ? "Off" : pct(v))}
        onCommit={(v) => apply({ background: withAlpha(style.background, v) })} />
      {boxAlpha > 0 && <Colour label="Box colour" value={style.background}
        onPick={(v) => apply({ background: withAlpha(v, boxAlpha) })} />}
    </>
  );
}

/** Ready-made caption looks. Each is one captions.style edit. */
export const CAPTION_LOOKS: { id: string; label: string; change: Partial<TextStyle> }[] = [
  { id: "clean", label: "Clean", change: { color: "#ffffff", bold: true, caps: false, outline: 0.08, outline_color: "#000000", shadow: 0.5, background: "#00000000" } },
  { id: "boxed", label: "Boxed", change: { color: "#ffffff", bold: true, caps: false, outline: 0, shadow: 0, background: "#000000b3" } },
  { id: "pop", label: "Pop", change: { color: "#ffd60a", bold: true, caps: true, outline: 0.12, outline_color: "#000000", shadow: 0.6, background: "#00000000" } },
  { id: "quiet", label: "Quiet", change: { color: "#ffffff", bold: false, caps: false, outline: 0, shadow: 0.8, background: "#00000000" } },
];

/** Settings for every caption on a track: ready-made looks, place, and the style rows. */
export function CaptionStyle({ style, y, apply }: { style: TextStyle; y: number; apply: Apply }) {
  return (
    <>
      <div className="look-row">
        {CAPTION_LOOKS.map((l) => (
          <button key={l.id} className="look-tile" onClick={() => apply(l.change)} title={`Make every caption ${l.label}`}>
            <span className="look-sample" style={textCss({ ...style, ...l.change })}>Aa</span>
            <span className="look-name">{l.label}</span>
          </button>
        ))}
      </div>
      <div className="row wide"><label>Place</label>
        <div className="seg" role="group" aria-label="Caption place">
          {([["Top", 0.8], ["Middle", 0], ["Bottom", -0.8]] as const).map(([label, v]) => (
            <button key={label} aria-selected={Math.abs(y - v) < 0.05} onClick={() => apply({ y: v })}>{label}</button>
          ))}
        </div>
      </div>
      {(style.words?.length ?? 0) > 0 && (
        <div className="row wide"><label>Words</label>
          <div className="seg" role="group" aria-label="How words appear">
            {([["All", "none"], ["Karaoke", "karaoke"], ["Pop", "pop"]] as const).map(([label, v]) => (
              <button key={v} aria-selected={(style.animate ?? "none") === v} onClick={() => apply({ animate: v })}>{label}</button>
            ))}
          </div>
        </div>
      )}
      <TextStyleRows style={style} apply={apply} />
    </>
  );
}
