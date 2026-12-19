import { useEffect, useState } from "react";
import { sizeNumber, t } from "@aisana/shared";
import Banner from "../ui/Banner";
import Button from "../ui/Button";
import Modal from "../ui/Modal";
import SearchField from "../ui/SearchField";
import { Group, Row, SectionHeader } from "../ui/SettingsGroup";
import Switch from "../ui/Switch";
import {
  clearPhrasesJournal,
  fetchPhrasesInfo,
  fetchUnheardPhrases,
  openPhrasesDir,
  searchVoiceCommands,
  teachUnheardPhrase,
  type PhrasesInfo,
  type UnheardPhrase,
  type VoiceCommandChoice,
} from "./voicePhrasesIpc";

export interface UnheardBlockProps {
  keepPhrases: boolean;
  busy?: boolean;
  onKeepPhrasesChange: (enabled: boolean) => void;
  initialPhrases?: UnheardPhrase[];
  initialCommands?: VoiceCommandChoice[];
  initialPhrasesInfo?: PhrasesInfo;
  hideHeader?: boolean;
}

/** T51.2: "Didn't catch that — teach" list + local phrase journal toggle, folder and clear controls. */
export default function UnheardBlock({
  keepPhrases,
  busy = false,
  onKeepPhrasesChange,
  initialPhrases,
  initialCommands,
  initialPhrasesInfo,
  hideHeader = false,
}: UnheardBlockProps) {
  const [phrases, setPhrases] = useState<UnheardPhrase[]>(initialPhrases ?? []);
  const [info, setInfo] = useState<PhrasesInfo | null>(initialPhrasesInfo ?? null);
  const [error, setError] = useState<string | null>(null);
  const [pickingFor, setPickingFor] = useState<UnheardPhrase | null>(null);
  const [query, setQuery] = useState("");
  const [commands, setCommands] = useState<VoiceCommandChoice[]>(initialCommands ?? []);
  const [teaching, setTeaching] = useState(false);

  async function refresh() {
    const [nextPhrases, nextInfo] = await Promise.all([fetchUnheardPhrases(), fetchPhrasesInfo()]);
    setPhrases(nextPhrases);
    setInfo(nextInfo);
  }

  useEffect(() => {
    if (initialPhrases !== undefined && initialPhrasesInfo !== undefined) return;
    let active = true;
    Promise.all([
      initialPhrases !== undefined ? Promise.resolve(initialPhrases) : fetchUnheardPhrases(),
      initialPhrasesInfo !== undefined ? Promise.resolve(initialPhrasesInfo) : fetchPhrasesInfo(),
    ]).then(
      ([nextPhrases, nextInfo]) => {
        if (!active) return;
        setPhrases(nextPhrases);
        setInfo(nextInfo);
      },
      (e) => {
        if (active) setError(String(e));
      },
    );
    return () => {
      active = false;
    };
  }, [initialPhrases, initialPhrasesInfo]);

  useEffect(() => {
    if (!pickingFor) return;
    if (initialCommands !== undefined) {
      const q = query.trim().toLowerCase();
      setCommands(
        q ? initialCommands.filter((c) => c.text.toLowerCase().includes(q) || c.group.toLowerCase().includes(q)) : initialCommands,
      );
      return;
    }
    let active = true;
    searchVoiceCommands({ query: query.trim() || undefined }).then(
      (list) => {
        if (active) setCommands(list);
      },
      (e) => {
        if (active) setError(String(e));
      },
    );
    return () => {
      active = false;
    };
  }, [pickingFor, query, initialCommands]);

  async function handleTeach(meant: string) {
    if (!pickingFor) return;
    setTeaching(true);
    setError(null);
    try {
      await teachUnheardPhrase({ at: pickingFor.at, meant });
      setPickingFor(null);
      setQuery("");
      if (initialPhrases === undefined) await refresh();
    } catch (e) {
      setError(String(e));
    } finally {
      setTeaching(false);
    }
  }

  async function handleOpen() {
    setError(null);
    try {
      await openPhrasesDir();
    } catch (e) {
      setError(String(e));
    }
  }

  async function handleClear() {
    setError(null);
    try {
      await clearPhrasesJournal();
      setPhrases([]);
      setInfo((cur) => (cur ? { ...cur, files: 0, bytes: 0 } : { on: keepPhrases, files: 0, bytes: 0 }));
    } catch (e) {
      setError(String(e));
    }
  }

  const usageText =
    info && info.files > 0
      ? t("voice.phrases_usage", { files: info.files, mb: sizeNumber(info.bytes / (1024 * 1024), 1) })
      : null;

  return (
    <div id="section-voice-unheard" style={{ scrollMarginTop: 72 }}>
      {!hideHeader && <SectionHeader title={t("voice.unheard_title")} />}
      {error && (
        <div style={{ marginBottom: 12 }}>
          <Banner kind="error">{error}</Banner>
        </div>
      )}
      <Group>
        {phrases.length === 0 ? (
          <div className="settings-row">
            <span className="settings-row-desc">{t("voice.unheard_empty")}</span>
          </div>
        ) : (
          phrases.slice(0, 10).map((item) => (
            <Row key={`${item.at}-${item.heard}`} title={item.heard} description={item.lang.toUpperCase()}>
              <Button
                disabled={teaching}
                onClick={() => {
                  setError(null);
                  setQuery("");
                  setPickingFor(item);
                }}
              >
                {t("voice.unheard_teach")}
              </Button>
            </Row>
          ))
        )}

        <Row
          id="section-voice-phrases"
          title={t("voice.keep_phrases_title")}
          description={usageText ? `${t("voice.keep_phrases_desc")} (${usageText})` : t("voice.keep_phrases_desc")}
        >
          <Switch checked={keepPhrases} disabled={busy} onChange={onKeepPhrasesChange} />
        </Row>

        <div className="settings-row">
          <span />
          <div style={{ display: "flex", gap: 8 }}>
            <Button onClick={() => void handleOpen()}>{t("voice.phrases_open")}</Button>
            <Button variant="danger" onClick={() => void handleClear()}>
              {t("voice.phrases_clear")}
            </Button>
          </div>
        </div>
      </Group>

      {pickingFor && (
        <Modal
          title={t("voice.unheard_pick_title")}
          onClose={() => {
            if (!teaching) setPickingFor(null);
          }}
        >
          <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>«{pickingFor.heard}»</div>
            <SearchField
              value={query}
              onChange={setQuery}
              placeholder={t("voice.unheard_pick_search")}
              ariaLabel={t("voice.unheard_pick_search")}
              clearLabel={t("library.clear")}
            />
            <div style={{ maxHeight: 280, overflowY: "auto", display: "flex", flexDirection: "column", gap: 6 }}>
              {commands.map((cmd, idx) => (
                <button
                  key={`${cmd.group}-${cmd.text}-${idx}`}
                  type="button"
                  disabled={teaching}
                  onClick={() => void handleTeach(cmd.text)}
                  style={{
                    display: "flex",
                    justifyContent: "space-between",
                    alignItems: "center",
                    gap: 8,
                    padding: "8px 10px",
                    borderRadius: 8,
                    border: "1px solid var(--border)",
                    background: "var(--surface)",
                    color: "var(--text)",
                    textAlign: "left",
                    cursor: "pointer",
                  }}
                >
                  <span>{cmd.text}</span>
                  <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>{cmd.group}</span>
                </button>
              ))}
            </div>
          </div>
        </Modal>
      )}
    </div>
  );
}
