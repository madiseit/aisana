import { getLanguage, LANGUAGE_NAMES, languageOrder, sizeNumber, t, type Language, type VoiceStatus } from "@decka/shared";

/** M56: the most languages of speech at once. */
export const MAX_SPEECH_LANGS = 3;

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

/** M56 (T56.2): "Which languages do you speak?": up to three, the first one is the main one. */
export default function SpeechLanguages({ status, commands, disabled, onChange }: {
  status: Pick<VoiceStatus, "speechLangs">;
  commands: boolean;
  disabled?: boolean;
  onChange: (speechLangs: string[]) => void;
}) {
  const chosen = speechLangsOf(status);
  return (
    <div className="speech-langs" id="section-voice-speech-langs">
      <div className="settings-row-title">{t("voice.speech_langs_title")}</div>
      <p className="muted speech-langs-hint">{t("voice.speech_langs_desc")}</p>
      <div className="speech-langs-grid" role="group" aria-label={t("voice.speech_langs_title")}>
        {languageOrder(getLanguage()).map((code) => {
          const selected = chosen.includes(code);
          const grade = SPEECH_GRADES[code]?.[commands ? "commands" : "ai"];
          // The last language stays chosen, a fourth one is not taken.
          const locked = disabled || (selected ? chosen.length === 1 : chosen.length >= MAX_SPEECH_LANGS);
          return (
            <button
              key={code}
              type="button"
              role="checkbox"
              aria-checked={selected}
              disabled={locked}
              className={`speech-lang${selected ? " selected" : ""}`}
              onClick={() => onChange(selected ? chosen.filter((c) => c !== code) : [...chosen, code])}
            >
              <span className="speech-lang-name">
                {LANGUAGE_NAMES[code]}
                {chosen.length > 1 && chosen[0] === code && <span className="muted"> · {t("voice.speech_main")}</span>}
              </span>
              <span className="muted speech-lang-note">
                {[grade ? t("voice.speech_grade", { grade }) : t("voice.speech_ungraded"), t("voice.speech_size", { size: speechSize(code, commands) })].join(" · ")}
              </span>
              {grade === "C" && <span className="warn-text speech-lang-note">{t("voice.speech_weak")}</span>}
            </button>
          );
        })}
      </div>
    </div>
  );
}
