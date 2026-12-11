// The SVG colour tables behind film looks in the live preview.

import { useEffect, useState } from "react";
import type { Project } from "./api";
import { FILM_LOOKS, allTracks, filmCurves, filmId, filmReady, loadFilm, onFilms } from "./api";

/** Re-renders when a film look finishes loading. */
export function useFilms(): number {
  const [version, setVersion] = useState(0);
  useEffect(() => onFilms(() => setVersion((v) => v + 1)), []);
  return version;
}

const mix = (values: number[], amount: number) =>
  values.map((v, i) => (i / (values.length - 1)) * (1 - amount) + v * amount).map((v) => v.toFixed(4)).join(" ");

/** One hidden SVG with a filter for every film look and strength in use. */
export function FilmFilters({ project }: { project: Project }) {
  useFilms();
  const used = new Map<string, [string, number]>();
  for (const t of allTracks(project)) {
    for (const c of t.clips) {
      if (c.look.film) used.set(filmId(c.look.film, c.look.film_amount), [c.look.film, c.look.film_amount]);
    }
  }
  const names = [...new Set([...used.values()].map(([n]) => n))].sort().join(",");
  useEffect(() => {
    for (const n of names.split(",").filter(Boolean)) void loadFilm(n).catch(() => undefined);
  }, [names]);
  for (const f of FILM_LOOKS) if (filmReady(f.id)) used.set(filmId(f.id, 1), [f.id, 1]);
  return (
    <svg width="0" height="0" style={{ position: "absolute" }} aria-hidden="true">
      <defs>
        {[...used].map(([id, [name, amount]]) => {
          const [r, g, b] = filmCurves().get(name) ?? [];
          if (!r || !g || !b) return null;
          return (
            <filter id={id} key={id} colorInterpolationFilters="sRGB">
              <feComponentTransfer>
                <feFuncR type="table" tableValues={mix(r, amount)} />
                <feFuncG type="table" tableValues={mix(g, amount)} />
                <feFuncB type="table" tableValues={mix(b, amount)} />
              </feComponentTransfer>
            </filter>
          );
        })}
      </defs>
    </svg>
  );
}
