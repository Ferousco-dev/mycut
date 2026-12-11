// Searching open-licence music, sound effects and stickers online. Only
// licences that allow any use are shown, and every file keeps its credit.

import { useEffect, useRef, useState } from "react";
import type { Found, Shelf, Snapshot } from "./api";
import { api, asFailure, clock, inApp } from "./api";
import { Icon } from "./controls";

const IDEAS: Record<Shelf, string[]> = {
  music: ["Calm", "Upbeat", "Cinematic", "Piano", "Acoustic", "Electronic"],
  effects: ["Whoosh", "Click", "Pop", "Applause", "Rain", "Camera"],
  stickers: ["Heart", "Fire", "Star", "Arrow", "Party", "Check"],
};

const SOURCE: Record<Shelf, string> = {
  music: "Music from Jamendo, found through Openverse.",
  effects: "Sound effects from Freesound, found through Openverse.",
  stickers: "Stickers from OpenMoji.",
};

/** Sample results so the screen can be previewed in a plain browser. */
function sample(shelf: Shelf): Found[] {
  const base = { page: "", file: "", preview: "", ext: shelf === "stickers" ? "png" : "mp3", line: "" };
  if (shelf === "stickers") {
    return ["Fire", "Red heart", "Star", "Party popper", "Check mark", "Right arrow"].map((t, i) =>
      ({ ...base, id: `s${i}`, shelf, title: t, creator: "OpenMoji", license: "CC BY-SA 4.0", seconds: null }));
  }
  const rows: [string, string, string, number][] = shelf === "music"
    ? [["At last, calm", "Tymphony", "CC BY-SA 3.0", 179], ["Corvois calm", "Torley on Piano", "CC BY-SA 3.0", 108], ["Intro", "zero-project", "CC BY 3.0", 222]]
    : [["Deep Whoosh #1", "qubodup", "CC0", 3.2], ["Swipe Whoosh", "Robinhood76", "CC0", 0.4], ["Door slam 2", "Fission9", "CC0", 1.4]];
  return rows.map(([title, creator, license, seconds], i) => ({ ...base, id: `${shelf}${i}`, shelf, title, creator, license, seconds }));
}

/** Search box, ideas and results for one shelf. `onAdded` places the new media. */
export function OnlineSearch({ shelf, setSnap, onAdded, say }: {
  shelf: Shelf;
  setSnap: (s: Snapshot) => void;
  onAdded: (media: number, found: Found) => Promise<void>;
  say: (text: string, error?: boolean) => void;
}) {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<Found[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [playing, setPlaying] = useState<string | null>(null);
  const audio = useRef<HTMLAudioElement | null>(null);

  const search = async (q: string) => {
    if (!inApp) { setResults(sample(shelf)); return; }
    setBusy("search");
    try {
      setResults(await api.librarySearch(shelf, q));
    } catch (e) {
      say(asFailure(e).message, true);
    } finally {
      setBusy(null);
    }
  };
  // The first page shows something to start from.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => { void search(""); }, [shelf]);
  useEffect(() => () => audio.current?.pause(), []);

  const listen = (f: Found) => {
    if (!inApp) return;
    if (playing === f.id) { audio.current?.pause(); setPlaying(null); return; }
    audio.current?.pause();
    const a = new Audio(f.preview);
    a.onended = () => setPlaying(null);
    a.onerror = () => { setPlaying(null); say("That preview won't play. Try another.", true); };
    audio.current = a;
    void a.play();
    setPlaying(f.id);
  };

  const add = async (f: Found) => {
    if (!inApp) { say("Adding from the internet works in the Mac app."); return; }
    setBusy(f.id);
    try {
      const out = await api.libraryAdd(shelf, f.id);
      setSnap(out.state);
      const created = (out.result as { created?: unknown[] } | null)?.created?.[0];
      if (typeof created === "number") await onAdded(created, f);
    } catch (e) {
      say(asFailure(e).message, true);
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="online">
      <form className="online-search" onSubmit={(e) => { e.preventDefault(); void search(query); }}>
        <Icon id="search" />
        <input className="input" type="search" value={query} placeholder={shelf === "stickers" ? "Search stickers" : shelf === "music" ? "Search music" : "Search sounds"}
          aria-label={`Search ${shelf}`} onChange={(e) => setQuery(e.target.value)} />
      </form>
      <div className="ideas">
        {IDEAS[shelf].map((idea) => (
          <button key={idea} className="idea" onClick={() => { setQuery(idea); void search(idea); }}>{idea}</button>
        ))}
      </div>
      {busy === "search" && <p className="empty">Searching…</p>}
      {results !== null && results.length === 0 && busy !== "search" && <p className="empty">Nothing found. Try another word.</p>}
      {results && shelf === "stickers" && (
        <div className="sticker-grid">
          {results.map((f) => (
            <button key={f.id} className="sticker" title={`${f.title}. ${f.license}`} disabled={busy === f.id} onClick={() => void add(f)}>
              {inApp ? <img src={f.preview} alt={f.title} loading="lazy" /> : <span className="glyph">{f.title.slice(0, 2)}</span>}
            </button>
          ))}
        </div>
      )}
      {results && shelf !== "stickers" && (
        <ul className="tracks">
          {results.map((f) => (
            <li key={f.id} className="track-row">
              <button className="tbtn" aria-label={playing === f.id ? "Stop" : `Listen to ${f.title}`} onClick={() => listen(f)}>
                <Icon id={playing === f.id ? "pause" : "play"} />
              </button>
              <div className="track-text">
                <div className="track-title" title={f.title}>{f.title}</div>
                <div className="track-meta">{f.creator || "Unknown"} · {f.license}{f.seconds !== null ? ` · ${clock(f.seconds)}` : ""}</div>
              </div>
              <button className="push plain small" disabled={busy === f.id} onClick={() => void add(f)}>
                {busy === f.id ? "Adding…" : "Add"}
              </button>
            </li>
          ))}
        </ul>
      )}
      <p className="empty source">{SOURCE[shelf]} Free for any use; MyCut keeps each credit and saves them next to your export.</p>
    </div>
  );
}
