import type { WallpaperId } from "@aisana/shared";

/**
 * The wallpaper of the Glass theme, drawn once into a canvas of a quarter of the screen with the blur already applied
 * (DESIGN.md 1.5, "pre-blurred background") and, in `reduced`, the "frosted" copy for the keys (DESIGN.md 1.4).
 * The pure parts (sizes, noise, positions, gradient data) have no DOM and are unit-tested.
 */

/** One `radial-gradient(rx ry at cx cy, colour 0%, transparent end)` of DESIGN.md 1.5, all numbers as fractions. */
export interface GradientLayer {
  cx: number;
  cy: number;
  rx: number;
  ry: number;
  color: string;
  /** Where the colour has faded to transparent (0..1 of the radii). */
  end: number;
}

export type GradientWallpaper = "interior" | "morning" | "water" | "linen";

const files = (id: GradientWallpaper) => ({ portrait: `${id}-portrait.webp`, landscape: `${id}-landscape.webp` });

/** The files of each wallpaper (T74.1): `shared/wallpapers`, served under `/wallpapers/`. */
export const WALLPAPER_FILES: Record<GradientWallpaper, { portrait: string; landscape: string }> = {
  interior: files("interior"),
  morning: files("morning"),
  water: files("water"),
  linen: files("linen"),
};

// The window of the PC has no web server behind it: it hands the pictures over itself.
const given = new Map<string, string>();
const listeners = new Set<() => void>();
let version = 0;

export function setWallpaperData(file: string, url: string): void {
  if (given.get(file) === url) return;
  given.set(file, url);
  version += 1;
  listeners.forEach((l) => l());
}

