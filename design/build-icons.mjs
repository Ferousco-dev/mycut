// Builds mockup/icons.svg (a sprite) from a local copy of Hugeicons free (MIT),
// then mockup/editor.html (index.html with the sprite inlined, so it opens
// straight from disk).
// Usage: node build-icons.mjs <path to @hugeicons/core-free-icons>
import { readFileSync, writeFileSync, existsSync } from "node:fs";
const pkg = process.argv[2];
const names = {
  media: "Video01Icon", audio: "MusicNote01Icon", text: "TextIcon", sticker: "StickerIcon",
  effects: "MagicWand01Icon", transitions: "ArrowDataTransferHorizontalIcon", captions: "SubtitleIcon",
  filters: "FilterIcon", adjust: "SlidersHorizontalIcon", templates: "LayoutTemplateIcon",
  undo: "Undo02Icon", redo: "Redo02Icon", export: "Upload04Icon", play: "PlayIcon", pause: "PauseIcon",
  prev: "PreviousIcon", next: "NextIcon", fullscreen: "FullScreenIcon", split: "ScissorIcon",
  delete: "Delete02Icon", freeze: "SnowIcon", reverse: "ArrowReloadHorizontalIcon", crop: "CropIcon",
  mirror: "FlipHorizontalIcon", magnet: "MagnetIcon", lock: "SquareLock02Icon", eye: "ViewIcon",
  volume: "VolumeHighIcon", zoomin: "ZoomInAreaIcon", zoomout: "ZoomOutAreaIcon", search: "Search01Icon",
  plus: "Add01Icon", ai: "AiMagicIcon", command: "CommandIcon", speed: "DashboardSpeed01Icon",
  link: "Link01Icon", keyframe: "DiamondIcon", folder: "Folder01Icon", import: "FileImportIcon",
  check: "Tick02Icon", cursor: "Cursor01Icon",
  sidebar: "SidebarLeftIcon", chevron: "ArrowDown01Icon",
};
let out = '<svg xmlns="http://www.w3.org/2000/svg" style="display:none">\n';
const missing = [];
for (const [id, name] of Object.entries(names)) {
  const file = `${pkg}/dist/esm/${name}.js`;
  if (!existsSync(file)) { missing.push(name); continue; }
  const src = readFileSync(file, "utf8");
  const shapes = [...src.matchAll(/\["(\w+)", \{([^}]*)\}\]/g)].map(([, tag, attrs]) => {
    const a = [...attrs.matchAll(/(\w+): "([^"]*)"/g)]
      .filter(([, k]) => k !== "key")
      .map(([, k, v]) => `${k.replace(/[A-Z]/g, c => "-" + c.toLowerCase())}="${v}"`).join(" ");
    return `<${tag} ${a}/>`;
  });
  out += `<symbol id="i-${id}" viewBox="0 0 24 24" fill="none">${shapes.join("")}</symbol>\n`;
}
writeFileSync("mockup/icons.svg", out + "</svg>\n");
const page = readFileSync("mockup/index.html", "utf8");
writeFileSync("mockup/editor.html", page.replace("<!--ICONS-->", out + "</svg>\n"));
console.log(missing.length ? "missing: " + missing.join(", ") : "all icons found");
