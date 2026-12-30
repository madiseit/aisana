import { useEffect, useMemo, useState } from "react";
import { getLanguage, LANGUAGE_NAMES, t, type Language } from "@aisana/shared";
import { invoke } from "@tauri-apps/api/core";
import Banner from "../ui/Banner";
import Button from "../ui/Button";
import Disclosure from "../ui/Disclosure";
import PhIcon from "../ui/PhIcon";
import Select from "../ui/Select";
import { Group, Row, SectionHeader } from "../ui/SettingsGroup";

/** The speed of speech in percent of the normal one, as the PC keeps it (`voice_set`). */
export const MIN_SPEECH_PERCENT = 80;
export const MAX_SPEECH_PERCENT = 130;
export const DEFAULT_SPEECH_PERCENT = 105;
const STEP = 5;
const ESPEAK_SOURCE_URL = "https://github.com/espeak-ng/espeak-ng";
const TIMBRES = ["F1", "F2", "F3", "F4", "F5"];

export type ReplyVoiceEngine = "aisana" | "piper" | "windows";

export interface ReplyVoiceEntry {
  id: string;
  lang: string;
  name: string;
  sizeMb: number;
  installed: boolean;
}

/** A voice that is downloaded as a whole (T68.2): Aisana, Heart. */
export interface ReplyVoicePack {
  installed: boolean;
  sizeMb: number;
  license: string;
  langs: string[];
}

export interface ReplyVoiceState {
  engine: ReplyVoiceEngine;
  /** Voices from the PC manifest via IPC (never hardcoded in the UI). */
  voices: ReplyVoiceEntry[];
  selectedByLang: Record<string, string>;
  espeakInstalled: boolean;
  downloadingId?: string | null;
  downloadPct?: number | null;
  timbre: string;
  englishVoice: "aisana" | "heart";
  aisana: ReplyVoicePack;
  heart: ReplyVoicePack;
}

export interface ReplyVoiceBlockProps {
  percent: number;
  onChange: (percent: number) => void;
  /** "Answer aloud" is on: a missing Piper voice of the interface language is then offered. */
  speak?: boolean;
  /** Deterministic state for unit tests and visual previews. */
  initialState?: ReplyVoiceState;
  hideHeader?: boolean;
  /** Told what the block shows, so that the row that names the voice can follow. */
  onState?: (state: ReplyVoiceState) => void;
}

const NO_PACK: ReplyVoicePack = { installed: false, sizeMb: 0, license: "", langs: [] };

const EMPTY_STATE: ReplyVoiceState = {
  engine: "windows",
  voices: [],
  selectedByLang: {},
  espeakInstalled: false,
  timbre: "F5",
  englishVoice: "aisana",
  aisana: NO_PACK,
  heart: NO_PACK,
};

/** The rows of the list: who answers. */
type Choice = "aisana" | "heart" | "windows" | "piper";

function choiceOf(state: ReplyVoiceState): Choice {
  if (state.engine !== "aisana") return state.engine;
  return state.englishVoice === "heart" ? "heart" : "aisana";
}

/** What "Listen" reads for a timbre: the language of the interface when the voice has it, English otherwise. */
export function previewId(timbre: string, pack: ReplyVoicePack, lang: string): string {
  if (lang === "kk") return "aisana-kk";
  return `aisana:${pack.langs.includes(lang) ? lang : "en"}:${timbre}`;
}

function VoiceRow({ choice, current, title, description, onPick, children }: { choice: Choice; current: Choice; title: string; description: React.ReactNode; onPick: (choice: Choice) => void; children?: React.ReactNode }) {
  const checked = choice === current;
  return (
    <Row
      id={`section-reply-${choice}`}
      title={
        <button type="button" role="radio" aria-checked={checked} className={`radio-pill${checked ? " checked" : ""}`} onClick={() => !checked && onPick(choice)}>
          <span className="radio-dot" aria-hidden="true" />
          <span>{title}</span>
        </button>
      }
      description={description}
    >
      {children}
    </Row>
  );
}