export function subscribeWallpapers(listener: () => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

export const wallpaperVersion = (): number => version;

const LEGACY_TO_V3: Record<string, GradientWallpaper> = {
  aurora: "interior",
  sunset: "morning",
  ocean: "water",
  graphite: "linen",
};

export function normalizeGlassWallpaper(id: WallpaperId): GradientWallpaper {
  if (id === "interior" || id === "morning" || id === "water" || id === "linen") return id;
  return LEGACY_TO_V3[id] ?? "interior";
}

export function wallpaperUrl(id: WallpaperId, width: number, height: number): string {
  const key = normalizeGlassWallpaper(id);
  const file = height > width ? WALLPAPER_FILES[key].portrait : WALLPAPER_FILES[key].landscape;
  return given.get(file) ?? `/wallpapers/${file}`;
}

/** Colour under the gradients (the CSS `background-color` of the default interior wallpaper). */
export const WALLPAPER_BASE = "#dfd5c7";
export const WALLPAPER_BASES: Record<GradientWallpaper, string> = {
  interior: "#dfd5c7",
  morning: "#eae0cc",
  water: "#b3dce5",
  linen: "#e3dfd8",
};
/** Glass v3 (§1.4b): no dark dimming overlay on photo/gradient wallpapers. */
export const WALLPAPER_DIM = 0;

/** Placeholders in the tones of DESIGN.md 1.4b until the 4 photo wallpapers land. */
export const WALLPAPER_LAYERS: Record<GradientWallpaper, GradientLayer[]> = {
  interior: [
    { cx: 0.18, cy: 0.22, rx: 0.65, ry: 0.75, color: "#f3ede3", end: 0.7 },
    { cx: 0.82, cy: 0.28, rx: 0.55, ry: 0.70, color: "#d6c8b4", end: 0.7 },
    { cx: 0.45, cy: 0.90, rx: 0.75, ry: 0.60, color: "#c5b49b", end: 0.75 },
  ],
  morning: [
    { cx: 0.22, cy: 0.18, rx: 0.65, ry: 0.75, color: "#fbf5e8", end: 0.7 },
    { cx: 0.78, cy: 0.32, rx: 0.55, ry: 0.70, color: "#e2d4bc", end: 0.7 },
    { cx: 0.50, cy: 0.92, rx: 0.75, ry: 0.65, color: "#cbbba0", end: 0.75 },
  ],
  water: [
    { cx: 0.25, cy: 0.20, rx: 0.65, ry: 0.75, color: "#dcf1f5", end: 0.7 },
    { cx: 0.80, cy: 0.35, rx: 0.60, ry: 0.70, color: "#9dd0db", end: 0.7 },
    { cx: 0.40, cy: 0.90, rx: 0.75, ry: 0.65, color: "#78bccb", end: 0.75 },
  ],
  linen: [
    { cx: 0.20, cy: 0.22, rx: 0.65, ry: 0.75, color: "#f4f2ee", end: 0.7 },
    { cx: 0.82, cy: 0.30, rx: 0.60, ry: 0.70, color: "#dcd7ce", end: 0.7 },
    { cx: 0.48, cy: 0.92, rx: 0.75, ry: 0.65, color: "#ccc5ba", end: 0.75 },
  ],
};

/** The wallpaper layer is 116% of the screen (`inset: -8%`), so the screen is its central 1/1.16. */
export const LAYER_SCALE = 1.16;
/** Width of a canvas on an A57 (a quarter of the screen); the blur radii below are defined at this width. */
export const REFERENCE_WIDTH = 585;
/** Blur of the base, in canvas px at `REFERENCE_WIDTH` (≈ 48 px on the full screen). */
export const BASE_BLUR_PX = 12;
/** The extra blur of the frosted copy used by `reduced`. */
export const FROST_BLUR_PX = 6;
/** Largest and smallest side of the canvas. */
export const MAX_SIDE = 640;
export const MIN_SIDE = 64;
/** Frozen glass copy (DESIGN.md 1.4b): screen x DPR, capped at 1440 px on the longest side. */
export const FROZEN_MAX_SIDE = 1440;
export const FROZEN_BLUR_PX = 24;
/** Noise against banding: every colour channel moves by at most this much. */
export const NOISE_AMPLITUDE = 3;

/** Size of the frozen glass canvas: `viewport * dpr`, capped at `FROZEN_MAX_SIDE` on the longest side. */
export function frozenSize(viewportW: number, viewportH: number, dpr: number): { width: number; height: number } {
  const scale = Math.max(1, dpr);
  const w = Math.max(1, viewportW) * scale;
  const h = Math.max(1, viewportH) * scale;
  const longest = Math.max(w, h);
  const k = longest > FROZEN_MAX_SIDE ? FROZEN_MAX_SIDE / longest : 1;
  return { width: Math.max(1, Math.round(w * k)), height: Math.max(1, Math.round(h * k)) };
}

/** Size of the canvas for a wallpaper layer of `layerW` x `layerH` CSS px: a quarter of the screen in device pixels. */
export function bitmapSize(layerW: number, layerH: number, dpr: number): { width: number; height: number } {
  const quarter = (v: number) => (v * Math.max(1, dpr)) / LAYER_SCALE / 4;
  const longest = Math.max(quarter(layerW), quarter(layerH), 1);
  const k = longest > MAX_SIDE ? MAX_SIDE / longest : longest < MIN_SIDE ? MIN_SIDE / longest : 1;
  return { width: Math.max(1, Math.round(quarter(layerW) * k)), height: Math.max(1, Math.round(quarter(layerH) * k)) };
}

/** A blur radius defined at the A57 canvas, scaled to the canvas actually used. */
export function scaledBlur(px: number, canvasWidth: number): number {
  return Math.max(0.5, +((px * canvasWidth) / REFERENCE_WIDTH).toFixed(2));
}

/** Small seeded generator (mulberry32): the same wallpaper gives the same noise, so snapshots do not flicker. */
export function seeded(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Moves every colour channel of RGBA pixels by a random whole number in [-amplitude, amplitude]; alpha stays. One pass. */
export function addNoise(rgba: Uint8ClampedArray, amplitude: number = NOISE_AMPLITUDE, seed: number = 1): void {
  const next = seeded(seed);
  const span = 2 * amplitude + 1;
  for (let i = 0; i < rgba.length; i += 4) {
    // One value for the three channels: a brightness change, not coloured speckles.
    const d = Math.floor(next() * span) - amplitude;
    rgba[i] = (rgba[i] as number) + d;
    rgba[i + 1] = (rgba[i + 1] as number) + d;
    rgba[i + 2] = (rgba[i + 2] as number) + d;
  }
}

export interface Rect {
  left: number;
  top: number;
  width: number;
  height: number;
}

/**
 * Where the frosted screen-sized picture lies inside a key so that it shows the piece of wallpaper under that key
 * (DESIGN.md 1.4, `reduced`): the picture is as large as the screen and is moved by minus the key's own position.
 */
export function frostPosition(keyRect: Rect, viewport: { width: number; height: number }): { x: number; y: number; width: number; height: number } {
  return { x: -Math.round(keyRect.left * 100) / 100, y: -Math.round(keyRect.top * 100) / 100, width: viewport.width, height: viewport.height };
}

/** The central part of the wallpaper canvas that the screen shows (the layer is 116% of the screen and does not drift in `reduced`). */
export function screenCrop(width: number, height: number): { sx: number; sy: number; sw: number; sh: number } {
  const sw = width / LAYER_SCALE;
  const sh = height / LAYER_SCALE;
  return { sx: (width - sw) / 2, sy: (height - sh) / 2, sw, sh };
}

// ---------------------------------------------------------------------------------------------------------------
// Canvas drawing (needs a DOM)

type Canvas = HTMLCanvasElement;

function newCanvas(width: number, height: number): { canvas: Canvas; ctx: CanvasRenderingContext2D } | null {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d");
  return ctx ? { canvas, ctx } : null;
}

function supportsFilter(ctx: CanvasRenderingContext2D): boolean {
  return typeof ctx.filter === "string";
}

/** Copies `src` into a larger canvas with its edge pixels stretched outwards by `m` px, so that a blur does not fade at the edges. */
function withExtendedEdges(src: Canvas, m: number): { canvas: Canvas; ctx: CanvasRenderingContext2D } | null {
  const w = src.width;
  const h = src.height;
  const big = newCanvas(w + 2 * m, h + 2 * m);
  if (!big) return null;
  const { ctx } = big;
  ctx.drawImage(src, m, m);
  ctx.drawImage(src, 0, 0, w, 1, m, 0, w, m); // top
  ctx.drawImage(src, 0, h - 1, w, 1, m, m + h, w, m); // bottom
  ctx.drawImage(src, 0, 0, 1, h, 0, m, m, h); // left
  ctx.drawImage(src, w - 1, 0, 1, h, m + w, m, m, h); // right
  ctx.drawImage(src, 0, 0, 1, 1, 0, 0, m, m);
  ctx.drawImage(src, w - 1, 0, 1, 1, m + w, 0, m, m);
  ctx.drawImage(src, 0, h - 1, 1, 1, 0, m + h, m, m);
  ctx.drawImage(src, w - 1, h - 1, 1, 1, m + w, m + h, m, m);
  return big;
}

/** `src` drawn with `filter` (a CSS filter list) and nothing lost at the edges; `null` when the canvas has no filters. */
function filtered(src: Canvas, filter: string, blurPx: number): Canvas | null {
  const margin = Math.ceil(blurPx * 3);
  const big = withExtendedEdges(src, margin);
  const out = newCanvas(src.width, src.height);
  if (!big || !out || !supportsFilter(out.ctx)) return null;
  out.ctx.filter = filter;
  out.ctx.drawImage(big.canvas, -margin, -margin);
  out.ctx.filter = "none";
  return out.canvas;
}

/** The gradients of DESIGN.md 1.5 painted by `createRadialGradient` (an ellipse is a circle under a scale), then dimmed. */
function paintGradients(ctx: CanvasRenderingContext2D, w: number, h: number, id: GradientWallpaper): void {
  ctx.fillStyle = WALLPAPER_BASES[id];
  ctx.fillRect(0, 0, w, h);
  // CSS draws the first layer on top: paint from the last.
  for (const layer of [...WALLPAPER_LAYERS[id]].reverse()) {
    ctx.save();
    ctx.translate(layer.cx * w, layer.cy * h);
    ctx.scale(layer.rx * w, layer.ry * h);
    const g = ctx.createRadialGradient(0, 0, 0, 0, 0, 1);
    const rgb = layer.color.slice(1).match(/../g)!.map((x) => parseInt(x, 16));
    g.addColorStop(0, layer.color);
    // `transparent` of CSS means the same colour at alpha 0 (premultiplied interpolation): no dark fringe.
    g.addColorStop(layer.end, `rgba(${rgb[0]},${rgb[1]},${rgb[2]},0)`);
    ctx.fillStyle = g;
    ctx.fillRect(-layer.cx / layer.rx, -layer.cy / layer.ry, 1 / layer.rx, 1 / layer.ry);
    ctx.restore();
  }
  if (WALLPAPER_DIM > 0) {
    ctx.fillStyle = `rgba(0,0,0,${WALLPAPER_DIM})`;
    ctx.fillRect(0, 0, w, h);
  }
}

/** The cover scaled 1.3x about the centre, `cover`-fitted (the central square, as the keys' album art). */
function paintCover(ctx: CanvasRenderingContext2D, w: number, h: number, img: CanvasImageSource, iw: number, ih: number, zoom = 1.3): void {
  const k = Math.max(w / iw, h / ih) * zoom;
  const dw = iw * k;
  const dh = ih * k;
  ctx.fillStyle = WALLPAPER_BASE;
  ctx.fillRect(0, 0, w, h);
  ctx.drawImage(img, (w - dw) / 2, (h - dh) / 2, dw, dh);
}

function noisy(canvas: Canvas, seed: number): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const data = ctx.getImageData(0, 0, canvas.width, canvas.height);
  addNoise(data.data, NOISE_AMPLITUDE, seed);
  ctx.putImageData(data, 0, 0);
}

function loadImage(src: string): Promise<HTMLImageElement | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => resolve(null);
    img.src = src;
  });
}

