/// <reference types="node" />
// DESIGN §14.17 (2026-12-26): the island is one 100% opaque surface across all themes, no blur, no inner cards,
// hairline border <= 6%, 64 px short capsule, 560 px expanded, 180 ms morph.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const css = readFileSync(new URL("../src/island/island.css", import.meta.url), "utf8");

describe("island panel opacity", () => {
  it("theme backgrounds are 100% opaque solid surfaces (§14.17), no blur at all", () => {
    const bgs = [...css.matchAll(/--island-bg:\s*([^;]+);/g)].map((m) => m[1]?.trim());
    expect(bgs).toEqual([
      "#141720",
      "#f7f8fb",
      "#101012",
      "#f7f7f8",
      "#181b21",
      "#ffffff",
    ]);
    expect(css).not.toMatch(/backdrop-filter\s*:\s*(?!none)/);
    expect(css).not.toContain("data-island-glass");
    // No semi-transparent rgb/rgba values anywhere in --island-bg.
    for (const bg of bgs) {
      expect(bg).not.toMatch(/rgba?\(/);
    }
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

  it("the panel width never depends on its own window, has no inner cards, and words never break in the middle", () => {
    expect(css).not.toMatch(/calc\(100vw/);
    expect(css).toMatch(/\.island-expanded\.is-capsule\s*\{[^}]*height:\s*64px;/s);
    expect(css).not.toContain("island-capsule-wave");
    expect(css).not.toContain(".island-card {");
    expect(css).not.toContain(".island-error-card {");
    expect(css).not.toContain(".island-orb-slot.is-capsule::before");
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

  it("island panel uses <= 6% hairline border, single soft shadow, 180 ms morph, and no opacity fade on panel (§14.17)", () => {
    expect(css).toContain("--island-border: rgba(255, 255, 255, 0.06)");
    expect(css).toContain("--island-border: rgba(15, 23, 42, 0.06)");
    expect(css).toContain("--dur-slow: 180ms");
    expect(css).toMatch(/\.island-panel\s*\{[^}]*box-shadow:\s*var\(--island-glass-shadow\)/s);
    expect(css).not.toMatch(/\.island-panel\s*\{[^}]*opacity var\(/s);
    expect(css).not.toContain(".island-notch-ear");
    expect(css).toMatch(/\.island-compact\.island-notch\s*\{[^}]*border-top:\s*0;[^}]*border-radius:\s*0 0 20px 20px/s);
    expect(css).toMatch(/\.island-compact-text\.is-paused-pinned[\s\S]*?opacity:\s*0\.6/);
  });
});
