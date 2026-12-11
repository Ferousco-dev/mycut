// Small controls shared by every panel.

import { useEffect, useState } from "react";
import type { KeyboardEvent as ReactKeyboardEvent, ReactNode } from "react";

export const Icon = ({ id }: { id: string }) => (
  <svg className="i" aria-hidden="true"><use href={`#i-${id}`} /></svg>
);

/** A Mac slider that sends one edit when you let go, not one per pixel. */
export function Slider({ label, value, min, max, step, show, onCommit, extra }: {
  label: string; value: number; min: number; max: number; step: number;
  show: (v: number) => string; onCommit: (v: number) => void;
  /** Shown after the value, such as a keyframe button. */
  extra?: ReactNode;
}) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const commit = () => { if (draft !== value) onCommit(draft); };
  return (
    <div className="row">
      <label>{label}</label>
      <input className="mac" type="range" min={min} max={max} step={step} value={draft} aria-label={label}
        style={{ ["--fill-pct" as string]: `${((draft - min) / (max - min)) * 100}%` }}
        onChange={(e) => setDraft(Number(e.target.value))}
        onPointerUp={commit} onKeyUp={(e: ReactKeyboardEvent) => { if (e.key.startsWith("Arrow")) commit(); }} />
      <span className="field r num">{show(draft)}</span>
      {extra}
    </div>
  );
}

/** A titled group whose header folds it away. */
export function Section({ title, children, extra }: { title: string; children: ReactNode; extra?: ReactNode }) {
  const [open, setOpen] = useState(true);
  return (
    <div className="group-box">
      <div className="disclose-row">
        <button className="disclose" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
          <Icon id="chevron" />{title}
        </button>
        {extra}
      </div>
      {open && <div className="rows">{children}</div>}
    </div>
  );
}
