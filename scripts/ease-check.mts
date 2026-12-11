// Checks the preview's easing against testdata/ease.json (Rust checks the same file).
import { readFileSync } from "node:fs";
import { ease } from "../ui/src/keys.ts";
import type { Ease } from "../ui/src/keys.ts";

const { rows } = JSON.parse(readFileSync(new URL("../testdata/ease.json", import.meta.url), "utf8")) as { rows: [Ease, number, number][] };
const bad = rows.filter(([e, t, want]) => Math.abs(ease(e, t) - want) > 1e-6);
if (bad.length > 0) {
  console.error("The preview's easing doesn't match Rust:", bad);
  process.exit(1);
}
