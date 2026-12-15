import { useEffect, useMemo, useRef, useState } from "react";
import type { WallpaperId } from "@decka/shared";
import { bitmapSize, canvasToObjectUrl, renderFrost, renderWallpaper } from "./wallpaper";

/** Custom property on the root that holds the frosted picture for the keys in `reduced` (glass.css). */
export const FROST_IMAGE_VAR = "--frost-image";

type Status = "pending" | "ready" | "failed";

/** Generates a smooth rounded-bevel normal displacement map data URL for `#aisana-lens` (DESIGN.md 1.4a). */
function buildLensMapDataUrl(size = 128, rimShare = 0.18): string | null {
  if (typeof document === "undefined") return null;
  const canvas = document.createElement("canvas");
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;
  const img = ctx.createImageData(size, size);
  const d = img.data;
  const half = size / 2;
  const rim = size * rimShare;
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const dx = x + 0.5 - half;
      const dy = y + 0.5 - half;
      const distEdge = Math.min(x, size - 1 - x, y, size - 1 - y);
      let mag = 0;
      if (distEdge < rim) {
        const t = 1 - distEdge / rim;
        // Rounded bevel profile (smooth sine curve, not linear)
        mag = Math.sin(t * Math.PI * 0.5);
      }
      const len = Math.hypot(dx, dy) || 1;
      const nx = (dx / len) * mag;
      const ny = (dy / len) * mag;
      const idx = (y * size + x) * 4;
      d[idx] = Math.round(128 + nx * 127);
      d[idx + 1] = Math.round(128 + ny * 127);
      d[idx + 2] = 128;
      d[idx + 3] = 255;
    }
  }
  ctx.putImageData(img, 0, 0);
  try {
    return canvas.toDataURL("image/png");
  } catch {
    return null;
  }
}

function LensFilter({ id, scale, mapUrl }: { id: string; scale: number; mapUrl: string }) {
  return (
    <filter id={id} x="0%" y="0%" width="100%" height="100%" colorInterpolationFilters="sRGB">
      <feImage href={mapUrl} result="map" preserveAspectRatio="none" />
      <feDisplacementMap in="SourceGraphic" in2="map" scale={scale + 2} xChannelSelector="R" yChannelSelector="G" result="dispR" />
      <feColorMatrix in="dispR" type="matrix" values="1 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0" result="r" />
      <feDisplacementMap in="SourceGraphic" in2="map" scale={scale} xChannelSelector="R" yChannelSelector="G" result="dispG" />
      <feColorMatrix in="dispG" type="matrix" values="0 0 0 0 0  0 1 0 0 0  0 0 0 0 0  0 0 0 1 0" result="g" />
      <feDisplacementMap in="SourceGraphic" in2="map" scale={scale - 2} xChannelSelector="R" yChannelSelector="G" result="dispB" />
      <feColorMatrix in="dispB" type="matrix" values="0 0 0 0 0  0 0 0 0 0  0 0 1 0 0  0 0 0 1 0" result="b" />
      <feBlend in="r" in2="g" mode="screen" result="rg" />
      <feBlend in="rg" in2="b" mode="screen" />
    </filter>
  );
}

/**
 * What the Glass theme needs behind the keys (DESIGN.md 1.4, 1.4a, 1.5): the SVG lens filters `#aisana-lens` (scale 30)
 * and `#aisana-lens-player` (scale 48) plus the wallpaper.
 */
export default function GlassLayer({ wallpaper, art, frost = false }: { wallpaper: WallpaperId; art: string | undefined; frost?: boolean }) {
  const album = wallpaper === "album" && art !== undefined;
  // `album` without a cover is `aurora`.
  const id = wallpaper === "album" && !album ? "aurora" : wallpaper;
  const layer = useRef<HTMLDivElement>(null);
  const [status, setStatus] = useState<Status>("pending");
  const [url, setUrl] = useState<string | null>(null);
  const current = useRef<string | null>(null);
  const frostUrl = useRef<string | null>(null);
  const lensMap = useMemo(() => buildLensMapDataUrl(128, 0.18), []);

  useEffect(() => {
    const el = layer.current;
    if (!el) return;
    let cancelled = false;
    void (async () => {
      const size = bitmapSize(el.offsetWidth || window.innerWidth, el.offsetHeight || window.innerHeight, window.devicePixelRatio || 1);
      let base: HTMLCanvasElement | null = null;
      try {
        base = await renderWallpaper(id, album ? art : undefined, size);
      } catch {
        base = null;
      }
      const next = base ? await canvasToObjectUrl(base) : null;
      if (cancelled) {
        if (next) URL.revokeObjectURL(next);
        return;
      }
      if (!base || !next) {
        setStatus("failed");
        return;
      }
      // Keep the old picture on screen until the new one is ready, then drop it.
      const old = current.current;
      current.current = next;
      setUrl(next);
      setStatus("ready");
      if (old) URL.revokeObjectURL(old);

      const root = document.documentElement;
      const oldFrost = frostUrl.current;
      let nextFrost: string | null = null;
      if (frost) {
        const f = renderFrost(base);
        nextFrost = f ? await canvasToObjectUrl(f) : null;
        if (cancelled) {
          if (nextFrost) URL.revokeObjectURL(nextFrost);
          return;
        }
      }
      frostUrl.current = nextFrost;
      if (nextFrost) root.style.setProperty(FROST_IMAGE_VAR, `url("${nextFrost}")`);
      else root.style.removeProperty(FROST_IMAGE_VAR);
      if (oldFrost) URL.revokeObjectURL(oldFrost);
    })();
    return () => {
      cancelled = true;
    };
  }, [id, album, art, frost]);

  // Unmount: free the pictures and the property.
  useEffect(
    () => () => {
      if (current.current) URL.revokeObjectURL(current.current);
      if (frostUrl.current) URL.revokeObjectURL(frostUrl.current);
      current.current = frostUrl.current = null;
      document.documentElement.style.removeProperty(FROST_IMAGE_VAR);
    },
    [],
  );

  return (
    <>
      {lensMap && (
        <svg width="0" height="0" style={{ position: "absolute" }} aria-hidden="true">
          <LensFilter id="aisana-lens" scale={30} mapUrl={lensMap} />
          <LensFilter id="aisana-lens-player" scale={48} mapUrl={lensMap} />
        </svg>
      )}
      <div
        ref={layer}
        className="wallpaper"
        data-wallpaper={id}
        data-status={status}
        style={url && status === "ready" ? { backgroundImage: `url("${url}")` } : undefined}
        aria-hidden="true"
      />
    </>
  );
}
