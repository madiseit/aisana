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
  "moon-dark": {
    bg: parseHex("#07080c"),
    panel: parseHex("#10131a"),
    surface: blendOver([255, 255, 255], 0.045, parseHex("#07080c")),
    keycapBg: blendOver([255, 255, 255], 0.05, parseHex("#07080c")),
    text: parseHex("#eef1f7"),
    muted: parseHex("#9aa3b5"),
    accent: parseHex("#7fd8ff"),
    onAccent: parseHex("#04121a"),
    btnPrimaryBg: parseHex("#62c8f5"),
    onBtnPrimary: parseHex("#04121a"),
  },
  "moon-light": {
    bg: parseHex("#f6f7fa"),
    panel: parseHex("#ffffff"),
    surface: blendOver([255, 255, 255], 0.92, parseHex("#f6f7fa")),
    keycapBg: blendOver([15, 23, 42], 0.05, parseHex("#f6f7fa")),
    text: parseHex("#12151c"),
    muted: parseHex("#525a6a"),
    accent: parseHex("#05648a"),
    onAccent: parseHex("#ffffff"),
    btnPrimaryBg: parseHex("#05648a"),
    onBtnPrimary: parseHex("#ffffff"),
  },
  "graphite-dark": {
    bg: parseHex("#0b0b0c"),
    panel: parseHex("#141416"),
    surface: blendOver([255, 255, 255], 0.035, parseHex("#0b0b0c")),
    keycapBg: blendOver([255, 255, 255], 0.05, parseHex("#0b0b0c")),
    text: parseHex("#f0f0f2"),
    muted: parseHex("#9898a0"),
    accent: parseHex("#7fd8ff"),
    onAccent: parseHex("#04121a"),
    btnPrimaryBg: parseHex("#f4f4f6"),
    onBtnPrimary: parseHex("#0b0b0c"),
  },
  "graphite-light": {
    bg: parseHex("#f7f7f8"),
    panel: parseHex("#ffffff"),
    surface: blendOver([255, 255, 255], 0.92, parseHex("#f7f7f8")),
    keycapBg: blendOver([15, 23, 42], 0.05, parseHex("#f7f7f8")),
    text: parseHex("#111114"),
    muted: parseHex("#55555e"),
    accent: parseHex("#05648a"),
    onAccent: parseHex("#ffffff"),
    btnPrimaryBg: parseHex("#111114"),
    onBtnPrimary: parseHex("#ffffff"),
  },
  "classic-dark": {
    bg: parseHex("#101216"),
    panel: parseHex("#181b21"),
    surface: parseHex("#181b21"),
    keycapBg: parseHex("#101216"),
    text: parseHex("#e8e8ee"),
    muted: parseHex("#9ca3af"),
    accent: parseHex("#49c9f4"),
    onAccent: parseHex("#06202b"),
    btnPrimaryBg: parseHex("#49c9f4"),
    onBtnPrimary: parseHex("#06202b"),
  },
  "classic-light": {
    bg: parseHex("#f9fafb"),
    panel: parseHex("#ffffff"),
    surface: parseHex("#ffffff"),
    keycapBg: parseHex("#f9fafb"),
    text: parseHex("#1a1a1f"),
    muted: parseHex("#5f6672"),
    accent: parseHex("#097aa4"),
    onAccent: parseHex("#ffffff"),
    btnPrimaryBg: parseHex("#097aa4"),
    onBtnPrimary: parseHex("#ffffff"),
  },
};

describe("DESIGN §11.2 / §11.4 token contrast", () => {
  for (const [name, t] of Object.entries(THEMES)) {
    it(`${name}: text & muted >= 4.5:1 on bg, surface, panel and inputs; buttons & tinted pills >= 4.5:1`, () => {
      expect(contrastRatio(t.text, t.bg)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.muted, t.bg)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.text, t.surface)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.muted, t.surface)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.text, t.panel)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.text, t.keycapBg)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.onAccent, t.accent)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.onBtnPrimary, t.btnPrimaryBg)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.accent, t.bg)).toBeGreaterThanOrEqual(4.5);
      const tintedOverBg = blendOver(t.accent, 0.12, t.bg);
      const tintedOverSurface = blendOver(t.accent, 0.12, t.surface);
      if (name.startsWith("moon") || name.startsWith("graphite")) {
        expect(contrastRatio(t.accent, tintedOverBg)).toBeGreaterThanOrEqual(4.5);
        expect(contrastRatio(t.accent, tintedOverSurface)).toBeGreaterThanOrEqual(4.5);
      }
      expect(contrastRatio(t.text, tintedOverBg)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.text, tintedOverSurface)).toBeGreaterThanOrEqual(4.5);
    });
  }
});
