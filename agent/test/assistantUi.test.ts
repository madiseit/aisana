import { describe, expect, test } from "vitest";
import { t, type LayoutFile } from "@aisana/shared";
import { addButtonAt } from "../src/editor/addButton";
import { dragSize, resizeItem } from "../src/tabs/editorOps";
import { defaultWidgetSize } from "../src/tabs/layoutOps";

const baseDisplay = {
  dimAfterSec: 60,
  dimLevel: 0.3,
  sleepAfterSec: 600,
  pixelShift: true,
  night: { enabled: false, from: "23:00", to: "07:00" },
};

describe("M48 T48.7 Assistant widget editor operations", () => {
  test("defaultWidgetSize adapts assistant widget size to orientation", () => {
    expect(defaultWidgetSize("assistant", "portrait")).toEqual({ w: 2, h: 3 });
    expect(defaultWidgetSize("assistant", "landscape")).toEqual({ w: 3, h: 2 });
    expect(defaultWidgetSize("assistant")).toEqual({ w: 3, h: 2 });
  });

  test("resizeItem & dragSize enforce only 2x3, 2x4, 3x2, 4x2 shapes", () => {
    const grid = { cols: 7, rows: 4 };
    const page = { id: "main", name: "Main", items: [{ id: "w-ast", kind: "assistant" as const, x: 0, y: 0, w: 3, h: 2 }] };
    expect(resizeItem(page, grid, "w-ast", 3, 3)).toBeNull();
    expect(resizeItem(page, grid, "w-ast", 4, 2)?.items[0]?.w).toBe(4);

    const snapped = dragSize(page.items[0]!, grid, 0, 1); // asks 3x3 -> snaps to valid shape
    expect([[2, 3], [2, 4], [3, 2], [4, 2]].some(([w, h]) => w === snapped.w && h === snapped.h)).toBe(true);
  });

  test("addButtonAt enforces one assistant widget per page and bans popup pages", () => {
    const actions = { version: 1 as const, actions: {} };
    const landscape: LayoutFile = {
      version: 1,
      grid: { cols: 7, rows: 4 },
      display: { ...baseDisplay, orientation: "landscape" },
      pages: [
        { id: "main", name: "Main", items: [] },
        { id: "grp", name: "Group", popup: true, items: [] },
      ],
    };

    const first = addButtonAt(landscape, actions, 0, { x: 0, y: 0 }, { type: "widget", kind: "assistant" });
    expect(first.ok).toBe(true);
    if (first.ok) {
      expect(first.layout.pages[0]!.items[0]).toMatchObject({ kind: "assistant", w: 3, h: 2 });
      const second = addButtonAt(first.layout, actions, 0, { x: 4, y: 0 }, { type: "widget", kind: "assistant" });
      expect(second).toEqual({ ok: false, error: t("assistant.one_per_page") });
    }

    const popup = addButtonAt(landscape, actions, 1, { x: 0, y: 0 }, { type: "widget", kind: "assistant" });
    expect(popup).toEqual({ ok: false, error: t("assistant.no_popup") });
  });
});
