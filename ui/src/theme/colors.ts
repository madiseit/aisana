import { hexOfRgb, readableFace } from "./contrast";

/** Accent colour when the layout names none (DATA_MODEL.md 3.1). */
export const DEFAULT_ACCENT = "#49C9F4";

/** `#rgb` / `#rrggbb` -> [r, g, b]; anything else -> null. */
export function parseHex(color: string): [number, number, number] | null {
  const m = /^#([0-9a-fA-F]{6})$/.exec(color) ?? /^#([0-9a-fA-F]{3})$/.exec(color);
  if (!m || !m[1]) return null;
  const h = m[1].length === 3 ? [...m[1]].map((c) => c + c).join("") : m[1];
  return [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16)];
}

const mix = (c: number, target: number, amount: number): number => Math.round(c + (target - c) * amount);

/** `rgb` mixed with white (`amount` > 0) or black (`amount` < 0) in sRGB, as `r,g,b`. */
export function shade([r, g, b]: [number, number, number], amount: number): string {
  const target = amount >= 0 ? 255 : 0;
  const a = Math.abs(amount);
  return `${mix(r, target, a)},${mix(g, target, a)},${mix(b, target, a)}`;
}

export const luminance = ([r, g, b]: [number, number, number]): number => 0.2126 * r + 0.7152 * g + 0.0722 * b;

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  const rn = r / 255, gn = g / 255, bn = b / 255;
  const max = Math.max(rn, gn, bn), min = Math.min(rn, gn, bn);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h = 0;
  if (max === rn) h = (gn - bn) / d + (gn < bn ? 6 : 0);
  else if (max === gn) h = (bn - rn) / d + 2;
  else h = (rn - gn) / d + 4;
  return [h / 6, s, l];
}

function hslToHex(h: number, s: number, l: number): string {
  const hue2rgb = (p: number, q: number, t: number) => {
    const tt = t < 0 ? t + 1 : t > 1 ? t - 1 : t;
    if (tt < 1 / 6) return p + (q - p) * 6 * tt;
    if (tt < 1 / 2) return q;
    if (tt < 2 / 3) return p + (q - p) * (2 / 3 - tt) * 6;
    return p;
  };
  let r: number, g: number, b: number;
  if (s === 0) { r = g = b = l; } else {
    const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
    const p = 2 * l - q;
    r = hue2rgb(p, q, h + 1 / 3);
    g = hue2rgb(p, q, h);
    b = hue2rgb(p, q, h - 1 / 3);
  }
  return `#${[r, g, b].map((v) => Math.round(Math.min(1, Math.max(0, v)) * 255).toString(16).padStart(2, "0")).join("")}`;
}

/** Studio matte key colours (DESIGN.md 1.2a): -25% HSL saturation, <= 6% lightness gradient, >= 4.5:1 contrast. */
export function matteColorVars(color: string | undefined): Record<string, string> {
  const rgb = color ? parseHex(color) : null;
  if (!rgb) return {};
  const [h, s, l] = rgbToHsl(rgb[0], rgb[1], rgb[2]);
  const ms = Math.max(0, s * 0.75);
  const top = hslToHex(h, ms, Math.min(1, l + 0.03));
  const bottom = hslToHex(h, ms, Math.max(0, l - 0.03));
  const face = readableFace(top, bottom, hslToHex(h, ms, l));
  return { "--cm-top": face.top, "--cm-bottom": face.bottom, "--cm-on": face.label };
}

/**
 * CSS variables of a coloured key, so that every theme can build its own look from one colour:
 * `--c`, `--c-top` (12% lighter), `--c-bottom` (18% darker), `--c-a16/a30/a50` (the colour with that opacity)
 * and `--c-ink` (the colour itself, or a light grey when it is too dark to read on black).
 * No valid colour: no variables.
 */
export function colorVars(color: string | undefined): Record<string, string> {
  const rgb = color ? parseHex(color) : null;
  if (!rgb || !color) return {};
  const [r, g, b] = rgb;
  // The gradient of Studio/Glass; where the colour is a mid tone the face is darkened until its label is readable.
  const face = readableFace(hexOfRgb(shade(rgb, 0.12)), hexOfRgb(shade(rgb, -0.18)), hexOfRgb(rgb.join(",")));
  return {
    "--c": color,
    "--c-on": face.label,
    "--c-on-shadow": face.label === "#ffffff" ? "0 1px 2px rgba(0,0,0,0.9)" : "none",
    "--c-top": face.top,
    "--c-bottom": face.bottom,
    "--c-a16": `rgba(${r},${g},${b},0.16)`,
    "--c-a30": `rgba(${r},${g},${b},0.30)`,
    "--c-a32": `rgba(${r},${g},${b},0.32)`,
    "--c-a50": `rgba(${r},${g},${b},0.5)`,
    "--c-ink": luminance(rgb) < 64 ? "#e5e5e5" : color,
  };
}
