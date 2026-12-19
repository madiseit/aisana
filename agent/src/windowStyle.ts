import { useEffect, useState } from "react";
import type { WindowStyle } from "@aisana/shared";

export const WINDOW_STYLE_STORAGE_KEY = "decka.windowStyle";
export const WINDOW_STYLE_EVENT = "aisana:window-style";

export function normalizeWindowStyle(val: unknown): WindowStyle {
  return val === "graphite" || val === "classic" || val === "moon" ? val : "moon";
}

export function getSavedWindowStyle(): WindowStyle {
  try {
    return normalizeWindowStyle(localStorage.getItem(WINDOW_STYLE_STORAGE_KEY));
  } catch {
    return "moon";
  }
}

export function applyWindowStyle(style?: WindowStyle, root: HTMLElement = document.documentElement) {
  const resolved = normalizeWindowStyle(style);
  try {
    localStorage.setItem(WINDOW_STYLE_STORAGE_KEY, resolved);
  } catch {}
  root.setAttribute("data-style", resolved);
  window.dispatchEvent(new CustomEvent(WINDOW_STYLE_EVENT, { detail: { style: resolved } }));
}

/** Hook to synchronize `data-style` on the root element with the layout setting. */
export function useApplyWindowStyle(setting?: WindowStyle) {
  const [style, setStyle] = useState<WindowStyle>(() => setting ?? getSavedWindowStyle());

  useEffect(() => {
    if (setting) setStyle(normalizeWindowStyle(setting));
  }, [setting]);

  useEffect(() => {
    applyWindowStyle(style);
  }, [style]);
}
