import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import type { FullState } from "@aisana/shared";
import Screensaver from "../src/display/Screensaver";
import { isNightActive } from "../src/display/idle";
import DeckScreen from "../src/screens/DeckScreen";
import { resetState, setState } from "../src/store/store";

function baseFullState(displayOverrides: Record<string, unknown> = {}, items: FullState["layout"]["pages"][number]["items"] = []): FullState {
  return {
    layout: {
      grid: { cols: 7, rows: 4 },
      display: {
        dimAfterSec: 60,
        dimLevel: 0.3,
        sleepAfterSec: 600,
        pixelShift: true,
        night: { enabled: false, from: "23:00", to: "07:00" },
        ...displayOverrides,
      },
      pages: [{ id: "main", name: "Main", items }],
    },
    sys: { uptimeSec: 100, cpu: 10, mem: { usedMb: 1000, totalMb: 8000 }, disks: [], net: { rxKbps: 0, txKbps: 0 } },
    statuses: [],
    notifications: [],
    vars: { "voice.ready": true },
    focus: { app: null },
    media: null,
    icons: {},
    face: { state: "idle" },
  };
}

describe("M48 T48.7 Assistant panel & sleep switch", () => {
  it("Screensaver renders digital clock without RingFace when display.assistant === false", () => {
    setState({ conn: "online", rev: 1, state: baseFullState({ assistant: false }) });
    const htmlOff = renderToStaticMarkup(<Screensaver />);
    expect(htmlOff).toContain("saver-clock");
    expect(htmlOff).not.toContain("ring-face");

    setState({ conn: "online", rev: 2, state: baseFullState({ assistant: true }) });
    const htmlOn = renderToStaticMarkup(<Screensaver />);
    expect(htmlOn).toContain("ring-face");
    resetState();
  });

  it("DeckScreen hides VoiceFab and Assistant widget when display.assistant === false", () => {
    setState({ conn: "online", rev: 1, state: baseFullState({ assistant: false }, [{ id: "w-ast", kind: "assistant", x: 0, y: 0, w: 4, h: 2 }]) });
    const htmlOff = renderToStaticMarkup(<DeckScreen />);
    expect(htmlOff).not.toContain("voice-fab");
    expect(htmlOff).not.toContain("assistant-widget");
    expect(htmlOff).not.toContain("voice-confirm-sheet");

    // When enabled and an assistant widget is on the page, VoiceFab stays hidden while widget renders.
    setState({ conn: "online", rev: 2, state: baseFullState({ assistant: true }, [{ id: "w-ast", kind: "assistant", x: 0, y: 0, w: 4, h: 2 }]) });
    const htmlWithWidget = renderToStaticMarkup(<DeckScreen />);
    expect(htmlWithWidget).toContain("assistant-widget");
    expect(htmlWithWidget).not.toContain("voice-fab");
    resetState();
  });

  it("isNightActive respects overnight intervals", () => {
    const display = {
      dimAfterSec: 60,
      dimLevel: 0.3,
      sleepAfterSec: 600,
      pixelShift: true,
      night: { enabled: true, from: "23:00", to: "07:00" },
    };
    expect(isNightActive(display, new Date(2026, 11, 4, 23, 30))).toBe(true);
    expect(isNightActive(display, new Date(2026, 11, 4, 3, 15))).toBe(true);
    expect(isNightActive(display, new Date(2026, 11, 4, 14, 0))).toBe(false);
    expect(isNightActive({ ...display, night: { enabled: false, from: "23:00", to: "07:00" } }, new Date(2026, 11, 4, 23, 30))).toBe(false);
  });
});
