// Keyframe maths for the preview. Must match crates/project/src/keys.rs;
// scripts/ease-check.mts checks both against testdata/ease.json.

export type Prop = "x" | "y" | "scale" | "rotation" | "opacity" | "volume";
export type Ease = "linear" | "in" | "out" | "in_out" | "pop" | "hold";
/** `at` is source time in ticks, so keys follow the footage. */
export interface Key { at: number; value: number; ease?: Ease }
export type Keys = Partial<Record<Prop, Key[]>>;

/** Progress 0 to 1 along an easing curve; the same maths as `crates/project/src/keys.rs`. */
export function ease(e: Ease | undefined, t: number): number {
  t = Math.min(1, Math.max(0, t));
  switch (e) {
    case "in": return t * t * t;
    case "out": return 1 - (1 - t) ** 3;
    case "in_out": return t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2;
    case "pop": { const c1 = 1.70158, c3 = c1 + 1; return 1 + c3 * (t - 1) ** 3 + c1 * (t - 1) ** 2; }
    case "hold": return t >= 1 ? 1 : 0;
    default: return t;
  }
}

/** A keyed value at a source time, or null when there are no keys. */
export function valueAt(keys: Key[] | undefined, at: number): number | null {
  if (!keys || keys.length === 0) return null;
  const first = keys[0]!;
  if (at <= first.at) return first.value;
  const i = keys.findIndex((k) => k.at > at);
  if (i === -1) return keys[keys.length - 1]!.value;
  const prev = keys[i - 1]!, next = keys[i]!;
  return prev.value + (next.value - prev.value) * ease(prev.ease, (at - prev.at) / (next.at - prev.at));
}


export type TransitionKind = "dissolve" | "dip_black" | "dip_white" | "slide_left" | "slide_right"
  | "push_left" | "push_right" | "zoom" | "wipe_left" | "wipe_right";
export const TRANSITIONS: TransitionKind[] = ["dissolve", "dip_black", "dip_white", "slide_left", "slide_right",
  "push_left", "push_right", "zoom", "wipe_left", "wipe_right"];

/** What a transition does to one of its two clips. Must match `transitionFx` in the Swift helper. */
export interface Fx { alpha: number; dx: number; scale: number; visible?: [number, number]; under?: string }

export function transitionFx(kind: TransitionKind, incoming: boolean, p: number): Fx {
  const e = ease("in_out", p);
  const fx: Fx = { alpha: 1, dx: 0, scale: 1 };
  switch (kind) {
    case "dissolve": if (incoming) fx.alpha = e; break;
    case "dip_black": case "dip_white":
      fx.alpha = incoming ? Math.max(0, 2 * e - 1) : Math.max(0, 1 - 2 * e);
      if (fx.alpha > 0) fx.under = kind === "dip_white" ? "#fff" : "#000";
      break;
    case "slide_left": if (incoming) fx.dx = 1 - e; break;
    case "slide_right": if (incoming) fx.dx = -(1 - e); break;
    case "push_left": fx.dx = incoming ? 1 - e : -e; break;
    case "push_right": fx.dx = incoming ? -(1 - e) : e; break;
    case "zoom": if (incoming) fx.alpha = e; else { fx.scale = 1 + 0.5 * e; fx.alpha = 1 - e; } break;
    case "wipe_left": if (incoming) fx.visible = [1 - e, 1]; break;
    case "wipe_right": if (incoming) fx.visible = [0, e]; break;
  }
  return fx;
}
