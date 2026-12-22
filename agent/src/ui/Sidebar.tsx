import { useEffect, useRef, useState } from "react";
import { t, type FaceInfo, type TranslationKey } from "@aisana/shared";
import { RingFace } from "@aisana/ui";
import { call, onFace } from "../ipc";
import PhIcon from "./PhIcon";
import { revealAnchor, searchRegistry, targetForPage, type SearchEntry, type SearchTargetPage } from "./searchRegistry";

export interface SidebarGroupDef {
  id: string;
  titleKey: TranslationKey;
  items: {
    id: SearchTargetPage;
    titleKey: TranslationKey;
    shortTitleKey: TranslationKey;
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
        { id: "home", titleKey: "nav.talk", shortTitleKey: "nav.short.talk", icon: "chat-circle-dots" },
        { id: "assistant", titleKey: "nav.assistant", shortTitleKey: "nav.short.assistant", icon: "custom:assistant-cursor" },
        { id: "deck", titleKey: "nav.deck", shortTitleKey: "nav.short.deck", icon: "squares-four" },
        { id: "reminders", titleKey: "nav.tasks", shortTitleKey: "nav.short.tasks", icon: "check-square" },
        { id: "settings", titleKey: "nav.settings", shortTitleKey: "nav.short.settings", icon: "gear-six", dot: updateAvailable },
      ],
    },
  ];
}

export interface SidebarProps {
  activePage: SearchTargetPage;
  onNavigate: (target: { tab: "talk" | "assistant" | "deck" | "tasks" | "settings"; sub?: string; filter?: string; modal?: string }) => void;
  updateAvailable?: boolean;
  windowTheme?: "light" | "dark";
}

export default function Sidebar({ activePage, onNavigate, updateAvailable, windowTheme }: SidebarProps) {
  const [collapsed, setCollapsed] = useState<boolean>(() => {
    try {
      return localStorage.getItem("decka.sidebar.v1") === "collapsed";
    } catch {
      return false;
    }
  });

  const [query, setQuery] = useState("");
  const [face, setFace] = useState<FaceInfo | null>(null);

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

  // Auto-collapse when window < 1100 px (DESIGN.md 4.14)
  useEffect(() => {
    const mql = window.matchMedia("(max-width: 1099px)");
    const onChange = (e: MediaQueryListEvent | MediaQueryList) => {
      if (e.matches) {
        setCollapsed(true);
      }
    };
    mql.addEventListener("change", onChange);
    if (mql.matches) setCollapsed(true);
    return () => mql.removeEventListener("change", onChange);
  }, []);

  const toggleCollapsed = () => {
    const next = !collapsed;
    setCollapsed(next);
    try {
      localStorage.setItem("decka.sidebar.v1", next ? "collapsed" : "expanded");
    } catch {}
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
      // The page is mounted (and may load its data) after the click: look for the element for up to 2 s.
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

  // Close search dropdown on click outside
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

  return (
    <aside className={`sidebar ${collapsed ? "collapsed" : ""}`}>
      {/* Brand header (DESIGN §10.2) */}
      <div className="sidebar-header">
        <button
          type="button"
          className="sidebar-brand-btn"
          title={t("home.cta.talk")}
          aria-label={t("home.cta.talk")}
          // DESIGN §10.2: a click on the ring is the same as Ctrl+Alt+Space.
          onClick={() => call("voice_listen").catch(() => {})}
        >
          <RingFace
            state={face?.state ?? "idle"}
            variant="mini"
            theme={windowTheme ?? (typeof document !== "undefined" && document.documentElement.dataset.windowTheme === "light" ? "light" : "dark")}
            size={28}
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
            aria-label={t("sidebar.search")}
            title={t("sidebar.search")}
            onClick={() => {
              setCollapsed(false);
              setTimeout(() => inputRef.current?.focus(), 150);
            }}
          >
            <PhIcon name="magnifying-glass" size={16} />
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
              placeholder={t("sidebar.search")}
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
                    title={collapsed ? label : undefined}
                    aria-current={isActive ? "page" : undefined}
                    onClick={() => onNavigate(targetForPage(item.id))}
                  >
                    <PhIcon name={item.icon} size={18} />
                    <span className="sidebar-item-label">{collapsed ? t(item.shortTitleKey) : label}</span>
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
          title={collapsed ? t("sidebar.expand") : t("sidebar.collapse")}
          aria-label={collapsed ? t("sidebar.expand") : t("sidebar.collapse")}
          aria-expanded={!collapsed}
          onClick={toggleCollapsed}
        >
          <PhIcon name={collapsed ? "caret-right" : "sidebar-simple"} size={18} />
          <span>{collapsed ? t("sidebar.expand") : t("sidebar.collapse")}</span>
        </button>
      </div>
    </aside>
  );
}
