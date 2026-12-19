import { useEffect, useState } from "react";
import { LANGUAGES, LANGUAGE_NAMES, t, type DictationSettings, type DictationTrigger, type TranslateHotkey } from "@aisana/shared";
import { call } from "../ipc";
import Banner from "../ui/Banner";
import ChordField from "../editor/ChordField";
import { formatChord } from "../editor/addButton";
import { Group, Row, SectionHeader } from "../ui/SettingsGroup";
import Segmented from "../ui/Segmented";
import Select from "../ui/Select";

const DEFAULT_CHORD = ["ctrl", "alt", "d"];
const DEFAULT_TRANSLATE_CHORD = ["ctrl", "alt", "t"];
/** T62.F: the language of a dictation with translation when none is chosen. */
const DEFAULT_TRANSLATE_TO = "en";

/** T62.F (DATA_MODEL.md 23): the line of the window: how the dictation with translation starts and where it goes. */
export function translateLine(hotkey: TranslateHotkey, to: string | null): string {
  if (hotkey === null) return t("dict.translate_line_off");
  const how = hotkey === "double_shift" ? t("dict.translate_how_double") : formatChord(hotkey);
  const lang = LANGUAGE_NAMES[(to ?? DEFAULT_TRANSLATE_TO) as keyof typeof LANGUAGE_NAMES] ?? to ?? DEFAULT_TRANSLATE_TO;
  return t("dict.translate_line", { how, lang });
}

/** The dictionary as the field shows it: one phrase per line. */
export const toLines = (items: string[]): string => items.join("\n");
/** The lines of the field as the list the PC stores (it tidies it again: trimmed, no repeats, at most 500 of 60 characters). */
export const fromLines = (text: string): string[] => text.split(/\r?\n/).map((l) => l.trim()).filter((l) => l !== "");

