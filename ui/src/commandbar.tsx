// The ⌘K bar: find a tool by name and run it on the selection.

import { useEffect, useState } from "react";
import type { Tool } from "./api";
import { api, inApp } from "./api";
import { Icon } from "./controls";

export function CommandBar({ onClose, run, say, context }: {
  onClose: () => void; run: (tool: string, args?: Record<string, unknown>) => Promise<unknown>;
  say: (text: string, error?: boolean) => void; context: { clip: number | null; at: number };
}) {
  const [q, setQ] = useState("");
  const [list, setList] = useState<Tool[]>([]);
  const [active, setActive] = useState(0);
  useEffect(() => {
    if (!inApp) return;
    api.tools(q).then((t) => { setList(t.filter((x) => x.kind === "edit")); setActive(0); }).catch(() => setList([]));
  }, [q]);

  const fill = (tool: Tool): { args: Record<string, unknown>; missing: string[] } => {
    const args: Record<string, unknown> = {};
    const missing: string[] = [];
    for (const p of tool.params.filter((x) => x.required)) {
      if (p.name === "clip" && context.clip !== null) args.clip = context.clip;
      else if (p.name === "clips" && context.clip !== null) args.clips = [context.clip];
      else if ((p.name === "at" || p.name === "start") && p.kind === "time") args[p.name] = context.at;
      else missing.push(p.name);
    }
    return { args, missing };
  };
  const go = async (tool: Tool | undefined) => {
    if (!tool) return;
    const { args, missing } = fill(tool);
    if (missing.length) { say(`${tool.title} needs: ${missing.join(", ")}. Select a clip first, or ask Claude Code.`, true); return; }
    onClose();
    if ((await run(tool.id, args)) !== null) say(`${tool.title}: done`);
  };
  return (
    <div className="scrim open" onPointerDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="palette" role="dialog" aria-label="Find a tool">
        <div className="q"><Icon id="search" />
          <input autoFocus value={q} placeholder="What do you want to do?" aria-label="Search tools"
            onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") onClose();
              else if (e.key === "ArrowDown") { e.preventDefault(); setActive((a) => Math.min(list.length - 1, a + 1)); }
              else if (e.key === "ArrowUp") { e.preventDefault(); setActive((a) => Math.max(0, a - 1)); }
              else if (e.key === "Enter") void go(list[active]);
            }} />
        </div>
        <ul>
          {!inApp && <li><span /><span className="words">Tool search runs in the app.</span><span /></li>}
          {list.map((t, i) => {
            const { missing } = fill(t);
            return (
              <li key={t.id} className={i === active ? "active" : ""} onPointerEnter={() => setActive(i)} onClick={() => void go(t)}>
                <Icon id="cursor" />
                <span>{t.title}<div className="words">{t.words.slice(0, 4).join(", ")}</div></span>
                <span className="needs">{missing.length ? `needs ${missing.join(", ")}` : ""}</span>
              </li>
            );
          })}
        </ul>
      </div>
    </div>
  );
}
