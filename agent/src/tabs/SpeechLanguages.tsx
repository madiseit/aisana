import { useEffect, useState } from "react";
import { gbNumber, getLanguage, LANGUAGE_NAMES, languageOrder, sizeNumber, t, type Language, type VoiceStatus } from "@aisana/shared";
import Button from "../ui/Button";
import PhIcon from "../ui/PhIcon";

/** M56 / D-60: at most two languages of speech at once (main + one additional). */
export const MAX_SPEECH_LANGS = 2;

/** The languages the small Russian-Kazakh model hears (DATA_MODEL.md 12.2). */
const KKRU: readonly string[] = ["ru", "kk"];

/**
 * M56: how well commands (live recordings of ru, kk, en) or dictation (FLEURS, de and fr) are recognised on the
 * processor; a language that was not measured has no grade. docs/BLOCKERS.md has the tables.
 */
export const SPEECH_GRADES: Partial<Record<Language, { commands: string; ai: string }>> = {
  ru: { commands: "A", ai: "A" },
  kk: { commands: "C", ai: "C" },
  en: { commands: "B+", ai: "B+" },
  de: { commands: "B+", ai: "A" },
  fr: { commands: "B", ai: "B" },
};

/** The download of the recognition of a language, GB (`shared/ai/manifest.json`); ru and kk share one. */
export function speechSize(code: string, commands: boolean): string {
  if (KKRU.includes(code)) return sizeNumber(0.14, 2);
  return sizeNumber(code === "en" || commands ? 0.19 : 0.57, 2);
}

/** The languages of speech in force: the chosen ones, else the language of the interface. */
export const speechLangsOf = (status: Pick<VoiceStatus, "speechLangs">): string[] =>
  status.speechLangs?.length ? status.speechLangs : [getLanguage()];

/**
 * T58.1: why "Delete" of a downloaded language is unavailable, or `null` when it can be pressed: the recognition is
 * starting, or another chosen language needs the same files (ru and kk share one model, whisper serves the rest).
 */
export function speechDeleteBlock(code: string, status: Pick<VoiceStatus, "speechLangs" | "speechFiles" | "state">): string | null {
  if (status.state === "loading") return t("voice.speech_delete_loading");
  if ((status.speechFiles?.[code] ?? 0) > 0) return null;
  const sherpa = KKRU.includes(code);
  const other = speechLangsOf(status).find((l) => l !== code && KKRU.includes(l) === sherpa);
  return t("voice.speech_delete_shared", { lang: other ? LANGUAGE_NAMES[other as Language] ?? other : "" });
}

/** T58.1: "Delete the recognition for English? 0,19 GB will be freed", the size as the download shows it. */
export function speechDeleteText(code: string, bytes: number): string {
  return t("voice.speech_delete_confirm", { lang: LANGUAGE_NAMES[code as Language] ?? code, size: gbNumber(bytes) });
}

/** M56 (T56.2): "Which languages do you speak?": up to three, the first one is the main one. */
export default function SpeechLanguages({ status, commands, disabled, onChange, onDelete }: {
  status: Pick<VoiceStatus, "speechLangs" | "speechFiles" | "state" | "kkCommandsBytes">;
  commands: boolean;
  disabled?: boolean;
  onChange: (speechLangs: string[]) => void;
  /** T58.1: "Delete" of a downloaded language; the window asks first. */
  onDelete?: (code: string) => void;
}) {
  const chosen = speechLangsOf(status);
  const atLimit = chosen.length >= MAX_SPEECH_LANGS;
  const [limitHint, setLimitHint] = useState(false);

  useEffect(() => {
    if (!atLimit) setLimitHint(false);
  }, [atLimit]);

  return (
    <div className="speech-langs" id="section-voice-speech-langs">
      <div className="settings-row-title">{t("voice.speech_langs_title")}</div>
      <p className="muted speech-langs-hint">{t("voice.speech_langs_desc")}</p>
      <div className="speech-langs-grid" role="group" aria-label={t("voice.speech_langs_title")}>
        {languageOrder(getLanguage()).map((code) => {
          const selected = chosen.includes(code);
          const grade = SPEECH_GRADES[code]?.[commands ? "commands" : "ai"];
          // The last language stays chosen; unselected cards dim at the 2-language limit and show a hint on click.
          const locked = disabled || (selected && chosen.length === 1);
          const dimmed = !selected && atLimit;
          const deletable = selected && onDelete && status.speechFiles?.[code] !== undefined;
          const blocked = deletable ? speechDeleteBlock(code, status) : null;
          return (
            <div key={code} className={`speech-lang-cell${deletable ? " has-delete" : ""}`}>
            <button
              type="button"
              role="checkbox"
              aria-checked={selected}
              aria-disabled={locked || dimmed || undefined}
              disabled={locked}
              title={grade === "C" ? t("voice.speech_weak") : undefined}
              className={`speech-lang${selected ? " selected" : ""}${dimmed ? " dimmed" : ""}`}
              onClick={() => {
                if (dimmed) {
                  setLimitHint(true);
                  return;
                }
                setLimitHint(false);
                onChange(selected ? chosen.filter((c) => c !== code) : [...chosen, code]);
              }}
            >
              <span className="speech-lang-name">
                {LANGUAGE_NAMES[code]}
                {chosen.length > 1 && chosen[0] === code && <span className="muted"> · {t("voice.speech_main")}</span>}
              </span>
              <span className="muted speech-lang-note">
                {grade ? (() => {
                  const [before, after] = t("voice.speech_grade", { grade: "\0" }).split("\0");
                  return <>{before}<span className={grade === "C" ? "speech-grade-weak" : undefined}>{grade}</span>{after}</>;
                })() : t("voice.speech_ungraded")}
                {" · "}
                {t("voice.speech_size", { size: speechSize(code, commands) })}
              </span>
              {/* T64.5 (D-57): Kazakh commands by Vosk come with the language; shown only when selected (T70.8). */}
              {selected && code === "kk" && status.kkCommandsBytes != null && (
                <span className="muted speech-lang-note">{t("voice.speech_kk_commands", { size: sizeNumber(status.kkCommandsBytes / 1e6, 0) })}</span>
              )}
            </button>
            {deletable && (
              <Button
                className="btn-icon speech-lang-delete"
                disabled={disabled || blocked !== null}
                aria-label={`${t("voice.speech_delete")}: ${LANGUAGE_NAMES[code]}`}
                title={blocked ?? t("voice.speech_delete")}
                onClick={() => onDelete(code)}
              >
                <PhIcon name="trash" size={16} />
              </Button>
            )}
            </div>
          );
        })}
      </div>
      {limitHint && (
        <p className="speech-langs-limit" role="status">
          {t("voice.speech_two_limit")}
        </p>
      )}
    </div>
  );
}