/**
 * "Background 1": the wallpaper pre-blurred into a canvas of a quarter of the screen. A gradient is painted and dimmed,
 * then blurred; the cover of `album` is blurred with `brightness(0.55) saturate(140%)`. Noise of +-3 hides banding.
 * `null` when the canvas cannot be used (the caller keeps the CSS gradients).
 */
export async function renderWallpaper(id: WallpaperId, art: string | undefined, size: { width: number; height: number }): Promise<Canvas | null> {
  const { width: w, height: h } = size;
  const blur = scaledBlur(BASE_BLUR_PX, w);
  const base = newCanvas(w, h);
  if (!base) return null;
  let result: Canvas | null;
  if (id === "album" && art !== undefined) {
    const img = await loadImage(art);
    if (!img) return null;
    paintCover(base.ctx, w, h, img, img.naturalWidth, img.naturalHeight);
    result = filtered(base.canvas, `blur(${blur}px) brightness(0.55) saturate(140%)`, blur);
    if (!result) {
      // No canvas filters: blur by drawing through a tiny canvas, darken by hand.
      result = coarseBlur(base.canvas);
      const ctx = result?.getContext("2d");
      if (ctx) {
        ctx.fillStyle = "rgba(0,0,0,0.45)";
        ctx.fillRect(0, 0, w, h);
      }
    }
  } else {
    const photo = normalizeGlassWallpaper(id);
    const img = await loadImage(wallpaperUrl(photo, w, h));
    if (img && img.naturalWidth > 0) {
      paintCover(base.ctx, w, h, img, img.naturalWidth, img.naturalHeight, 1);
      return base.canvas;
    }
    paintGradients(base.ctx, w, h, photo);
    result = filtered(base.canvas, `blur(${blur}px)`, blur) ?? base.canvas;
  }
  if (!result) return null;
  noisy(result, 7);
  return result;
}

