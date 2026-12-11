// Light preview copies of big videos. A Retina screen recording is about
// 3600 by 2300, too heavy for the viewer to play smoothly (worse when sped
// up), so it plays a 1280-wide copy the app makes once and keeps. Until the
// copy is ready, the original plays. Export always reads the original.

import { useEffect, useState } from "react";
import type { MediaAsset } from "./api";
import { api, inApp, mediaUrl } from "./api";

const copies = new Map<string, Promise<string>>();

/** Starts making (or finds) the copy for a video, once per file. */
export function previewOf(asset: MediaAsset): Promise<string> {
  const key = `${asset.id}|${asset.path}`;
  let job = copies.get(key);
  if (!job) {
    job = api.previewFile(asset.id).catch(() => asset.path);
    copies.set(key, job);
  }
  return job;
}

/** The URL to play for a media file: its light copy once ready. */
export function usePlayUrl(asset: MediaAsset): string {
  const key = `${asset.id}|${asset.path}`;
  const [ready, setReady] = useState<{ key: string; path: string } | null>(null);
  const { id, path, kind, duration } = asset;
  useEffect(() => {
    if (!inApp || kind !== "video") return;
    let live = true;
    void previewOf({ id, path, kind, duration }).then((p) => { if (live) setReady({ key: `${id}|${path}`, path: p }); });
    return () => { live = false; };
  }, [id, path, kind, duration]);
  return mediaUrl(ready?.key === key ? ready.path : asset.path);
}

/** A still from a video for the library and the inspector, from its light copy. */
export function VideoThumb({ asset, className, style }: { asset: MediaAsset; className?: string; style?: React.CSSProperties }) {
  const url = usePlayUrl(asset);
  return <video className={className} src={`${url}#t=1`} preload="metadata" muted style={style} />;
}
