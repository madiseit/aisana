import { useEffect, useState } from "react";
import { listen } from "./ipc";

/**
 * T60.F: the surface of the island and the tray panel, decided by the agent (`decka_core::backdrop`): `acrylic` (the
 * window carries the system acrylic, the page only tints it) or `solid` (an opaque surface). The window starts with
 * `?glass=`, then the event `backdrop` follows changes of the window style and of «Transparency effects». Without
 * either (a plain browser, the snapshots) there is no attribute and the CSS glass of DESIGN 11.2 stays.
 */
export type Backdrop = "acrylic" | "solid";

export function parseBackdrop(v: unknown): Backdrop | undefined {
  return v === "acrylic" || v === "solid" ? v : undefined;
}

export function useBackdrop(): Backdrop | undefined {
  const [backdrop, setBackdrop] = useState<Backdrop | undefined>(() => parseBackdrop(new URLSearchParams(window.location.search).get("glass")));
  useEffect(() => {
    let live = true;
    let off: (() => void) | undefined;
    void listen<string>("backdrop", (e) => {
      const next = parseBackdrop(e.payload);
      if (next) setBackdrop(next);
    }).then(
      (fn) => {
        if (live) off = fn;
        else fn();
      },
      () => {},
    );
    return () => {
      live = false;
      off?.();
    };
  }, []);
  useEffect(() => {
    if (backdrop) document.documentElement.setAttribute("data-glass", backdrop);
    else document.documentElement.removeAttribute("data-glass");
  }, [backdrop]);
  return backdrop;
}
