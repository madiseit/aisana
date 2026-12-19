import { afterEach, describe, expect, test, vi } from "vitest";
import type { LayoutFile } from "@aisana/shared";

const call = vi.hoisted(() => vi.fn());
vi.mock("../src/ipc", () => ({ call }));

import { saveLayoutKeepingLanguage } from "../src/language";

afterEach(() => call.mockReset());

const layout = (display: object) => ({ display, pages: [] }) as unknown as LayoutFile;

// T65.7: a screen opened while the interface was Russian must not put Russian back when it saves something else.
describe("saveLayoutKeepingLanguage", () => {
  test.each([
    ["kk", "ru"],
    ["kk", undefined],
    [undefined, "ru"],
  ])("saved %s stays when a screen holds %s", async (saved, stale) => {
    call.mockImplementation(async (cmd: string) => (cmd === "get_layout" ? layout(saved ? { language: saved } : {}) : { ok: true }));
    await saveLayoutKeepingLanguage(layout({ theme: "moon", ...(stale ? { language: stale } : {}) }));
    const sent = call.mock.calls.find(([cmd]) => cmd === "save_layout")![1].layout.display;
    expect(sent.language).toBe(saved);
    expect(sent.theme).toBe("moon");
  });
});