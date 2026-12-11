// The viewer: draws the project at the playhead, like the export does.

import { Fragment, useEffect, useRef, useState } from "react";
import type { Clip, MediaAsset, Project, Track } from "./api";
import { fadeAlpha, inApp, lookCss, mainAt, mediaUrl, pose, secs, sourceAt, textCss } from "./api";
import { spoken } from "./spoken";

function MediaPlayer({ asset, clip, playhead, playing, muted, master, style }: {
  asset: MediaAsset; clip: Clip; playhead: number; playing: boolean; muted: boolean;
  master?: React.MutableRefObject<{ el: HTMLMediaElement; clip: Clip } | null> | undefined;
  style?: React.CSSProperties;
}) {
  const ref = useRef<HTMLVideoElement & HTMLAudioElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (!master || !el) return;
    master.current = { el, clip };
    return () => { if (master.current?.el === el) master.current = null; };
  }, [master, clip]);
  const want = secs(sourceAt(clip, playhead));
  const rate = clip.speed ?? 1;
  // Sound follows the volume and the fades.
  const now = pose(clip, playhead);
  const gain = Math.min(1, now.volume) * (now.opacity > 0 ? fadeAlpha(clip, playhead) / now.opacity : 0);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.volume = Math.max(0, Math.min(1, gain));
    el.muted = muted;
    // A freeze frame (speed 0) stays paused on its frame.
    if (!playing || rate === 0) { el.pause(); if (Math.abs(el.currentTime - want) > 0.02) el.currentTime = want; return; }
    el.playbackRate = Math.min(16, Math.max(0.0625, rate));
    el.preservesPitch = true;
    // While playing, only jump if far off (a new clip, or a seek by hand).
    if (Math.abs(el.currentTime - want) > (master ? 1 : 0.3)) el.currentTime = want;
    if (el.paused) void el.play().catch(() => undefined);
  }, [want, playing, muted, gain, master, rate]);
  // A sound clip plays only sound, even from a video file (detached sound).
  if (asset.kind === "audio" || (clip.content.type === "media" && clip.content.kind === "audio")) {
    return <audio ref={ref} src={mediaUrl(asset.path)} preload="auto" />;
  }
  return <video ref={ref} src={mediaUrl(asset.path)} preload="auto" playsInline style={style} />;
}

/** How a clip sits on the canvas: position, size, turn, look and fade. */
function layerStyle(c: Clip, t: number, canvasPx: number): React.CSSProperties {
  const { x, y, scale, rotation } = pose(c, t);
  return {
    transform: `translate(${x * 50}%, ${-y * 50}%) rotate(${rotation}deg) scale(${scale})`,
    filter: lookCss(c.look, canvasPx) || undefined,
    opacity: fadeAlpha(c, t),
  };
}

/**
 * Where platform buttons and captions sit on top of a video. Vertical uses
 * Meta's Reels margins (14% top, 35% bottom, 6% sides), as capcut-cli
 * documents them; other shapes get a plain 5% title-safe edge.
 */
function SafeZone({ width, height }: { width: number; height: number }) {
  const tall = height > width;
  const [top, bottom, side] = tall ? [14, 35, 6] : [5, 5, 5];
  return (
    <div className="safe" aria-hidden="true" style={{ top: `${top}%`, bottom: `${bottom}%`, left: `${side}%`, right: `${side}%` }}>
      {tall && <span className="safe-note">App buttons and captions cover the dimmed parts</span>}
    </div>
  );
}

