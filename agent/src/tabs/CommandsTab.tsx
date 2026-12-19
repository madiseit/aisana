import { Fragment, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { locale, t } from "@aisana/shared";
import PhIcon from "../ui/PhIcon";
import SearchField from "../ui/SearchField";
import { PageHeader } from "../ui/SettingsGroup";
import { VOICE_HELP_CATEGORIES, VOICE_HELP_TABLES } from "./VoiceHelp";
import {
  buildCommandGroups,
  filterCommandGroups,
  sliceGroupCommands,
  splitHighlight,
  type CommandEntry,
} from "./commandsModel";
import { searchVoiceCommands } from "./voicePhrasesIpc";

function HighlightText({ text, query }: { text: string; query: string }) {
  const parts: ReactNode[] = splitHighlight(text, query).map((part, i) =>
    part.match ? (
      <mark key={i} className="commands-match">
        {part.text}
      </mark>
    ) : (
      <Fragment key={i}>{part.text}</Fragment>
    ),
  );
  return <>{parts}</>;
}

function CommandRow({
  cmd,
  expanded,
  query,
  onToggle,
}: {
  cmd: CommandEntry;
  expanded: boolean;
  query: string;
  onToggle: (id: string) => void;
}) {
  const moreCount = cmd.variants.length - 1;
  const expandable = moreCount > 0;
  const pathHint = cmd.isInstant ? t("commands.instant_hint") : t("commands.ai_hint");

  const content = (
    <>
      <span className="commands-primary">
        <HighlightText text={cmd.primary} query={query} />
      </span>
      <span className="commands-meta">
        {moreCount > 0 && (
          <span className="commands-more">{t("commands.more_variants", { count: moreCount })}</span>
        )}
        <span className="commands-path" title={pathHint} aria-label={pathHint}>
          <PhIcon name={cmd.isInstant ? "lightning" : "sparkle"} size={14} />
        </span>
      </span>
    </>
  );

  return (
    <li className={`commands-item${expanded ? " is-expanded" : ""}`}>
      {expandable ? (
        <button
          type="button"
          className="commands-row"
          aria-expanded={expanded}
          onClick={() => onToggle(cmd.id)}
        >
          {content}
        </button>
      ) : (
        <div className="commands-row is-single">{content}</div>
      )}
      {expanded && (
        <div className="commands-variants">
          {cmd.variants.map((variant, i) => (
            <Fragment key={variant}>
              {i > 0 && " · "}
              <HighlightText text={variant} query={query} />
            </Fragment>
          ))}
        </div>
      )}
    </li>
  );
}

/** DESIGN §10.5: compact full-screen voice command directory ("Commands"). */
export default function CommandsTab({ initialPaths }: { initialPaths?: Record<string, "fast" | "ai"> }) {
  const [query, setQuery] = useState("");
  const [selectedGroup, setSelectedGroup] = useState<string>("all");
  const [expandedId, setExpandedId] = useState<string | null>(null);
  const [expandedGroups, setExpandedGroups] = useState<Record<string, boolean>>({});
  const toolbarRef = useRef<HTMLDivElement>(null);
  const [scrolled, setScrolled] = useState(false);

  useEffect(() => {
    const el = toolbarRef.current;
    const scroller = el?.closest(".content");
    const onScroll = () => {
      const y = Math.max(window.scrollY, scroller ? scroller.scrollTop : 0);
      setScrolled(y > 4);
    };
    onScroll();
    window.addEventListener("scroll", onScroll, { passive: true });
    scroller?.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      window.removeEventListener("scroll", onScroll);
      scroller?.removeEventListener("scroll", onScroll);
    };
  }, []);
  // The badge of a command is what the PC says about its tool (`voice_commands.path`).
  const [paths, setPaths] = useState<Record<string, "fast" | "ai">>(initialPaths ?? {});

  useEffect(() => {
    if (initialPaths !== undefined) return;
    searchVoiceCommands({}).then(
      (list) => setPaths(Object.fromEntries(list.map((c) => [c.group, c.path]))),
      () => {},
    );
  }, [initialPaths]);

  const currentLang = locale();
  const table = VOICE_HELP_TABLES[currentLang] ?? VOICE_HELP_TABLES.en!;

  const allGroups = useMemo(
    () => buildCommandGroups(table, VOICE_HELP_CATEGORIES, paths, t),
    [table, paths],
  );

  const visibleGroups = useMemo(
    () => filterCommandGroups(allGroups, selectedGroup, query),
    [allGroups, selectedGroup, query],
  );

  const isSearching = query.trim().length > 0;
  const toggleRow = (id: string) => setExpandedId((prev) => (prev === id ? null : id));
  const toggleGroup = (id: string) =>
    setExpandedGroups((prev) => ({ ...prev, [id]: !prev[id] }));

  return (
    <div className="commands-page">
      <PageHeader
        icon="chat-circle-text"
        title={t("sidebar.item.commands")}
        subtitle={t("voice.what_i_can_do")}
      />

      <div ref={toolbarRef} className={`commands-toolbar${scrolled ? " is-scrolled" : ""}`}>
        <div className="commands-search-wrap">
          <SearchField value={query} onChange={setQuery} placeholder={t("commands.search")} />
        </div>
        <div className="commands-chips" role="tablist" aria-label={t("sidebar.item.commands")}>
          <button
            type="button"
            role="tab"
            aria-selected={selectedGroup === "all"}
            className={`commands-chip${selectedGroup === "all" ? " is-active" : ""}`}
            onClick={() => setSelectedGroup("all")}
          >
            {t("commands.all_groups")}
          </button>
          {allGroups.map((g) => (
            <button
              key={g.id}
              type="button"
              role="tab"
              aria-selected={selectedGroup === g.id}
              className={`commands-chip${selectedGroup === g.id ? " is-active" : ""}`}
              onClick={() => setSelectedGroup(g.id)}
            >
              {g.title}
            </button>
          ))}
        </div>
      </div>

      {visibleGroups.length === 0 ? (
        <p className="muted commands-empty">{t("sidebar.nothing_found")}</p>
      ) : (
        <div className="commands-groups">
          {visibleGroups.map((g) => {
            const view = sliceGroupCommands(g.commands, {
              selectedGroupId: selectedGroup,
              query,
              isGroupExpanded: !!expandedGroups[g.id],
            });
            return (
              <section key={g.id} className="commands-group">
                <header className="commands-group-head">
                  <h3 className="commands-group-title">{g.title}</h3>
                  <span className="commands-group-count">{g.commands.length}</span>
                </header>
                <ul className="commands-list">
                  {view.commands.map((cmd) => (
                    <CommandRow
                      key={cmd.id}
                      cmd={cmd}
                      expanded={isSearching || expandedId === cmd.id}
                      query={query}
                      onToggle={toggleRow}
                    />
                  ))}
                  {view.canToggle && (
                    <li className="commands-item commands-item-toggle">
                      <button
                        type="button"
                        className="commands-group-toggle"
                        aria-expanded={view.isExpanded}
                        onClick={() => toggleGroup(g.id)}
                      >
                        {view.isExpanded
                          ? t("commands.collapse")
                          : t("commands.more_commands", { count: view.hiddenCount })}
                      </button>
                    </li>
                  )}
                </ul>
              </section>
            );
          })}
        </div>
      )}
    </div>
  );
}