/** `More -> Voice -> Dictation` (DATA_MODEL.md 13.7): what starts a dictation, the mode and the dictionary. */
/** T54.5: `noAi`: the mode "commands": Clean works by rules on the PC, without the model. */
/** `initialSettings`: shown before `voice_dictation_get` answers (tests render it without the agent). */
export default function DictationBlock({ noAi = false, initialSettings = null }: { noAi?: boolean; initialSettings?: DictationSettings | null }) {
  const [settings, setSettings] = useState<DictationSettings | null>(initialSettings);
  const [dictionary, setDictionary] = useState(initialSettings ? toLines(initialSettings.dictionary) : "");
  const [error, setError] = useState<string | null>(null);
  const [translateTo, setTranslateTo] = useState<string | null>(null);
  const [translateHotkey, setTranslateHotkey] = useState<TranslateHotkey>("double_shift");
  useEffect(() => {
    // The voice phrases change it too; the window reads it when the page opens.
    call("voice_translate_get").then(setTranslateTo, () => {});
    call("voice_translate_hotkey_get").then(setTranslateHotkey, () => {});
    call("voice_dictation_get").then(
      (s) => {
        setSettings(s);
        setDictionary(toLines(s.dictionary));
      },
      (e) => setError(String(e)),
    );
  }, []);
  if (!settings) return error ? <Banner kind="error">{error}</Banner> : null;

  async function save(next: DictationSettings) {
    setError(null);
    try {
      const saved = await call("voice_dictation_set", next);
      setSettings(saved);
    } catch (e) {
      setError(String(e));
    }
  }
  async function saveTranslate(to: string | null) {
    setError(null);
    try {
      setTranslateTo(await call("voice_translate_set", { to }));
    } catch (e) {
      setError(String(e));
    }
  }
  async function saveTranslateHotkey(hotkey: TranslateHotkey) {
    setError(null);
    try {
      setTranslateHotkey(await call("voice_translate_hotkey_set", { hotkey }));
    } catch (e) {
      setError(String(e));
    }
  }
  const translateKind = translateHotkey === null ? "off" : translateHotkey === "double_shift" ? "double_shift" : "chord";
  const kind = settings.trigger.kind;
  const setTrigger = (k: DictationTrigger["kind"]) => {
    const prev = settings.trigger;
    const keys = prev.kind === "chord" || prev.kind === "hold" ? prev.keys : DEFAULT_CHORD;
    // T54.6: "Hold" keeps the chord of "Chord" and the other way round.
    const trigger: DictationTrigger = k === "chord" || k === "hold" ? { kind: k, keys } : { kind: k };
    void save({ ...settings, trigger });
  };
  const chordOf = settings.trigger.kind === "chord" || settings.trigger.kind === "hold" ? settings.trigger : null;
  const lines = fromLines(dictionary);
  return (
    <div id="voice-dictation" style={{ marginTop: 24 }}>
      <SectionHeader id="section-voice-dictation" title={t("dict.title")} />
      {error && <Banner kind="error">{error}</Banner>}
      <Group>
        <Row title={t("dict.trigger")}>
          <Select
            aria-label={t("dict.trigger")}
            value={kind}
            options={[
              { value: "doubleCtrl", label: t("dict.trigger_double") },
              { value: "chord", label: t("dict.trigger_chord") },
              { value: "hold", label: t("dict.trigger_hold") },
              { value: "off", label: t("dict.trigger_off") },
            ]}
            onChange={(val) => setTrigger(val as DictationTrigger["kind"])}
          />
        </Row>
        {chordOf && (
          <Row
            title={t(chordOf.kind === "hold" ? "dict.trigger_hold" : "dict.trigger_chord")}
            description={chordOf.kind === "hold" ? t("dict.trigger_hold_hint", { keys: formatChord(chordOf.keys) }) : formatChord(chordOf.keys)}
          >
            <ChordField compact keys={chordOf.keys} onChange={(keys) => void save({ ...settings, trigger: { kind: chordOf.kind, keys } })} />
          </Row>
        )}
        <Row title={t("dict.mode")} description={t(settings.mode === "clean" ? (noAi ? "dict.mode_clean_no_ai" : "dict.mode_clean_hint") : "dict.mode_raw_hint")}>
          <Segmented
            options={[
              { value: "clean", label: t("dict.mode_clean") },
              { value: "raw", label: t("dict.mode_raw") },
            ]}
            value={settings.mode}
            onChange={(val) => void save({ ...settings, mode: val })}
          />
        </Row>
        <Row title={t("dict.translate_trigger")} description={noAi ? t("dict.translate_needs_smart") : translateLine(translateHotkey, translateTo)}>
          <Select
            aria-label={t("dict.translate_trigger")}
            disabled={noAi}
            value={translateKind}
            options={[
              { value: "double_shift", label: t("dict.translate_hk_double") },
              { value: "chord", label: t("dict.trigger_chord") },
              { value: "off", label: t("dict.trigger_off") },
            ]}
            onChange={(val) => void saveTranslateHotkey(val === "off" ? null : val === "double_shift" ? "double_shift" : Array.isArray(translateHotkey) ? translateHotkey : DEFAULT_TRANSLATE_CHORD)}
          />
        </Row>
        {Array.isArray(translateHotkey) && !noAi && (
          <Row title={t("dict.trigger_chord")} description={formatChord(translateHotkey)}>
            <ChordField compact keys={translateHotkey} onChange={(keys) => void saveTranslateHotkey(keys)} />
          </Row>
        )}
        <Row title={t("dict.translate")} description={t(noAi ? "dict.translate_needs_smart" : "dict.translate_hint")}>
          <Select
            aria-label={t("dict.translate")}
            disabled={noAi}
            value={translateTo ?? DEFAULT_TRANSLATE_TO}
            options={LANGUAGES.map((l) => ({ value: l, label: LANGUAGE_NAMES[l] }))}
            onChange={(val) => void saveTranslate(val)}
          />
        </Row>
        <div style={{ padding: "14px 0" }}>
          <div style={{ marginBottom: 6 }}>
            <span className="settings-row-title">{t("dict.dictionary")}</span>
            <span className="muted" style={{ display: "block", fontSize: 13, marginTop: 2 }}>
              {t("dict.dictionary_hint", { n: lines.length })}
            </span>
          </div>
          <textarea rows={5} spellCheck={false} value={dictionary} onChange={(e) => setDictionary(e.target.value)} onBlur={() => lines.join("\n") !== settings.dictionary.join("\n") && void save({ ...settings, dictionary: lines })} />
        </div>
      </Group>
    </div>
  );
}