export function Viewer({ project, playhead, playing, selected, master, guides }: {
  project: Project; playhead: number; playing: boolean; selected: number | null; guides: boolean;
  master: React.MutableRefObject<{ el: HTMLMediaElement; clip: Clip } | null>;
}) {
  const canvasRef = useRef<HTMLDivElement>(null);
  const [canvasPx, setCanvasPx] = useState(960);
  useEffect(() => {
    const el = canvasRef.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setCanvasPx(el.clientWidth));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const live = (t: Track) => t.clips.find((c) => c.start <= playhead && playhead < c.start + c.duration);
  const assetOf = (c: Clip) => c.content.type === "media" ? project.media.find((m) => c.content.type === "media" && m.id === c.content.media) : undefined;
  const main = project.timeline.main.hidden ? undefined : live(project.timeline.main);
  const { width, height } = project.settings;
  const vignette = (c: Clip) => c.look.vignette > 0 && <div className="vignette" style={{ opacity: c.look.vignette * fadeAlpha(c, playhead) }} />;
  return (
    <main className="viewer">
      <div className="stage">
        <div className="canvas" ref={canvasRef} style={{ aspectRatio: `${width} / ${height}`, width: `min(100cqw, calc(100cqh * ${width / height}))`, height: "auto" }}>
          {mainAt(project.timeline.main.hidden ? [] : project.timeline.main.clips, playhead).map(({ clip: c, fx, inside }) => {
            const a = assetOf(c);
            // Across a transition both clips draw, moved and faded the same way as the export.
            const wrap: React.CSSProperties = fx ? {
              opacity: fx.alpha,
              transform: fx.dx !== 0 || fx.scale !== 1 ? `translateX(${fx.dx * 100}%) scale(${fx.scale})` : undefined,
              clipPath: fx.visible ? `inset(0 ${(1 - fx.visible[1]) * 100}% 0 ${fx.visible[0] * 100}%)` : undefined,
            } : {};
            return (
              <Fragment key={c.id}>
                {fx?.under && <div className="tlayer" style={{ background: fx.under }} />}
                <div className="tlayer" style={wrap}>
                  {a && inApp && a.kind === "image" && <img src={mediaUrl(a.path)} alt="" style={layerStyle(c, playhead, canvasPx)} />}
                  {a && inApp && a.kind === "video" && (
                    <MediaPlayer asset={a} clip={c} playhead={playhead} playing={playing}
                      muted={project.timeline.main.muted || !inside} master={inside ? master : undefined} style={layerStyle(c, playhead, canvasPx)} />
                  )}
                  {!inApp && <div className={`frame f${(c.id % 6) + 1}`} style={layerStyle(c, playhead, canvasPx)} />}
                  {vignette(c)}
                </div>
              </Fragment>
            );
          })}
          {!main && <div className="blank">{project.timeline.main.clips.length === 0 ? <>Drop videos on the window,<br />then press + to add them here.</> : project.timeline.main.hidden ? "The main track is hidden" : "End of the video"}</div>}
          {project.timeline.overlays.filter((t) => !t.hidden).map((t) => {
            const c = live(t);
            if (!c) return null;
            if (c.content.type === "text") {
              const { x, y, scale, rotation: rotation_deg } = pose(c, playhead);
              return (
                <div key={c.id} className="overlay-text" style={{
                  ...textCss(c.content),
                  fontSize: `${(c.content.size / width) * 100}cqw`,
                  fontFamily: `"${c.content.font}", -apple-system, BlinkMacSystemFont, sans-serif`,
                  transform: `translate(calc(-50% + ${x * 50}cqw), calc(-50% + ${(-y * 50 * height) / width}cqw)) rotate(${rotation_deg}deg) scale(${scale})`,
                  filter: lookCss(c.look, canvasPx) || undefined,
                  opacity: fadeAlpha(c, playhead), outline: c.id === selected ? "1px solid var(--accent)" : "none", outlineOffset: 6,
                }}>{spoken(c.content, c, playhead)}</div>
              );
            }
            const a = assetOf(c);
            if (!a || !inApp) return null;
            const style = { ...layerStyle(c, playhead, canvasPx), outline: c.id === selected ? "1px solid var(--accent)" : "none" };
            return a.kind === "image"
              ? <img key={c.id} src={mediaUrl(a.path)} alt="" style={style} />
              : <MediaPlayer key={c.id} asset={a} clip={c} playhead={playhead} playing={playing} muted={t.muted} style={style} />;
          })}
          {project.timeline.audio.filter((t) => !t.muted).map((t) => {
            const c = live(t);
            const a = c ? assetOf(c) : undefined;
            return c && a && inApp ? <MediaPlayer key={c.id} asset={a} clip={c} playhead={playhead} playing={playing} muted={false} /> : null;
          })}
          {guides && <SafeZone width={width} height={height} />}
        </div>
      </div>
    </main>
  );
}
