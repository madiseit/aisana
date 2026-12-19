import { useEffect, useMemo, useRef, useState } from "react";
import { locale, t, type TranslationKey } from "@aisana/shared";
import PhIcon from "../ui/PhIcon";
import SearchField from "../ui/SearchField";
import { Group, SectionHeader } from "../ui/SettingsGroup";
import { VOICE_COMMAND_GROUPS, type CommandBadge, type CommandExample } from "./voiceCommandsData";
import { onShowVoiceCommands } from "./showVoiceCommands";

const BADGE_KEYS: Record<CommandBadge, TranslationKey> = {
  no_ai: "m29.cmd_badge_no_ai",
  ai: "m29.cmd_badge_ai",
  screen: "m29.cmd_badge_screen",
  confirm: "m29.cmd_badge_confirm",
};

export interface VoiceCommandsProps {
  initialQuery?: string;
}

/** T29.12b: Full searchable voice command reference with 11 collapsible groups (collapsed by default). */
export default function VoiceCommands({ initialQuery = "" }: VoiceCommandsProps = {}) {
  const [query, setQuery] = useState(initialQuery);
  const [openIds, setOpenIds] = useState<Record<string, boolean>>({});
  const isRu = locale() === "ru";
  const phraseOf = (ex: CommandExample) => (ex.key ? t(ex.key) : isRu ? ex.ru : ex.en);
  // T38.2: "what can you do" opens the window here: the list is brought into view.
  const top = useRef<HTMLDivElement>(null);
  useEffect(() => onShowVoiceCommands(() => top.current?.scrollIntoView({ behavior: "smooth", block: "start" })), []);

  const q = query.trim().toLowerCase();

  const filtered = useMemo(() => {
    return VOICE_COMMAND_GROUPS.map((g) => {
      const title = t(g.titleKey);
      const desc = t(g.descKey);
      const groupMatch = q === "" || title.toLowerCase().includes(q) || desc.toLowerCase().includes(q);
      const examples = g.examples.filter((ex) => {
        if (groupMatch || q === "") return true;
        const phrase = phraseOf(ex);
        return phrase.toLowerCase().includes(q) || ex.tool.toLowerCase().includes(q);
      });
      return { ...g, title, desc, examples };
    }).filter((g) => g.examples.length > 0);
  }, [q, isRu]);

  function toggle(id: string) {
    setOpenIds((cur) => ({ ...cur, [id]: !cur[id] }));
  }

  return (
    <div id="voice-commands" ref={top}>
      <SectionHeader title={t("m29.cmd_title")} />
      <p style={{ margin: "0 0 12px", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
        {t("m32.cmd_wake_hint")}
      </p>
      <div style={{ marginBottom: 12 }}>
        <SearchField
          value={query}
          onChange={setQuery}
          placeholder={t("m29.cmd_search")}
          ariaLabel={t("m29.cmd_search")}
          clearLabel={t("library.clear")}
        />
      </div>

      {filtered.length === 0 ? (
        <Group>
          <div style={{ padding: "14px 0", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
            {t("m29.cmd_empty")}
          </div>
        </Group>
      ) : (
        <Group>
          {filtered.map((g, idx) => {
            const isOpen = q !== "" || Boolean(openIds[g.id]);
            return (
              <div
                key={g.id}
                style={{
                  borderTop: idx > 0 ? "1px solid var(--border)" : undefined,
                }}
              >
                <button
                  type="button"
                  aria-expanded={isOpen}
                  onClick={() => toggle(g.id)}
                  style={{
                    width: "100%",
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: 10,
                    padding: "12px 0",
                    background: "transparent",
                    border: "none",
                    color: "var(--text)",
                    textAlign: "left",
                    cursor: "pointer",
                    fontSize: "var(--fs-base)",
                    fontWeight: 600,
                  }}
                >
                  <span style={{ display: "flex", alignItems: "center", gap: 8 }}>
                    <PhIcon name={isOpen ? "caret-down" : "caret-right"} size={16} color="var(--muted)" />
                    <span>{g.title}</span>
                  </span>
                  <span style={{ fontSize: "var(--fs-xs)", fontWeight: 500, color: "var(--muted)", fontVariantNumeric: "tabular-nums" }}>
                    {g.examples.length}
                  </span>
                </button>
                {isOpen && (
                  <div style={{ padding: "0 0 14px 24px", display: "flex", flexDirection: "column", gap: 8 }}>
                    <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>{g.desc}</div>
                    <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                      {g.examples.map((ex, i) => (
                        <div
                          key={`${g.id}-${ex.tool}-${i}`}
                          className="phrase-chip-row"
                        >
                          <span className="phrase-chip">{phraseOf(ex)}</span>
                          <span style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                            {ex.badges.map((b) => (
                              <span
                                key={b}
                                style={{
                                  fontSize: "11px",
                                  padding: "2px 7px",
                                  borderRadius: 999,
                                  border: "1px solid var(--border)",
                                  color: b === "confirm" ? "var(--danger, #ef4444)" : "var(--text-muted)",
                                  background: "var(--bg-surface)",
                                }}
                              >
                                {t(BADGE_KEYS[b])}
                              </span>
                            ))}
                          </span>
                        </div>
                      ))}
                    </div>
                  </div>
                )}
              </div>
            );
          })}
        </Group>
      )}
    </div>
  );
}
