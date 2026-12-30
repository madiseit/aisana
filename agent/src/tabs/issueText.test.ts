import { describe, expect, it } from "vitest";
import { setLanguage, validateLayout, type ActionsFile, type LayoutFile } from "@aisana/shared";
import { describeIssue } from "./issueText";

// T77.4: every kind of "it was deleted" the deck can show, on a page with a Russian name.
const layout = {
  version: 1,
  grid: { cols: 7, rows: 4 },
  pages: [
    {
      id: "home",
      name: "Дом",
      items: [
        { id: "a", kind: "button", x: 0, y: 0, w: 1, h: 1, actionId: "gone_action" },
        { id: "b", kind: "button", x: 1, y: 0, w: 1, h: 1, navigate: "gone_page" },
        { id: "c", kind: "button", x: 2, y: 0, w: 1, h: 1, popup: "gone_group" },
        { id: "d", kind: "button", x: 3, y: 0, w: 1, h: 1, actionId: "kept", doubleActionId: "gone_double", holdActionId: "gone_hold" },
      ],
    },
  ],
} as unknown as LayoutFile;
const actions = { version: 1, actions: { kept: { type: "url", url: "https://example.com" } } } as unknown as ActionsFile;

describe("issues of the deck in the language of the window", () => {
  it("keeps the order, the paths and the English message for the log", () => {
    const issues = validateLayout(layout, actions);
    expect(issues.map((i) => [i.path, i.code, i.arg])).toEqual([
      ["/pages/0/items/0", "action_gone", "gone_action"],
      ["/pages/0/items/1", "page_gone", "gone_page"],
      ["/pages/0/items/2", "popup_gone", "gone_group"],
      ["/pages/0/items/3/doubleActionId", "gesture_gone", "gone_double"],
      ["/pages/0/items/3/holdActionId", "gesture_gone", "gone_hold"],
    ]);
    expect(issues[0]?.message).toBe('action "gone_action" no longer exists — choose another');
  });

  it("shows no English word in the Russian window", () => {
    setLanguage("ru");
    const lines = validateLayout(layout, actions).map((i) => describeIssue(i, layout));
    setLanguage("en");
    expect(lines).toHaveLength(5);
    for (const line of lines) expect(line).not.toMatch(/[A-Za-z]/);
  });

  it("falls back to the message of the PC for what has no line of its own", () => {
    expect(describeIssue({ path: "/pages/0/items/0", message: "item overlaps 'b'" }, layout)).toContain("item overlaps 'b'");
    expect(describeIssue({ path: "", message: "cannot write layout.json", code: "not_known" }, layout)).toContain("cannot write layout.json");
  });
});
