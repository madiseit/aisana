import { useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { t, type FaceInfo, type TranslationKey } from "@aisana/shared";
import { RingFace } from "@aisana/ui";
import { call, onFace } from "../ipc";
import PhIcon from "./PhIcon";
import { revealAnchor, searchRegistry, targetForPage, type SearchEntry, type SearchTargetPage } from "./searchRegistry";
import {
  applyNarrowBoundary,
  createInitialSidebarState,
  isSidebarCollapsed,
  setSidebarExpandedForSearch,
  SIDEBAR_AUTO_COLLAPSE_QUERY,
  SIDEBAR_STORAGE_KEY,
  toggleSidebarLayout,
  type SidebarLayoutState,
} from "./sidebarState";

export interface SidebarGroupDef {
  id: string;
  titleKey: TranslationKey;
  items: {
    id: SearchTargetPage;
    titleKey: TranslationKey;
    icon: string;
    dot?: boolean;
  }[];
}

const MAIN_PAGES = new Set<SearchTargetPage>(["home", "assistant", "deck", "reminders", "settings"]);

const PAGE_TITLE_KEY: Record<SearchTargetPage, TranslationKey> = {
  home: "nav.talk",
  assistant: "nav.assistant",
  voice: "settings.tab_voice",
  commands: "talk.what_i_can_do",
  screen_help: "talk.screen_help",
  notes: "tasks.filter_notes",
  reminders: "tasks.filter_reminders",
  deck: "nav.deck",
  look: "deck.tab_look",
  phone: "deck.tab_phone",
  integrations: "settings.tab_links",
  actions: "deck.tab_actions",
  settings: "nav.settings",
  about: "settings.tab_about",
};

/** Localized menu name of a page, for the badge of a search result. */
function pageTitle(page: SearchTargetPage): string {
  return t(PAGE_TITLE_KEY[page]);
}

export function sidebarGroups(updateAvailable?: boolean): SidebarGroupDef[] {
  return [
    {
      id: "main",
      titleKey: "sidebar.group.assistant",
      items: [
        { id: "home", titleKey: "nav.talk", icon: "chat-circle-dots" },
        { id: "assistant", titleKey: "nav.assistant", icon: "custom:assistant-cursor" },
        { id: "deck", titleKey: "nav.deck", icon: "squares-four" },
        { id: "reminders", titleKey: "nav.tasks", icon: "check-square" },
        { id: "settings", titleKey: "nav.settings", icon: "gear-six", dot: updateAvailable },
      ],
    },
  ];
}

interface TooltipState {
  id: string;
  label: string;
  top: number;
  left?: number;
  right?: number;
}

export interface SidebarProps {
  activePage: SearchTargetPage;
  onNavigate: (target: { tab: "talk" | "assistant" | "deck" | "tasks" | "settings"; sub?: string; filter?: string; modal?: string }) => void;
  updateAvailable?: boolean;
  windowTheme?: "light" | "dark";
}

function getStorageSafe(): Storage | null {
  try {
    return typeof localStorage !== "undefined" ? localStorage : null;
  } catch {
    return null;
  }
}

function queryIsNarrow(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
  return window.matchMedia(SIDEBAR_AUTO_COLLAPSE_QUERY).matches;
}

export default function Sidebar({ activePage, onNavigate, updateAvailable, windowTheme }: SidebarProps) {
  const [layout, setLayout] = useState<SidebarLayoutState>(() =>
    createInitialSidebarState(queryIsNarrow(), getStorageSafe()),
  );
  const collapsed = isSidebarCollapsed(layout);

  const [query, setQuery] = useState("");
  const [face, setFace] = useState<FaceInfo | null>(null);
  const [tooltip, setTooltip] = useState<TooltipState | null>(null);
  const hoverTimerRef = useRef<number | null>(null);
  const tooltipId = useId();

  useEffect(() => {
    call("face_get").then(setFace, () => {});
    let live = true;
    let off: (() => void) | undefined;
    void onFace((next) => {
      if (live) setFace(next);
    }).then((fn) => {
      if (live) off = fn;
      else fn();
    }, () => {});
    return () => {
      live = false;
      off?.();
    };
  }, []);

  const [results, setResults] = useState<SearchEntry[]>([]);
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [showDropdown, setShowDropdown] = useState(false);
  const searchWrapRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  // Auto-collapse below 960 px without mutating saved user preference (DESIGN §14.18).
  useEffect(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return;
    const mql = window.matchMedia(SIDEBAR_AUTO_COLLAPSE_QUERY);
    const onChange = (e: MediaQueryListEvent) => {
      setLayout((prev) => applyNarrowBoundary(prev, e.matches));
    };
    mql.addEventListener("change", onChange);
    return () => mql.removeEventListener("change", onChange);
  }, []);

  const clearTooltipTimer = () => {
    if (hoverTimerRef.current !== null) {
      window.clearTimeout(hoverTimerRef.current);
      hoverTimerRef.current = null;
    }
  };

  const hideTooltip = () => {
    clearTooltipTimer();
    setTooltip(null);
  };

  useEffect(() => {
    if (!collapsed) hideTooltip();
  }, [collapsed]);

  useEffect(() => () => clearTooltipTimer(), []);

  useEffect(() => {
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") hideTooltip();
    };
    window.addEventListener("keydown", onEsc);
    return () => window.removeEventListener("keydown", onEsc);
  }, []);

  const showTooltipFor = (el: HTMLElement, id: string, label: string, immediate: boolean) => {
    if (!collapsed) return;
    clearTooltipTimer();
    const open = () => {
      const rect = el.getBoundingClientRect();
      const sidebarRect = el.closest(".sidebar")?.getBoundingClientRect() ?? rect;
      const isRtl =
        typeof document !== "undefined" &&
        (document.documentElement.dir === "rtl" || getComputedStyle(el).direction === "rtl");
      const top = rect.top + rect.height / 2;
      if (isRtl) {
        setTooltip({ id, label, top, right: Math.max(8, window.innerWidth - sidebarRect.left + 8) });
      } else {
        setTooltip({ id, label, top, left: Math.max(8, sidebarRect.right + 8) });
      }
    };
    if (immediate) open();
    else hoverTimerRef.current = window.setTimeout(open, 300);
  };

  const persistChoice = (val: boolean | null) => {
    if (val === null) return;
    try {
      localStorage.setItem(SIDEBAR_STORAGE_KEY, val ? "collapsed" : "expanded");
    } catch {}
  };

  const toggleCollapsed = () => {
    hideTooltip();
    const { next, persistCollapsed } = toggleSidebarLayout(layout);
    setLayout(next);
    persistChoice(persistCollapsed);
  };

  const expandForSearch = () => {
    hideTooltip();
    const { next, persistCollapsed } = setSidebarExpandedForSearch(layout);
    setLayout(next);
    persistChoice(persistCollapsed);
    setTimeout(() => inputRef.current?.focus(), 190);
  };

  const onSearchChange = (val: string) => {
    setQuery(val);
    if (val.trim()) {
      const res = searchRegistry(val);
      setResults(res);
      setSelectedIndex(0);
      setShowDropdown(true);
    } else {
      setResults([]);
      setShowDropdown(false);
    }
  };

  const handleSelectResult = (entry: SearchEntry) => {
    setShowDropdown(false);
    setQuery("");
    onNavigate(targetForPage(entry.page));

    if (entry.anchor) {
      let tries = 0;
      const look = () => {
        if (!revealAnchor(entry) && ++tries < 20) setTimeout(look, 100);
      };
      setTimeout(look, 100);
    }
  };

  const onKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Escape") {
      setShowDropdown(false);
      setQuery("");
      return;
    }

    if (!showDropdown || results.length === 0) return;

    if (e.key === "ArrowDown") {
      e.preventDefault();
      setSelectedIndex((prev) => Math.min(prev + 1, results.length - 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSelectedIndex((prev) => Math.max(prev - 1, 0));
    } else if (e.key === "Enter") {
      e.preventDefault();
      const selected = results[selectedIndex] ?? results[0];
      if (selected) handleSelectResult(selected);
    }
  };

  useEffect(() => {
    const onPointerDown = (e: PointerEvent) => {
      if (searchWrapRef.current && !searchWrapRef.current.contains(e.target as Node)) {
        setShowDropdown(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setShowDropdown(false);
    };
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  const groups = sidebarGroups(updateAvailable);
  const iconSize = collapsed ? 24 : 18;
  const searchLabel = t("sidebar.search");
  const toggleLabel = collapsed ? t("sidebar.expand") : t("sidebar.collapse");

  return (
    <aside className={`sidebar ${collapsed ? "collapsed" : ""}`}>
      {/* Brand header (DESIGN §10.2 / §14.18) */}
      <div className="sidebar-header">
        <button
          type="button"
          className="sidebar-brand-btn"
          aria-label={t("home.cta.talk")}
          aria-describedby={tooltip?.id === "brand" ? tooltipId : undefined}
          onMouseEnter={(e) => showTooltipFor(e.currentTarget, "brand", t("home.cta.talk"), false)}
          onMouseLeave={hideTooltip}
          onFocus={(e) => showTooltipFor(e.currentTarget, "brand", t("home.cta.talk"), true)}
          onBlur={hideTooltip}
          onClick={() => call("voice_listen").catch(() => {})}
        >
          <RingFace
            state={face?.state ?? "idle"}
            variant="mini"
            theme={windowTheme ?? (typeof document !== "undefined" && document.documentElement.dataset.windowTheme === "light" ? "light" : "dark")}
            size={collapsed ? 32 : 28}
            progress={face?.progress}
            level={face?.level}
          />
          <div className="sidebar-brand-info">
            <span className="sidebar-brand-name">{t("sidebar.group.assistant")}</span>
          </div>
        </button>
      </div>

      {/* Search box */}
      <div className="sidebar-search-wrap" ref={searchWrapRef}>
        {collapsed ? (
          <button
            type="button"
            className="sidebar-search-btn-collapsed"
            aria-label={searchLabel}
            aria-describedby={tooltip?.id === "search" ? tooltipId : undefined}
            onMouseEnter={(e) => showTooltipFor(e.currentTarget, "search", searchLabel, false)}
            onMouseLeave={hideTooltip}
            onFocus={(e) => showTooltipFor(e.currentTarget, "search", searchLabel, true)}
            onBlur={hideTooltip}
            onClick={expandForSearch}
          >
            <PhIcon name="magnifying-glass" size={24} />
          </button>
        ) : (
          <div className="sidebar-search-box">
            <span className="sidebar-search-icon" aria-hidden="true">
              <PhIcon name="magnifying-glass" size={16} />
            </span>
            <input
              ref={inputRef}
              type="text"
              className="sidebar-search-input"
              placeholder={searchLabel}
              aria-label={searchLabel}
              value={query}
              onChange={(e) => onSearchChange(e.target.value)}
              onKeyDown={onKeyDown}
              onFocus={() => {
                if (query.trim()) setShowDropdown(true);
              }}
            />
            {query && (
              <button
                type="button"
                className="sidebar-search-clear"
                aria-label={t("item.clear")}
                onClick={() => onSearchChange("")}
              >
                <PhIcon name="x" size={14} />
              </button>
            )}
          </div>
        )}

        {/* Dropdown results */}
        {!collapsed && showDropdown && (
          <ul className="sidebar-search-results" role="listbox">
            {results.length > 0 ? (
              results.map((r, i) => (
                <li
                  key={r.id}
                  role="option"
                  aria-selected={i === selectedIndex}
                  className={`sidebar-search-item ${i === selectedIndex ? "selected" : ""}`}
                  onClick={() => handleSelectResult(r)}
                  onMouseEnter={() => setSelectedIndex(i)}
                >
                  <span className="sidebar-search-item-title">
                    {r.page === "assistant" && (
                      <PhIcon name="custom:assistant-cursor" size={16} style={{ marginInlineEnd: 8, verticalAlign: "text-bottom" }} />
                    )}
                    {t(r.titleKey)}
                  </span>
                  <span className="sidebar-search-item-badge">{pageTitle(r.page)}</span>
                </li>
              ))
            ) : (
              <li className="sidebar-search-empty">{t("sidebar.nothing_found")}</li>
            )}
          </ul>
        )}
      </div>

      {/* Groups & Items */}
      <nav className="sidebar-groups" aria-label={t("more.settings")}>
        {groups.map((g) => (
          <div key={g.id} className="sidebar-group">
            <div className="sidebar-items">
              {g.items.map((item) => {
                const isActive = item.id === activePage;
                const isMain = MAIN_PAGES.has(item.id);
                const label = t(item.titleKey);
                return (
                  <button
                    key={item.id}
                    type="button"
                    className={`sidebar-item${isMain ? " is-main" : ""}${isActive ? " active" : ""}`}
                    aria-label={collapsed ? label : undefined}
                    aria-describedby={tooltip?.id === item.id ? tooltipId : undefined}
                    aria-current={isActive ? "page" : undefined}
                    onMouseEnter={(e) => showTooltipFor(e.currentTarget, item.id, label, false)}
                    onMouseLeave={hideTooltip}
                    onFocus={(e) => showTooltipFor(e.currentTarget, item.id, label, true)}
                    onBlur={hideTooltip}
                    onClick={() => {
                      hideTooltip();
                      onNavigate(targetForPage(item.id));
                    }}
                  >
                    <PhIcon name={item.icon} size={iconSize} />
                    <span className="sidebar-item-label">{label}</span>
                    {item.dot && <span className="sidebar-item-dot" aria-hidden="true" />}
                  </button>
                );
              })}
            </div>
          </div>
        ))}
      </nav>

      {/* Collapse button at bottom */}
      <div className="sidebar-footer">
        <button
          type="button"
          className="sidebar-collapse-btn"
          aria-label={toggleLabel}
          aria-describedby={tooltip?.id === "toggle" ? tooltipId : undefined}
          aria-expanded={!collapsed}
          onMouseEnter={(e) => showTooltipFor(e.currentTarget, "toggle", toggleLabel, false)}
          onMouseLeave={hideTooltip}
          onFocus={(e) => showTooltipFor(e.currentTarget, "toggle", toggleLabel, true)}
          onBlur={hideTooltip}
          onClick={toggleCollapsed}
        >
          <PhIcon name={collapsed ? "caret-right" : "sidebar-simple"} size={iconSize} />
          <span>{toggleLabel}</span>
        </button>
      </div>

      {/* Portal tooltip: never clipped by sidebar overflow, mirrors to the left in RTL */}
      {collapsed &&
        tooltip &&
        typeof document !== "undefined" &&
        createPortal(
          <div
            id={tooltipId}
            role="tooltip"
            className="sidebar-tooltip"
            style={{
              top: tooltip.top,
              ...(tooltip.left !== undefined ? { left: tooltip.left } : {}),
              ...(tooltip.right !== undefined ? { right: tooltip.right } : {}),
            }}
          >
            {tooltip.label}
          </div>,
          document.body,
        )}
    </aside>
  );
}
