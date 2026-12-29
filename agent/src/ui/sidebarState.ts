export const SIDEBAR_STORAGE_KEY = "decka.sidebar.v1";
export const SIDEBAR_AUTO_COLLAPSE_QUERY = "(max-width: 959px)";

export interface SidebarLayoutState {
  /** Persisted user preference (wide windows). Defaults to `false` (expanded). */
  userCollapsed: boolean;
  /** True when viewport width < 960 px (`matchMedia("(max-width: 959px)")`). */
  isNarrow: boolean;
  /** Temporary manual override while narrow; cleared whenever crossing 960 px. */
  narrowOverride: boolean | null;
}

export function readUserCollapsed(storage?: Pick<Storage, "getItem"> | null): boolean {
  if (!storage) return false;
  try {
    return storage.getItem(SIDEBAR_STORAGE_KEY) === "collapsed";
  } catch {
    return false;
  }
}

export function createInitialSidebarState(
  isNarrow: boolean,
  storage?: Pick<Storage, "getItem"> | null,
): SidebarLayoutState {
  return {
    userCollapsed: readUserCollapsed(storage),
    isNarrow,
    narrowOverride: null,
  };
}

export function isSidebarCollapsed(state: SidebarLayoutState): boolean {
  return state.isNarrow ? (state.narrowOverride ?? true) : state.userCollapsed;
}

export function toggleSidebarLayout(state: SidebarLayoutState): {
  next: SidebarLayoutState;
  persistCollapsed: boolean | null;
} {
  const current = isSidebarCollapsed(state);
  const desired = !current;
  if (state.isNarrow) {
    return {
      next: { ...state, narrowOverride: desired },
      persistCollapsed: null,
    };
  }
  return {
    next: { ...state, userCollapsed: desired, narrowOverride: null },
    persistCollapsed: desired,
  };
}

export function setSidebarExpandedForSearch(state: SidebarLayoutState): {
  next: SidebarLayoutState;
  persistCollapsed: boolean | null;
} {
  if (state.isNarrow) {
    return {
      next: { ...state, narrowOverride: false },
      persistCollapsed: null,
    };
  }
  return {
    next: { ...state, userCollapsed: false, narrowOverride: null },
    persistCollapsed: false,
  };
}

export function applyNarrowBoundary(
  state: SidebarLayoutState,
  nextIsNarrow: boolean,
): SidebarLayoutState {
  if (state.isNarrow === nextIsNarrow) return state;
  return {
    ...state,
    isNarrow: nextIsNarrow,
    narrowOverride: null,
  };
}
