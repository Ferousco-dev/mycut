// Captions whose words appear as they're spoken, drawn the way the export
// draws them (crates/media/src/words.rs): karaoke colours the spoken word,
// pop shows one word at a time.
import type { ReactNode } from "react";
import { type Clip, type TextStyle, rgba } from "./api";

/** The word being spoken at `playhead`, or -1 before the first. */
function spokenIndex(style: TextStyle, clip: Clip, playhead: number): number {
  const words = style.words ?? [];
  const count = style.text.split(/\s+/).filter(Boolean).length;
  const speed = clip.speed ?? 1;
  if (words.length === 0 || words.length !== count || speed <= 0) return -2;
  const local = playhead - clip.start;
  let index = -1;
  words.forEach((w, k) => {
    if ((w - clip.source_start) / speed <= local) index = k;
  });
  return index;
}

/** The text to show for a caption, word animation included. */
export function spoken(style: TextStyle, clip: Clip, playhead: number): ReactNode {
  const how = style.animate ?? "none";
  const index = how === "none" ? -2 : spokenIndex(style, clip, playhead);
  if (index === -2) return style.text;
  const parts = style.text.split(/(\s+)/);
  const words = parts.filter((p) => p.trim() !== "");
  if (how === "pop") {
    if (index < 0) return null;
    // A new key per word restarts the pop animation.
    return <span key={index} className="word-pop" style={{ display: "inline-block", fontSize: "130%" }}>{words[index]}</span>;
  }
  let k = -1;
  return parts.map((p, i) => {
    if (p.trim() === "") return p;
    k += 1;
    return k === index ? <span key={i} style={{ color: rgba(style.highlight ?? "#ffd60aff") }}>{p}</span> : p;
  });
}
