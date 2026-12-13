import { describe, expect, it } from "vitest";

function parseHex(hex: string): [number, number, number] {
  const clean = hex.replace(/^#/, "");
  const full = clean.length === 3 ? clean.replace(/(.)/g, "$1$1") : clean;
  return [
    parseInt(full.slice(0, 2), 16),
    parseInt(full.slice(2, 4), 16),
    parseInt(full.slice(4, 6), 16),
  ];
}

function blendOver(fg: [number, number, number], alpha: number, bg: [number, number, number]): [number, number, number] {
  return [
    fg[0] * alpha + bg[0] * (1 - alpha),
    fg[1] * alpha + bg[1] * (1 - alpha),
    fg[2] * alpha + bg[2] * (1 - alpha),
  ];
}

function luminance([r, g, b]: [number, number, number]): number {
  const lin = [r, g, b].map((v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * lin[0]! + 0.7152 * lin[1]! + 0.0722 * lin[2]!;
}

function contrastRatio(a: [number, number, number], b: [number, number, number]): number {
  const la = luminance(a);
  const lb = luminance(b);
  const hi = Math.max(la, lb);
  const lo = Math.min(la, lb);
  return (hi + 0.05) / (lo + 0.05);
}

const THEMES = {
  dark: {
    bg: parseHex("#07080c"),
    surface: blendOver([255, 255, 255], 0.045, parseHex("#07080c")),
    text: parseHex("#eef1f7"),
    muted: parseHex("#9aa3b5"),
    accent: parseHex("#7fd8ff"),
    onAccent: parseHex("#04121a"),
    btnPrimaryBg: parseHex("#62c8f5"),
  },
  light: {
    bg: parseHex("#f6f7fa"),
    surface: blendOver([255, 255, 255], 0.92, parseHex("#f6f7fa")),
    text: parseHex("#12151c"),
    muted: parseHex("#525a6a"),
    accent: parseHex("#07739c"),
    onAccent: parseHex("#ffffff"),
    btnPrimaryBg: parseHex("#07739c"),
  },
};

describe("DESIGN §11.2 token contrast", () => {
  for (const [name, t] of Object.entries(THEMES)) {
    it(`${name}: text & muted >= 4.5:1 on bg and surface, on-accent >= 4.5:1 on accent`, () => {
      expect(contrastRatio(t.text, t.bg)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.muted, t.bg)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.text, t.surface)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.muted, t.surface)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.onAccent, t.accent)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.onAccent, t.btnPrimaryBg)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.accent, t.bg)).toBeGreaterThanOrEqual(4.5);
    });
  }
});
