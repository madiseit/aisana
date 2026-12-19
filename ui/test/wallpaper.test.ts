import { describe, expect, test, vi } from "vitest";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
  addNoise,
  bitmapSize,
  FROZEN_MAX_SIDE,
  frozenSize,
  frostPosition,
  LAYER_SCALE,
  MAX_SIDE,
  NOISE_AMPLITUDE,
  renderFrozenWallpaper,
  scaledBlur,
  screenCrop,
  seeded,
  WALLPAPER_LAYERS,
} from "../src/wallpaper";

describe("bitmapSize: a quarter of the screen in device pixels", () => {
  test("A57: a 2340x1080 screen (layer 116%) gives about 585x270", () => {
    // 780x360 CSS px at dpr 3 is 2340x1080 device px.
    const s = bitmapSize(780 * LAYER_SCALE, 360 * LAYER_SCALE, 3);
    expect(s.width).toBe(585);
    expect(s.height).toBe(270);
  });
  test("a big screen is capped, a tiny preview is lifted, proportions stay", () => {
    const big = bitmapSize(4000, 2000, 2);
    expect(Math.max(big.width, big.height)).toBe(MAX_SIDE);
    expect(big.width / big.height).toBeCloseTo(2, 1);
    const tiny = bitmapSize(40, 20, 1);
    expect(tiny.width).toBeGreaterThanOrEqual(64);
    expect(tiny.width / tiny.height).toBeCloseTo(2, 1);
  });
});

describe("blur radius follows the canvas width", () => {
  test("12 px at the A57 canvas, half of it at half the width", () => {
    expect(scaledBlur(12, 585)).toBe(12);
    expect(scaledBlur(12, 292.5)).toBe(6);
    expect(scaledBlur(6, 1)).toBeGreaterThan(0);
  });
});

describe("noise against banding", () => {
  test("every colour channel moves by at most 3 and alpha is untouched", () => {
    const px = new Uint8ClampedArray(4 * 5000).fill(128);
    for (let i = 3; i < px.length; i += 4) px[i] = 200;
    addNoise(px);
    let moved = 0;
    for (let i = 0; i < px.length; i += 4) {
      for (let c = 0; c < 3; c++) expect(Math.abs((px[i + c] as number) - 128)).toBeLessThanOrEqual(NOISE_AMPLITUDE);
      expect(px[i + 3]).toBe(200);
      if (px[i] !== 128) moved++;
    }
    expect(moved).toBeGreaterThan(2000); // 6 of 7 values move the pixel
  });
  test("the same seed gives the same noise; the mean brightness stays", () => {
    const a = new Uint8ClampedArray(4 * 4000).fill(100);
    const b = new Uint8ClampedArray(4 * 4000).fill(100);
    addNoise(a, 3, 9);
    addNoise(b, 3, 9);
    expect(Array.from(a)).toEqual(Array.from(b));
    let sum = 0;
    for (let i = 0; i < a.length; i += 4) sum += a[i] as number;
    expect(sum / 4000).toBeGreaterThan(99.5);
    expect(sum / 4000).toBeLessThan(100.5);
  });
  test("the generator is in [0, 1)", () => {
    const next = seeded(5);
    for (let i = 0; i < 1000; i++) {
      const v = next();
      expect(v).toBeGreaterThanOrEqual(0);
      expect(v).toBeLessThan(1);
    }
  });
});

describe("frostPosition: the screen-sized frosted picture moved by minus the key's position", () => {
  const viewport = { width: 780, height: 360 };
  test("a key at (100, 50)", () => {
    expect(frostPosition({ left: 100, top: 50, width: 80, height: 80 }, viewport)).toEqual({ x: -100, y: -50, width: 780, height: 360 });
  });
  test("the key at the corner shows the corner of the picture", () => {
    const p = frostPosition({ left: 0, top: 0, width: 80, height: 80 }, viewport);
    expect(p.x === 0 && p.y === 0).toBe(true);
  });
  test("two keys see two different pieces; neighbours differ by exactly the key pitch", () => {
    const a = frostPosition({ left: 12, top: 12, width: 80, height: 80 }, viewport);
    const b = frostPosition({ left: 104.5, top: 12, width: 80, height: 80 }, viewport);
    expect(a.x - b.x).toBeCloseTo(92.5, 5);
    expect(a.y).toBe(b.y);
  });
  test("the piece under the key is the same piece of the picture: key position + picture offset = 0", () => {
    const rect = { left: 333.25, top: 91.5, width: 96, height: 96 };
    const p = frostPosition(rect, viewport);
    expect(rect.left + p.x).toBeCloseTo(0, 1);
    expect(rect.top + p.y).toBeCloseTo(0, 1);
  });
});

describe("the part of the wallpaper the screen shows", () => {
  test("the central 1/1.16 of the canvas", () => {
    const c = screenCrop(580, 270);
    expect(c.sw).toBeCloseTo(500, 5);
    expect(c.sh).toBeCloseTo(232.76, 1);
    expect(c.sx).toBeCloseTo(40, 5);
    expect(c.sx * 2 + c.sw).toBeCloseTo(580, 5);
  });
});

