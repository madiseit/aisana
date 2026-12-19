import { useEffect, useState } from "react";
import { emit, listen } from "@tauri-apps/api/event";
import { HighlightOverlay, type HighlightEvent } from "@aisana/ui";
import { applyAccent } from "./accent";
import { call } from "./ipc";

/**
 * The root of the highlight window (`index.html?highlight=1`, T27.2): a transparent, click-through window over a monitor. The agent
 * sends `highlight { rect, text, step?, total? }` (CSS pixels of this window) and `highlight_clear`; the page draws the frame and the
 * bubble. It decides nothing: when the highlight ends is the agent's business.
 */
export default function HighlightApp() {
  const [highlight, setHighlight] = useState<HighlightEvent | null>(null);
  const [theme, setTheme] = useState<"light" | "dark">(window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark");

  useEffect(() => {
    document.body.style.background = "transparent";
    document.documentElement.style.background = "transparent";
    // DESIGN §10.1: the frame takes the window accent (--accent); the legacy violet migrates to the default.
    call("get_layout").then(
      (l) => applyAccent(l.display.accent),
      () => {},
    );
    const media = window.matchMedia("(prefers-color-scheme: light)");
    const onTheme = () => setTheme(media.matches ? "light" : "dark");
    media.addEventListener("change", onTheme);
    const offs: Array<() => void> = [];
    let live = true;
    const listening = [
      listen<HighlightEvent>("highlight", (e) => setHighlight(e.payload)),
      listen("highlight_clear", () => setHighlight(null)),
    ];
    Promise.all(listening).then(
      (unlisten) => {
        if (!live) return unlisten.forEach((f) => f());
        offs.push(...unlisten);
        // The window may be new: what is highlighted now was sent before this page listened.
        void emit("highlight_ready");
      },
      (e) => console.error("highlight window cannot listen", e),
    );
    return () => {
      live = false;
      offs.forEach((f) => f());
      media.removeEventListener("change", onTheme);
    };
  }, []);

  return <HighlightOverlay highlight={highlight} theme={theme} viewport={{ width: window.innerWidth, height: window.innerHeight }} />;
}
