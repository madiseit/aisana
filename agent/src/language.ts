import type { LanguageSetting, LayoutFile } from "@aisana/shared";
import { call } from "./ipc";

/**
 * `save_layout` for every screen that is not the language picker (T65.7). A screen holds the layout or its `display` as it
 * was when the screen was opened; saving that would put the old language back, so the language is always the saved one.
 */
export async function saveLayoutKeepingLanguage(layout: LayoutFile) {
  const fresh = await call("get_layout");
  const display = { ...layout.display };
  if (fresh.display.language === undefined) delete display.language;
  else display.language = fresh.display.language;
  return call("save_layout", { layout: { ...layout, display } });
}

/** Fired on `window` after the language setting was saved; the root of the window applies it at once. */
export const LANGUAGE_EVENT = "aisana:language";

/**
 * Saves `display.language` (only that field of the freshest layout) and tells the window. Returns whether the PC accepted
 * it; the window switches in either case, so the choice is never "stuck" on a failed save.
 */
export async function saveLanguage(language: LanguageSetting): Promise<boolean> {
  window.dispatchEvent(new CustomEvent(LANGUAGE_EVENT, { detail: { language } }));
  try {
    const fresh = await call("get_layout");
    const result = await call("save_layout", { layout: { ...fresh, display: { ...fresh.display, language } } });
    return result.ok;
  } catch {
    return false;
  }
}