describe("gradient data of DESIGN.md 1.5", () => {
  test("every wallpaper but album has layers with sane geometry", () => {
    for (const [name, layers] of Object.entries(WALLPAPER_LAYERS)) {
      expect(layers.length, name).toBeGreaterThanOrEqual(2);
      for (const l of layers) {
        expect(l.color, name).toMatch(/^#[0-9a-f]{6}$/);
        expect(l.rx).toBeGreaterThan(0);
        expect(l.ry).toBeGreaterThan(0);
        expect(l.end).toBeGreaterThan(0);
        expect(l.end).toBeLessThanOrEqual(1);
      }
    }
  });
  test("the colour stops are the ones the contrast test checks", () => {
    expect(WALLPAPER_LAYERS.interior.map((l) => l.color)).toEqual(["#f3ede3", "#d6c8b4", "#c5b49b"]);
    expect(WALLPAPER_LAYERS.morning.map((l) => l.color)).toEqual(["#fbf5e8", "#e2d4bc", "#cbbba0"]);
    expect(WALLPAPER_LAYERS.water.map((l) => l.color)).toEqual(["#dcf1f5", "#9dd0db", "#78bccb"]);
    expect(WALLPAPER_LAYERS.linen.map((l) => l.color)).toEqual(["#f4f2ee", "#dcd7ce", "#ccc5ba"]);
  });
});

describe("frozen glass (DESIGN.md 1.4b)", () => {
  test("frozenSize scales by DPR and caps longest side at 1440 px", () => {
    expect(frozenSize(360, 800, 1)).toEqual({ width: 360, height: 800 });
    expect(frozenSize(360, 800, 3)).toEqual({ width: 648, height: FROZEN_MAX_SIDE });
    expect(frozenSize(800, 360, 3)).toEqual({ width: FROZEN_MAX_SIDE, height: 648 });
  });

  test("no ctx.filter falls back to reduced (supported: false)", async () => {
    const fakeCtx = { fillRect: vi.fn(), drawImage: vi.fn(), save: vi.fn(), restore: vi.fn(), translate: vi.fn(), scale: vi.fn(), createRadialGradient: vi.fn() };
    vi.stubGlobal("document", {
      createElement: () => ({ width: 0, height: 0, getContext: () => fakeCtx }),
    });
    try {
      const res = await renderFrozenWallpaper("interior", undefined, { width: 360, height: 800 }, 2);
      expect(res).toEqual({ canvas: null, supported: false });
    } finally {
      vi.unstubAllGlobals();
    }
  });

  test("recreates frozen copy on wallpaper and orientation change with 24px saturate(140%) brightness(1.08)", async () => {
    const filters: string[] = [];
    const created: { width: number; height: number }[] = [];
    const makeCtx = () => {
      let f = "none";
      return {
        get filter() { return f; },
        set filter(v: string) {
          f = v;
          if (v !== "none") filters.push(v);
        },
        fillStyle: "",
        fillRect: vi.fn(),
        drawImage: vi.fn(),
        save: vi.fn(),
        restore: vi.fn(),
        translate: vi.fn(),
        scale: vi.fn(),
        createRadialGradient: () => ({ addColorStop: vi.fn() }),
      };
    };
    vi.stubGlobal("document", {
      createElement: () => {
        const c = { width: 0, height: 0, getContext: () => makeCtx() };
        created.push(c);
        return c;
      },
    });
    vi.stubGlobal("Image", class {
      naturalWidth = 0;
      naturalHeight = 0;
      onerror: (() => void) | null = null;
      set src(_v: string) {
        setTimeout(() => this.onerror?.(), 0);
      }
    });
    try {
      const portrait = await renderFrozenWallpaper("interior", undefined, { width: 360, height: 800 }, 1);
      expect(portrait.supported).toBe(true);
      expect(portrait.canvas?.width).toBe(360);
      expect(portrait.canvas?.height).toBe(800);

      const morning = await renderFrozenWallpaper("morning", undefined, { width: 360, height: 800 }, 1);
      expect(morning.supported).toBe(true);
      expect(morning.canvas).not.toBe(portrait.canvas);

      const landscape = await renderFrozenWallpaper("morning", undefined, { width: 800, height: 360 }, 1);
      expect(landscape.supported).toBe(true);
      expect(landscape.canvas?.width).toBe(800);
      expect(landscape.canvas?.height).toBe(360);

      expect(filters.every((v) => v.includes("blur(24px) saturate(140%) brightness(1.08)"))).toBe(true);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  test("glass.css has no backdrop-filter on keys or media buttons", () => {
    const css = readFileSync(join(__dirname, "../src/theme/glass.css"), "utf8");
    expect(css).not.toMatch(/backdrop-filter:\s*var\(--glass-blur\)/);
  });
});
