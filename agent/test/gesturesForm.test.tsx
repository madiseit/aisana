import { describe, expect, it } from "vitest";
import { renderToString } from "react-dom/server";
import { setLanguage, type ActionsFile, type ButtonItem, type DisplaySettings, type Page } from "@aisana/shared";
import ItemForm from "../src/tabs/itemForm";

const DISPLAY: DisplaySettings = {
  theme: "studio",
  accent: "#7c5cff",
  wallpaper: "interior",
  dimAfterSec: 60,
  dimLevel: 0.3,
  sleepAfterSec: 600,
  pixelShift: true,
  night: { enabled: true, from: "23:00", to: "07:00" },
};

const ACTIONS: ActionsFile = {
  version: 1,
  actions: {
    "play-pause": { name: "Play/Pause", type: "media", op: "play_pause" },
    "next-track": { name: "Next track", type: "media", op: "next" },
    "mute-mic": { name: "Mute mic", type: "media", op: "mute" },
  },
};

const PAGE: Page = {
  id: "main",
  name: "Main",
  items: [],
};

describe("T44.1b PC button editor gestures block", () => {
  it("renders collapsed 'More gestures' disclosure under Action in ru and en", () => {
    const item: ButtonItem = {
      id: "btn-1",
      kind: "button",
      x: 0,
      y: 0,
      w: 1,
      h: 1,
      actionId: "play-pause",
      doubleActionId: "next-track",
      holdActionId: "mute-mic",
    };

    setLanguage("ru");
    const ruHtml = renderToString(
      <ItemForm
        item={item}
        display={DISPLAY}
        page={{ ...PAGE, items: [item] }}
        pages={[PAGE]}
        grid={{ cols: 7, rows: 4 }}
        actions={ACTIONS}
        onChange={() => {}}
        onDelete={() => {}}
        onChangeAction={() => {}}
      />,
    );
    const idxDoes = ruHtml.indexOf("Делает:");
    const idxGestures = ruHtml.indexOf("Ещё жесты");
    expect(idxDoes).toBeGreaterThan(-1);
    expect(idxGestures).toBeGreaterThan(idxDoes);
    // Disclosure starts collapsed, so aria-expanded="false"
    expect(ruHtml).toContain('aria-expanded="false"');

    setLanguage("en");
    const enHtml = renderToString(
      <ItemForm
        item={item}
        display={DISPLAY}
        page={{ ...PAGE, items: [item] }}
        pages={[PAGE]}
        grid={{ cols: 7, rows: 4 }}
        actions={ACTIONS}
        onChange={() => {}}
        onDelete={() => {}}
        onChangeAction={() => {}}
      />,
    );
    expect(enHtml).toContain("More gestures");
  });
});