/** Blur without canvas filters: down to 1/8 and back up with smoothing. Coarse, only a fallback. */
function coarseBlur(src: Canvas): Canvas | null {
  const small = newCanvas(Math.max(2, Math.round(src.width / 8)), Math.max(2, Math.round(src.height / 8)));
  const out = newCanvas(src.width, src.height);
  if (!small || !out) return null;
  small.ctx.drawImage(src, 0, 0, small.canvas.width, small.canvas.height);
  out.ctx.imageSmoothingQuality = "high";
  out.ctx.drawImage(small.canvas, 0, 0, out.canvas.width, out.canvas.height);
  return out.canvas;
}

/**
 * "Background 2" for `reduced`: the part of "background 1" the screen shows, blurred 6 px more and saturated 160%, at
 * screen proportions. Each key gets it as a `background-image` the size of the screen (DESIGN.md 1.4).
 */
export function renderFrost(base: Canvas): Canvas | null {
  const crop = screenCrop(base.width, base.height);
  const part = newCanvas(Math.round(crop.sw), Math.round(crop.sh));
  if (!part) return null;
  part.ctx.drawImage(base, crop.sx, crop.sy, crop.sw, crop.sh, 0, 0, part.canvas.width, part.canvas.height);
  const blur = scaledBlur(FROST_BLUR_PX, base.width);
  const frosted = filtered(part.canvas, `blur(${blur}px) saturate(160%)`, blur);
  if (frosted) return frosted;
  return coarseBlur(part.canvas) ?? part.canvas;
}

