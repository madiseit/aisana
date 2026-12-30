import type { TabId } from "./App";

export type BusyLine = "files.busy_deck" | "files.busy_settings";

/** Fired on `window` when a held file has been read: an open page that holds a copy of it reads it again (T77.13). */
export const FILES_READ_EVENT = "aisana:files-read";

/** Whether a file that was held is held no more. */
export function filesRead(before: readonly string[], now: readonly string[]): boolean {
  return before.some((file) => !now.includes(file));
}

/**
 * T77.8: a file of the deck or the settings that another program holds is not read yet and not written. The page that
 * would edit it says so instead of showing what stands in for it (`instead`); the settings are said on every page.
 */
export function busyLine(tab: TabId, busy: readonly string[]): { line: BusyLine; instead: boolean } | null {
  const deck = busy.includes("layout.json") || busy.includes("actions.json");
  const settings = busy.includes("config.json");
  if (tab === "deck" && deck) return { line: "files.busy_deck", instead: true };
  if (settings) return { line: "files.busy_settings", instead: tab === "settings" || tab === "deck" };
  return null;
}