/** T68.2: who answers aloud (Aisana, Heart for English, Windows, the Piper voices of before) and how fast. */
export default function ReplyVoiceBlock({ percent, onChange, speak, initialState, hideHeader = false, onState }: ReplyVoiceBlockProps) {
  // The slider moves at once; the PC is told when it is let go.
  const [shown, setShown] = useState(percent);
  useEffect(() => setShown(percent), [percent]);
  const saveSpeed = () => {
    if (shown !== percent) onChange(shown);
  };

  const [state, setState] = useState<ReplyVoiceState>(initialState ?? EMPTY_STATE);
  // T78.19: the row above names the voice and plays its sample: it follows a change made here.
  useEffect(() => {
    if (state !== EMPTY_STATE && state.voices.length > 0) onState?.(state);
  }, [state, onState]);
  const [activeLang, setActiveLang] = useState<string>(() => {
    const mine = getLanguage();
    return initialState && !initialState.voices.some((v) => v.lang === mine) ? (initialState.voices[0]?.lang ?? mine) : mine;
  });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [othersOpen, setOthersOpen] = useState(false);
  const [offerClosed, setOfferClosed] = useState(false);

  useEffect(() => {
    if (initialState) {
      setState(initialState);
      if (initialState.voices.length > 0 && !initialState.voices.some((v) => v.lang === activeLang)) {
        setActiveLang(initialState.voices[0]!.lang);
      }
      return;
    }
    let alive = true;
    invoke<ReplyVoiceState>("reply_voice_get").then(
      (res) => {
        if (!alive || !res) return;
        setState({ ...EMPTY_STATE, ...res });
        if (res.voices.length > 0 && !res.voices.some((v) => v.lang === activeLang)) {
          setActiveLang(res.voices[0]!.lang);
        }
      },
      (err) => {
        if (alive) setError(String(err));
      },
    );
    return () => {
      alive = false;
    };
  }, [initialState]);

  const languages = useMemo(() => [...new Set(state.voices.map((v) => v.lang))], [state.voices]);

  const currentLang = languages.includes(activeLang) ? activeLang : (languages[0] ?? activeLang);
  const voicesForLang = useMemo(() => state.voices.filter((v) => v.lang === currentLang), [state.voices, currentLang]);
  const selectedId = state.selectedByLang[currentLang] ?? voicesForLang[0]?.id ?? "";
  const activeVoice = voicesForLang.find((v) => v.id === selectedId) ?? voicesForLang[0];

  // While a download runs, the PC is asked how far it is.
  const [fetching, setFetching] = useState<string | null>(null);
  useEffect(() => {
    if (!fetching) return;
    const timer = window.setInterval(() => {
      invoke<ReplyVoiceState>("reply_voice_get").then(
        (res) => res && setState({ ...EMPTY_STATE, ...res }),
        () => {},
      );
    }, 700);
    return () => window.clearInterval(timer);
  }, [fetching]);
  const download = (id: string) => {
    setFetching(id);
    void runIpc("reply_voice_download", { id }).finally(() => setFetching(null));
  };
  const downloading = fetching ?? state.downloadingId ?? null;
  const downloadLabel = (id: string) => (downloading === id ? t("m33.downloading", { pct: state.downloadPct ?? 0 }) : t("m33.download"));

  async function runIpc<T>(cmd: string, args?: Record<string, unknown>, applyState = true): Promise<T | undefined> {
    setBusy(true);
    setError(null);
    try {
      const res = await invoke<T>(cmd, args);
      if (applyState && res && typeof res === "object" && "engine" in res) {
        setState({ ...EMPTY_STATE, ...(res as unknown as ReplyVoiceState) });
      }
      return res;
    } catch (err) {
      setError(String(err));
      return undefined;
    } finally {
      setBusy(false);
    }
  }

  const pick = (choice: Choice) => {
    const prev = state;
    const engine: ReplyVoiceEngine = choice === "windows" || choice === "piper" ? choice : "aisana";
    const englishVoice = choice === "heart" ? "heart" : choice === "aisana" ? "aisana" : state.englishVoice;
    setState((s) => ({ ...s, engine, englishVoice }));
    if (initialState) return;
    void (async () => {
      if (englishVoice !== prev.englishVoice && !(await runIpc("reply_voice_set_english", { voiceId: englishVoice }, false))) {
        setState(prev);
        return;
      }
      if (!(await runIpc<ReplyVoiceState>("reply_voice_set_engine", { engine }))) setState(prev);
    })();
  };

  const current = choiceOf(state);
  // T33.1: with "answer aloud" on and the Piper voices in use, the voice of the interface language is offered while none of it is there.
  const ofInterface = state.voices.filter((v) => v.lang === getLanguage());
  const offered = speak && state.engine === "piper" && !ofInterface.some((v) => v.installed) ? ofInterface[0] : undefined;
  // T68.2: nobody is switched over to the new voice; it is offered once it is on the disk.
  const offerAisana = state.engine === "piper" && state.aisana.installed && !offerClosed;
  const speaks = (pack: ReplyVoicePack) => t("m68.speaks", { languages: pack.langs.map((code) => LANGUAGE_NAMES[code as Language] ?? code).join(", ") });
  const about = (pack: ReplyVoicePack) => (
    <div style={{ marginTop: 2 }}>
      <Disclosure title={t("voice.more_details")} className="reply-voice-details">
        <div className="muted" style={{ fontSize: 13, lineHeight: 1.45 }}>
          <div>{speaks(pack)}</div>
          <div>{t("m68.size_license", { mb: pack.sizeMb, license: pack.license })}</div>
        </div>
      </Disclosure>
      {!pack.installed && <div style={{ marginTop: 2 }}>{t("m68.until_downloaded")}</div>}
    </div>
  );
  const controls = (id: "aisana" | "heart", pack: ReplyVoicePack, listen: string) =>
    pack.installed ? (
      <>
        <Button disabled={busy} onClick={() => void runIpc("reply_voice_preview", { id: listen }, false)}>
          {t("m33.preview")}
        </Button>
        <Button variant="danger" disabled={busy || downloading !== null} onClick={() => void runIpc("reply_voice_remove", { id })}>
          {t("m33.remove")}
        </Button>
      </>
    ) : (
      <Button disabled={busy || downloading !== null} onClick={() => download(id)}>
        {downloadLabel(id)}
      </Button>
    );
  const controlStyle = { display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap", justifyContent: "flex-end" } as const;

  return (
    <div id="voice-reply-voice">
      {!hideHeader && <SectionHeader title={t("m33.reply_voice_title")} />}
      {error && <Banner kind="error">{error}</Banner>}
      {offerAisana && (
        <Banner kind="info">
          <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
            <span>
              <strong>{t("m68.offer_title")}</strong> {t("m68.offer_body")}
            </span>
            <Button variant="primary" disabled={busy} onClick={() => pick("aisana")}>
              {t("m68.offer_switch")}
            </Button>
            <Button onClick={() => setOfferClosed(true)}>{t("m68.offer_later")}</Button>
          </div>
        </Banner>
      )}
      {offered && (
        <Banner kind="info">
          <span>{t("m33.offer_download", { language: LANGUAGE_NAMES[getLanguage()], mb: offered.sizeMb })}</span>{" "}
          <Button variant="primary" disabled={downloading !== null} onClick={() => download(offered.id)}>
            {downloadLabel(offered.id)}
          </Button>
        </Banner>
      )}
      <Group>
        <VoiceRow
          choice="aisana"
          current={current}
          title="Aisana"
          onPick={pick}
          description={about(state.aisana)}
        >
          <div style={controlStyle}>
            <Select
              aria-label={t("m68.timbre")}
              value={state.timbre}
              options={TIMBRES.map((value) => ({ value, label: `${t("m68.timbre")} ${value}` }))}
              onChange={(timbre) => {
                setState((s) => ({ ...s, timbre }));
                if (!initialState) void runIpc("reply_voice_set_timbre", { timbre });
              }}
            />
            {controls("aisana", state.aisana, previewId(state.timbre, state.aisana, getLanguage()))}
          </div>
        </VoiceRow>

        <VoiceRow
          choice="heart"
          current={current}
          title={t("m68.heart")}
          onPick={pick}
          description={
            <>
              <div>{t("m68.heart_hint")}</div>
              {about(state.heart)}
            </>
          }
        >
          <div style={controlStyle}>{controls("heart", state.heart, "heart")}</div>
        </VoiceRow>

        <VoiceRow choice="windows" current={current} title={t("m68.windows")} onPick={pick} description={t("m33.engine_windows_hint")} />

        <Row
          id="section-reply-others"
          title={
            <button type="button" aria-expanded={othersOpen || current === "piper"} onClick={() => setOthersOpen((o) => !o)} style={{ display: "flex", alignItems: "center", gap: 6, background: "none", border: 0, padding: 0, color: "inherit", font: "inherit", cursor: "pointer" }}>
              <PhIcon name={othersOpen || current === "piper" ? "caret-down" : "caret-right"} size={16} color="var(--muted)" />
              <span>{t("m68.other_voices")}</span>
            </button>
          }
        />
        {(othersOpen || current === "piper") && (
          <>
            <VoiceRow choice="piper" current={current} title={t("m33.engine_piper")} onPick={pick} description={t("m68.other_hint")} />
            {!state.espeakInstalled && (
              <Row id="section-reply-espeak" title={t("m33.espeak_notice")} icon="info">
                <a href={ESPEAK_SOURCE_URL} target="_blank" rel="noopener noreferrer" style={{ color: "var(--accent)", fontSize: "var(--fs-sm)", fontWeight: 500 }}>
                  {t("m33.espeak_source")}
                </a>
              </Row>
            )}

            {voicesForLang.length === 0 ? (
              <Row title={t("m33.voice_pick")} description={t("m33.no_voices")} />
            ) : (
              <>
                <Row id="section-reply-lang" title={t("m33.voice_lang")}>
                  <Select
                    aria-label={t("m33.voice_lang")}
                    value={currentLang}
                    options={languages.map((code) => ({
                      value: code,
                      label: LANGUAGE_NAMES[code as Language] ?? code.toUpperCase(),
                    }))}
                    onChange={(lang) => setActiveLang(lang)}
                  />
                </Row>

                <Row
                  id="section-reply-voice-pick"
                  title={t("m33.voice_pick")}
                  description={activeVoice ? t("m33.voice_size", { mb: activeVoice.sizeMb }) : undefined}
                >
                  <div style={controlStyle}>
                    <Select
                      aria-label={t("m33.voice_pick")}
                      value={activeVoice?.id ?? ""}
                      options={voicesForLang.map((v) => ({
                        value: v.id,
                        label: `${v.name} (${t("m33.voice_size", { mb: v.sizeMb })})`,
                      }))}
                      onChange={(id) => {
                        setState((s) => ({ ...s, selectedByLang: { ...s.selectedByLang, [currentLang]: id } }));
                        if (!initialState) void runIpc("reply_voice_select", { lang: currentLang, id });
                      }}
                    />

                    {activeVoice && !activeVoice.installed && (
                      <Button disabled={busy || downloading !== null} onClick={() => download(activeVoice.id)}>
                        {downloadLabel(activeVoice.id)}
                      </Button>
                    )}

                    {activeVoice && (
                      <Button disabled={busy || !activeVoice.installed} onClick={() => void runIpc("reply_voice_preview", { id: activeVoice.id }, false)}>
                        {t("m33.preview")}
                      </Button>
                    )}

                    {activeVoice?.installed && (
                      <Button variant="danger" disabled={busy} onClick={() => void runIpc("reply_voice_remove", { id: activeVoice.id })}>
                        {t("m33.remove")}
                      </Button>
                    )}
                  </div>
                </Row>
              </>
            )}
          </>
        )}

        <Row
          id="section-reply-speed"
          title={t("m33.speed_label")}
          description={
            percent !== DEFAULT_SPEECH_PERCENT ? (
              <button
                type="button"
                onClick={() => onChange(DEFAULT_SPEECH_PERCENT)}
                style={{ background: "none", border: 0, padding: 0, color: "var(--accent)", cursor: "pointer", font: "inherit", fontSize: "var(--font-xs)" }}
              >
                {t("m33.speed_reset")}
              </button>
            ) : undefined
          }
          icon="gauge"
        >
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <input
              type="range"
              aria-label={t("m33.speed_label")}
              min={MIN_SPEECH_PERCENT}
              max={MAX_SPEECH_PERCENT}
              step={STEP}
              value={shown}
              onChange={(e) => setShown(Number(e.target.value))}
              onPointerUp={saveSpeed}
              onKeyUp={saveSpeed}
              onBlur={saveSpeed}
              style={{ accentColor: "var(--accent)" }}
            />
            <span style={{ fontSize: "var(--font-sm)", fontVariantNumeric: "tabular-nums", minWidth: 44, textAlign: "right", color: "var(--text-muted)" }}>
              {(shown / 100).toFixed(2)}×
            </span>
          </div>
        </Row>
      </Group>
    </div>
  );
}
