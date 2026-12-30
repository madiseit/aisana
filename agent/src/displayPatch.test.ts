import { describe, expect, test, vi } from "vitest";
import type { DisplaySettings, LayoutFile } from "@aisana/shared";

// The file of the deck as the PC keeps it, and what stands in for it while another program holds it.
const real = { theme: "glass", windowTheme: "system", windowStyle: "graphite", accent: "#ef4444", wallpaper: "ocean", dimAfterSec: 120, saverAfterSec: 1200, faceGlow: "off", language: "ru" } as unknown as DisplaySettings;
const standIn = { theme: "studio", dimAfterSec: 60, saverAfterSec: 600 } as unknown as DisplaySettings;
let file = { display: real } as LayoutFile;
let held = true;

vi.mock("./ipc", () => ({
  call: async (command: string, args?: { layout: LayoutFile }) => {
    await Promise.resolve();
    if (command === "get_layout") return structuredClone(held ? { ...file, display: standIn } : file);
    if (held) return { ok: false, issues: [] };
    file = structuredClone(args!.layout);
    return { ok: true, issues: [] };
  },
}));

const { saveDisplayPatch } = await import("./language");
const { filesRead } = await import("./busyFiles");

describe("T77.13: the look of the deck after a held file", () => {
  test("a page that was opened while the file was held changes one field of it", async () => {
    expect((await saveDisplayPatch({ windowTheme: "light" })).ok).toBe(false);
    held = false;
    for (const patch of [{ windowTheme: "light" }, { windowStyle: "classic" }, { accent: "#16a34a" }] as Partial<DisplaySettings>[]) {
      const before = file.display;
      await saveDisplayPatch(patch);
      expect(file.display).toEqual({ ...before, ...patch });
    }
    expect(file.display.theme).toBe("glass");
    expect(file.display.wallpaper).toBe("ocean");
  });

  test("two quick changes keep both", async () => {
    held = false;
    await Promise.all([saveDisplayPatch({ windowTheme: "dark" }), saveDisplayPatch({ accent: "#3b82f6" })]);
    expect([file.display.windowTheme, file.display.accent]).toEqual(["dark", "#3b82f6"]);
  });

  test("a held file that has been read is told once", () => {
    expect(filesRead([], ["layout.json"])).toBe(false);
    expect(filesRead(["layout.json"], ["layout.json"])).toBe(false);
    expect(filesRead(["layout.json", "actions.json"], ["actions.json"])).toBe(true);
    expect(filesRead(["layout.json"], [])).toBe(true);
  });
});
