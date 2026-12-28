import { describe, expect, it } from "vitest";
import {
  SIDEBAR_AUTO_COLLAPSE_QUERY,
  SIDEBAR_STORAGE_KEY,
  applyNarrowBoundary,
  createInitialSidebarState,
  isSidebarCollapsed,
  readUserCollapsed,
  setSidebarExpandedForSearch,
  toggleSidebarLayout,
} from "../src/ui/sidebarState";

function memoryStorage(initial: Record<string, string> = {}) {
  const data = new Map(Object.entries(initial));
  return {
    getItem: (key: string) => data.get(key) ?? null,
    setItem: (key: string, value: string) => {
      data.set(key, value);
    },
  };
}

describe("sidebarState (T76.1)", () => {
  it("uses 960 px breakpoint via max-width: 959px", () => {
    expect(SIDEBAR_AUTO_COLLAPSE_QUERY).toBe("(max-width: 959px)");
  });

  it("defaults to expanded when no preference is stored", () => {
    const storage = memoryStorage();
    expect(readUserCollapsed(storage)).toBe(false);
    const wide = createInitialSidebarState(false, storage);
    expect(isSidebarCollapsed(wide)).toBe(false);
  });

  it("respects stored collapsed preference on wide windows", () => {
    const storage = memoryStorage({ [SIDEBAR_STORAGE_KEY]: "collapsed" });
    const wide = createInitialSidebarState(false, storage);
    expect(isSidebarCollapsed(wide)).toBe(true);
  });

  it("auto-collapses below 960 px without mutating saved user preference", () => {
    const storage = memoryStorage({ [SIDEBAR_STORAGE_KEY]: "expanded" });
    const initial = createInitialSidebarState(false, storage);
    expect(isSidebarCollapsed(initial)).toBe(false);

    const narrowed = applyNarrowBoundary(initial, true);
    expect(isSidebarCollapsed(narrowed)).toBe(true);
    expect(narrowed.userCollapsed).toBe(false);

    // Widening back restores the user's expanded choice.
    const widened = applyNarrowBoundary(narrowed, false);
    expect(isSidebarCollapsed(widened)).toBe(false);
    expect(widened.userCollapsed).toBe(false);
  });

  it("keeps manual override while narrow and clears it when crossing 960 px", () => {
    const storage = memoryStorage({ [SIDEBAR_STORAGE_KEY]: "expanded" });
    const narrowed = createInitialSidebarState(true, storage);
    expect(isSidebarCollapsed(narrowed)).toBe(true);

    // User temporarily expands while narrow: does not persist.
    const toggled = toggleSidebarLayout(narrowed);
    expect(toggled.persistCollapsed).toBeNull();
    expect(isSidebarCollapsed(toggled.next)).toBe(false);
    expect(toggled.next.userCollapsed).toBe(false);

    // Crossing to wide clears override and uses saved preference (expanded).
    const widened = applyNarrowBoundary(toggled.next, false);
    expect(widened.narrowOverride).toBeNull();
    expect(isSidebarCollapsed(widened)).toBe(false);

    // Crossing back to narrow auto-collapses again.
    const reNarrowed = applyNarrowBoundary(widened, true);
    expect(isSidebarCollapsed(reNarrowed)).toBe(true);
  });

  it("restores saved collapsed preference after manual expand in narrow window", () => {
    const storage = memoryStorage({ [SIDEBAR_STORAGE_KEY]: "collapsed" });
    const narrowed = createInitialSidebarState(true, storage);
    const expanded = setSidebarExpandedForSearch(narrowed);
    expect(expanded.persistCollapsed).toBeNull();
    expect(isSidebarCollapsed(expanded.next)).toBe(false);

    const widened = applyNarrowBoundary(expanded.next, false);
    expect(widened.narrowOverride).toBeNull();
    expect(isSidebarCollapsed(widened)).toBe(true);
  });

  it("persists manual toggle on wide windows", () => {
    const storage = memoryStorage();
    const wide = createInitialSidebarState(false, storage);
    const collapsed = toggleSidebarLayout(wide);
    expect(collapsed.persistCollapsed).toBe(true);
    expect(isSidebarCollapsed(collapsed.next)).toBe(true);

    const expanded = toggleSidebarLayout(collapsed.next);
    expect(expanded.persistCollapsed).toBe(false);
    expect(isSidebarCollapsed(expanded.next)).toBe(false);
  });
});
