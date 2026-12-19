import { locale, t, type TranslationKey } from "@aisana/shared";
import { SectionHeader } from "../ui/SettingsGroup";
import ar from "../../../shared/voice/ar.json";
import de from "../../../shared/voice/de.json";
import en from "../../../shared/voice/en.json";
import es from "../../../shared/voice/es.json";
import fr from "../../../shared/voice/fr.json";
import hi from "../../../shared/voice/hi.json";
import ja from "../../../shared/voice/ja.json";
import kk from "../../../shared/voice/kk.json";
import pt from "../../../shared/voice/pt.json";
import ru from "../../../shared/voice/ru.json";
import zh from "../../../shared/voice/zh.json";

export interface VoiceTable {
  lang: string;
  yes: string[];
  no: string[];
  /** M51: groups of verbs; `{v:group}` in a template is any of them. */
  verbs?: Record<string, string[]>;
  intents: Array<{
    tool: string;
    args?: Record<string, unknown>;
    patterns: string[];
  }>;
}

export const VOICE_HELP_TABLES: Record<string, VoiceTable> = {
  ar,
  de,
  en,
  es,
  fr,
  hi,
  ja,
  kk,
  pt,
  ru,
  zh,
};

export interface VoiceHelpCategory {
  id: string;
  titleKey: TranslationKey;
  tools: string[];
}

/** T50.3 + T52.3: quick-command groups sourced from the 11-language voice tables. */
export const VOICE_HELP_CATEGORIES: VoiceHelpCategory[] = [
  { id: "edit", titleKey: "voice.help_cat_edit", tools: ["edit_keys", "dictate", "type_text"] },
  { id: "browser", titleKey: "voice.help_cat_browser", tools: ["browser"] },
  {
    id: "windows",
    titleKey: "voice.help_cat_windows",
    tools: ["window", "show_desktop", "switch_app", "open_app", "close_app"],
  },
  {
    id: "system",
    titleKey: "voice.help_cat_system",
    tools: ["brightness", "screen_record", "screenshot", "system_theme", "timer", "system"],
  },
  { id: "settings", titleKey: "voice.help_cat_settings", tools: ["open_system"] },
  { id: "sites", titleKey: "voice.help_cat_sites", tools: ["open_site", "web_search"] },
  { id: "media", titleKey: "voice.help_cat_media", tools: ["media", "volume", "lyrics_window", "mic", "discord"] },
  { id: "info", titleKey: "voice.help_cat_info", tools: ["info"] },
  { id: "desktops", titleKey: "voice.help_cat_desktops", tools: ["desktop"] },
  { id: "sound", titleKey: "voice.help_cat_sound", tools: ["audio_device", "app_volume"] },
  { id: "alarm", titleKey: "voice.help_cat_alarm", tools: ["alarm", "stopwatch"] },
  { id: "convert", titleKey: "voice.help_cat_convert", tools: ["convert"] },
];

const CALC_NAMES: Record<string, string> = {
  ru: "Калькулятор",
  kk: "Калькулятор",
  zh: "计算器",
  ja: "電卓",
  hi: "कैलकुलेटर",
  ar: "الحاسبة",
  fr: "Calculatrice",
  es: "Calculadora",
  pt: "Calculadora",
  de: "Rechner",
  en: "Calculator",
};

const UNIT_FROM: Record<string, string> = {
  ru: "км",
  kk: "км",
  zh: "公里",
  ja: "km",
  hi: "किमी",
  ar: "كم",
  fr: "km",
  es: "km",
  pt: "km",
  de: "km",
  en: "km",
};

const UNIT_TO: Record<string, string> = {
  ru: "миль",
  kk: "миль",
  zh: "英里",
  ja: "マイル",
  hi: "मील",
  ar: "ميل",
  fr: "miles",
  es: "millas",
  pt: "milhas",
  de: "Meilen",
  en: "miles",
};

export function formatPattern(
  pattern: string,
  lang: string,
  verbs: Record<string, string[]> = {},
  numberToken = "10",
  appToken?: string,
): string {
  const calc = appToken ?? CALC_NAMES[lang] ?? "Calculator";
  return pattern
    .replace(/\{v:([a-z_]+)\}/g, (_, group: string) => verbs[group]?.[0] ?? "")
    .replace("{app}", calc)
    .replace("{name}", "Chrome")
    .replace("{query}", "lofi")
    .replace(/\{n\}/g, numberToken)
    .replace("{letter}", "C")
    .replace("{at}", "07:30")
    .replace("{from}", UNIT_FROM[lang] ?? "km")
    .replace("{to}", UNIT_TO[lang] ?? "miles")
    .replace("{lang}", "English")
    .replace("{label}", "Mute")
    .replace("{domain}", "github.com")
    .replace("{text}", "Hello")
    .replace("{page}", "Streaming")
    .replace("{time}", "18:00")
    .replace("{item}", "milk")
    .replace("{list}", "shopping")
    .replace("{expr}", "2 + 2")
    .replace("{target}", "sound")
    .replace("{goal}", "export");
}

/**
 * Extracts up to `limit` distinct command examples for a category from `table`,
 * sampling one intent per tool in `tools` order first and then filling any remaining slots.
 */
export function getExamplesForCategory(
  table: VoiceTable,
  tools: string[],
  limit = 3,
): string[] {
  const results: string[] = [];
  const seen = new Set<string>();
  const add = (pattern: string | undefined) => {
    if (!pattern) return;
    const text = formatPattern(pattern, table.lang, table.verbs);
    if (seen.has(text)) return;
    seen.add(text);
    results.push(text);
  };

  for (const tool of tools) {
    if (results.length >= limit) break;
    const match = table.intents.find((intent) => intent.tool === tool && intent.patterns[0]);
    if (match) add(match.patterns[0]);
  }

  for (const intent of table.intents) {
    if (results.length >= limit) break;
    if (tools.includes(intent.tool)) add(intent.patterns[0]);
  }

  for (const intent of table.intents) {
    if (results.length >= limit) break;
    if (!tools.includes(intent.tool)) continue;
    for (const p of intent.patterns) {
      if (results.length >= limit) break;
      add(p);
    }
  }
  return results;
}

/** T50.3: "What I can do" 7-group command help generated from the active interface language table. */
export default function VoiceHelp() {
  const currentLang = locale();
  const table = VOICE_HELP_TABLES[currentLang] ?? VOICE_HELP_TABLES.en ?? en;

  return (
    <div id="voice-help-cards" className="voice-help-section" style={{ marginTop: 24 }}>
      <SectionHeader title={t("voice.what_i_can_do")} />
      <div className="voice-help-grid">
        {VOICE_HELP_CATEGORIES.map((cat) => {
          const examples = getExamplesForCategory(table, cat.tools, 3);
          return (
            <div key={cat.id} className="card voice-help-card">
              <h4>{t(cat.titleKey)}</h4>
              <ul className="voice-examples-list">
                {examples.map((ex) => (
                  <li key={ex}>
                    <span className="phrase-chip">{ex}</span>
                  </li>
                ))}
              </ul>
            </div>
          );
        })}
      </div>
      <p className="muted voice-limit">{t("voice.help_limit")}</p>
      <p className="muted voice-limit">{t("voice.help_phrases_note")}</p>
    </div>
  );
}
