/// <reference types="node" />
// Owner 2026-12-08 (replaces T35.1b ~0.8): without blur the island background is opaque, DESIGN §10.1 `--panel`,
// so the text of the window behind never shows through. 2026-12-14: no system acrylic and no blur either (DESIGN §11.2).
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const css = readFileSync(new URL("../src/island/island.css", import.meta.url), "utf8");

describe("island panel opacity", () => {
  it("theme backgrounds are the dense §11.2 surfaces of 2026-12-14, no blur at all", () => {
    const bgs = [...css.matchAll(/--island-bg:\s*([^;]+);/g)].map((m) => m[1]?.trim());
    expect(bgs).toEqual([
      "linear-gradient(180deg, rgb(24 27 36 / 0.97), rgb(13 15 21 / 0.98))",
      "linear-gradient(180deg, rgb(252 252 254 / 0.97), rgb(242 243 247 / 0.98))",
      "rgb(16 16 18 / 0.98)",
      "rgb(247 247 248 / 0.98)",
      "#181b21",
      "#ffffff",
    ]);
    expect(css).not.toMatch(/backdrop-filter\s*:\s*(?!none)/);
    expect(css).not.toContain("data-island-glass");
  });

  it("the tray panel has the same surfaces and no blur", () => {
    const tray = readFileSync(new URL("../src/tray/tray.css", import.meta.url), "utf8");
    expect(tray).toContain("background: linear-gradient(180deg, rgb(24 27 36 / 0.97), rgb(13 15 21 / 0.98));");
    expect(tray).toContain("background: linear-gradient(180deg, rgb(252 252 254 / 0.97), rgb(242 243 247 / 0.98));");
    expect(tray).toContain("background: rgb(16 16 18 / 0.98);");
    expect(tray).toContain("background: rgb(247 247 248 / 0.98);");
    expect(tray).not.toContain("backdrop-filter");
    expect(tray).not.toContain("data-glass");
  });

  it("the panel width never depends on its own window, and words never break in the middle", () => {
    // The window follows the panel (island_rect): `100vw` made each report narrow both (0.90.0: a ~250 px column).
    expect(css).not.toMatch(/calc\(100vw/);
    // T65.7: the listening capsule is as wide as its content, 64 px high, without the wave; an error card has no red stripe.
    expect(css).toMatch(/\.island-expanded\.is-solo\.is-capsule\s*\{[^}]*width:\s*max-content;\s*height:\s*64px;/s);
    expect(css).not.toContain("island-capsule-wave");
    expect(css).not.toMatch(/\.island-error-card\s*\{[^}]*border-(inline-start|left)/s);
    expect(css).toMatch(/\.island-expanded\.is-w-560\s*\{\s*width:\s*min\(560px, calc\(var\(--island-screen-w, 100vw\) - 8px\)\);/);
    expect(css).not.toMatch(/word-break\s*:/);
    expect(css).not.toMatch(/overflow-wrap\s*:\s*anywhere/);
    expect(css).toMatch(/\.island-reply\s*\{[^}]*overflow-wrap:\s*break-word/s);
  });

  it("no opacity declaration on a panel-level compact rule", () => {
    const rules = [...css.matchAll(/(^|\n)(\.island-compact[^{,]*?)\s*\{([^}]*)\}/g)];
    expect(rules.length).toBeGreaterThan(0);
    for (const [, , selector = "", body = ""] of rules) {
      const panelLevel = /^\.island-compact(\.[\w-]+|:[\w-]+)*$/.test(selector.trim());
      if (panelLevel) expect(body, selector).not.toMatch(/(^|;|\s)opacity\s*:/);
    }
  });

  it("island panel uses §11.2 glass shadow, straight top notch, and 0.6 pinned paused opacity (T35.1c)", () => {
    expect(css).toContain("--island-border: rgba(255, 255, 255, 0.10)");
    expect(css).toMatch(/\.island-panel\s*\{[^}]*box-shadow:\s*var\(--island-glass-shadow\)/s);
    expect(css).not.toMatch(/\.island-host\[data-island-theme="light"\]\s+\.island-panel\s*\{[^}]*box-shadow/s);
    expect(css).not.toContain(".island-notch-ear");
    expect(css).toMatch(/\.island-compact\.island-notch\s*\{[^}]*border-top:\s*0;[^}]*border-radius:\s*0 0 20px 20px/s);
    expect(css).toMatch(/\.island-compact-text\.is-paused-pinned[\s\S]*?opacity:\s*0\.6/);
  });
});
