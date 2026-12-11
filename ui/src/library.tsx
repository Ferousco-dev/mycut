// The library column: the sidebar groups and the shelf that shows media,
// sounds, text and the panels for the selected group.

import { useState } from "react";
import type { MediaAsset, Project } from "./api";
import { inApp, mediaUrl, secs, ticks } from "./api";
import { Icon } from "./controls";
import { Panel } from "./panels";
import type { PanelProps } from "./panels";
import { OnlineSearch } from "./online";

export const LIBRARIES: { group: string; items: { id: string; label: string; icon: string }[] }[] = [
  { group: "Library", items: [
    { id: "media", label: "Media", icon: "media" },
    { id: "audio", label: "Audio", icon: "audio" },
    { id: "text", label: "Text", icon: "text" },
    { id: "captions", label: "Captions", icon: "captions" },
  ] },
  { group: "Looks", items: [
    { id: "effects", label: "Effects", icon: "effects" },
    { id: "transitions", label: "Transitions", icon: "transitions" },
    { id: "filters", label: "Filters", icon: "filters" },
    { id: "adjust", label: "Adjust", icon: "adjust" },
    { id: "stickers", label: "Stickers", icon: "sticker" },
  ] },
  { group: "Made by you and AI", items: [{ id: "templates", label: "Templates", icon: "templates" }] },
];

export const baseName = (path: string) => (path.split("/").pop() ?? path).replace(/\.[^.]+$/, "");

/** Music and sound effects found online, free for any use. */
function OnlineAudio({ panel, onAddMedia }: { panel: PanelProps; onAddMedia: (m: MediaAsset) => void | Promise<void> }) {
  const [shelf, setShelf] = useState<"music" | "effects">("music");
  return (
    <>
      <div className="seg shelf-seg" role="tablist" aria-label="Kind of sound">
        <button role="tab" aria-selected={shelf === "music"} onClick={() => setShelf("music")}>Music</button>
        <button role="tab" aria-selected={shelf === "effects"} onClick={() => setShelf("effects")}>Sound effects</button>
      </div>
      <OnlineSearch key={shelf} shelf={shelf} setSnap={panel.setSnap} say={panel.say}
        onAdded={async (media, found) => {
          await onAddMedia({ id: media, path: found.title, kind: "audio", duration: found.seconds === null ? null : ticks(found.seconds) });
          panel.say(`Added "${found.title}" at the playhead. Its credit is saved with the project.`);
        }} />
    </>
  );
}

export function Browser(props: {
  library: string; project: Project;
  onAddMedia: (m: MediaAsset) => void | Promise<void>; onAddText: () => void;
  onOpen: (m: MediaAsset) => void; previewing: number | null;
  panel: PanelProps;
}) {
  const { library, project } = props;
  const label = LIBRARIES.flatMap((g) => g.items).find((i) => i.id === library)?.label ?? "";
  let body;
  if (library === "media" || library === "audio") {
    const items = project.media.filter((m) => (library === "audio") === (m.kind === "audio"));
    body = (
      <>
        {items.length === 0 && library === "media" && (
          <div className="dropzone"><b>Drop videos and photos here</b><br />or anywhere on the window.</div>
        )}
        {library === "audio" && <OnlineAudio panel={props.panel} onAddMedia={props.onAddMedia} />}
        {library === "audio" && items.length > 0 && <h3 className="shelf-head">Your sounds</h3>}
        <div className="grid" style={{ marginTop: items.length ? 0 : 12 }}>
          {items.map((m) => (
            <div key={m.id}>
              <div className="asset" tabIndex={0} role="button" aria-pressed={props.previewing === m.id}
                title={m.kind === "image" ? "Double-click to add" : "Click to preview and trim"}
                onClick={() => { if (m.kind !== "image") props.onOpen(m); }}
                onKeyDown={(e) => { if (e.key === "Enter" && m.kind !== "image") props.onOpen(m); }}
                onDoubleClick={() => { if (m.kind === "image") void props.onAddMedia(m); }}>
                {m.kind === "video" && inApp && <video src={`${mediaUrl(m.path)}#t=1`} preload="metadata" muted />}
                {m.kind === "image" && inApp && <img src={mediaUrl(m.path)} alt="" />}
                {(m.kind === "audio" || !inApp) && <span className={`frame f${(m.id % 6) + 1}`}><span className="glyph"><Icon id={m.kind === "audio" ? "audio" : "media"} /></span></span>}
                {m.duration !== null && <span className="dur num">{Math.floor(secs(m.duration) / 60)}:{String(Math.floor(secs(m.duration) % 60)).padStart(2, "0")}</span>}
                <button className="add" aria-label={`Add all of ${baseName(m.path)} at the playhead`} title="Add all of it" onClick={(e) => { e.stopPropagation(); void props.onAddMedia(m); }}><Icon id="plus" /></button>
              </div>
              <div className="asset-name" title={m.path}>{baseName(m.path)}</div>
            </div>
          ))}
        </div>
      </>
    );
  } else if (library === "text") {
    body = (
      <div className="grid">
        <div>
          <div className="asset" tabIndex={0} onDoubleClick={props.onAddText}>
            <span className="glyph" style={{ fontWeight: 700, fontSize: 18, color: "#fff" }}>Title</span>
            <button className="add" aria-label="Add a title at the playhead" onClick={props.onAddText}><Icon id="plus" /></button>
          </div>
          <div className="asset-name">Plain title</div>
        </div>
      </div>
    );
  } else {
    body = <Panel {...props.panel} />;
  }
  return (
    <section className="browser" aria-label="Library contents">
      <div className="bhead"><b>{label}</b><span className="spacer" /></div>
      <div className="shelf" key={library} style={{ animation: "page var(--page) var(--ease)" }}>{body}</div>
    </section>
  );
}