/**
 * Frozen glass copy for Glass v3 (DESIGN.md 1.4b): screen x DPR (up to 1440 px on the longest side),
 * blurred with `blur(24px) saturate(140%) brightness(1.08)`. Returns `supported: false` when `ctx.filter`
 * is unavailable so the caller can switch to `reduced`.
 */
export async function renderFrozenWallpaper(
  id: WallpaperId,
  art: string | undefined,
  viewport: { width: number; height: number },
  dpr: number,
): Promise<{ canvas: Canvas | null; supported: boolean }> {
  const { width: w, height: h } = frozenSize(viewport.width, viewport.height, dpr);
  const base = newCanvas(w, h);
  if (!base || !supportsFilter(base.ctx)) return { canvas: null, supported: false };

  if (id === "album" && art !== undefined) {
    const img = await loadImage(art);
    if (!img || img.naturalWidth <= 0) return { canvas: null, supported: true };
    paintCover(base.ctx, w, h, img, img.naturalWidth, img.naturalHeight, 1.3 * LAYER_SCALE);
    const albumBlur = Math.max(0.5, +((48 * w) / Math.max(1, viewport.width)).toFixed(2));
    const dimmed = filtered(base.canvas, `blur(${albumBlur}px) brightness(0.55) saturate(140%)`, albumBlur);
    if (!dimmed) return { canvas: null, supported: false };
    base.ctx.drawImage(dimmed, 0, 0);
  } else {
    const photo = normalizeGlassWallpaper(id);
    const img = await loadImage(wallpaperUrl(photo, viewport.width, viewport.height));
    if (img && img.naturalWidth > 0) {
      paintCover(base.ctx, w, h, img, img.naturalWidth, img.naturalHeight, LAYER_SCALE);
    } else {
      paintGradients(base.ctx, w, h, photo);
    }
  }

  const blur = Math.max(0.5, +((FROZEN_BLUR_PX * w) / Math.max(1, viewport.width)).toFixed(2));
  const out = filtered(base.canvas, `blur(${blur}px) saturate(140%) brightness(1.08)`, blur);
  if (!out) return { canvas: null, supported: false };
  return { canvas: out, supported: true };
}

/** `canvas.toBlob` -> object URL (`null` when the browser cannot encode it). */
export function canvasToObjectUrl(canvas: Canvas): Promise<string | null> {
  return new Promise((resolve) => {
    try {
      canvas.toBlob((blob) => resolve(blob ? URL.createObjectURL(blob) : null), "image/png");
    } catch {
      resolve(null);
    }
  });
}
