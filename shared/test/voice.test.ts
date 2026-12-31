import { describe, it, expect } from "vitest";
import fs from "node:fs";
import path from "node:path";

const VALID_TOOLS = new Set([
  "press_button",
  "run_action",
  "open_app",
  "switch_app",
  "close_app",
  "show_desktop",
  "window_other_monitor",
  "which_monitor",
  "volume",
  "media",
  "go_page",
  "web_search",
  "open_site",
  "type_text","screen_task","screen_numbers","screen_mode",
  "dictate",
  "timer",
  "system",
  "text_transform",  "screen_ask",  "remind",  "reminders_show",  "list_add",  "list_show",  "list_remove",  "day_brief",  "memory_add",  "memory_remove",  "paste_text",
  "calc",
  "ask",
  "lyrics_window",
  "status",
  "reply_action",
  "find_on_screen",
  "ui_act",
  "guide",
  "guide_record",
  "read_aloud",
  "screenshot",
  "add_button",
  "system_theme",
  "notes_record",
  "memory_top",
  "calendar",
  "ha",
  "mode_run",
  "mode_save",
  "guide_control",
  "window",
  "mic",
  "help",
  // M43: only the tables make these (the model is not offered them).
  "app_play",
  "youtube_play",
  // M44: also made by the tables only.
  "save_button",
  // M50 (DATA_MODEL.md 12.5a): commands of the PC without the model.
  "edit_keys",
  "browser",
  "brightness",
  "screen_record",
  "open_system",
  "smalltalk",
  // M52 (DATA_MODEL.md 12.5b).
  "desktop",
  "info",
  "app_volume",
  "audio_device",
  "radio",
  "alarm",
  "stopwatch",
  "convert",
  "random",
  // T62.3 (D-54): the two shortcuts of Discord, tables only.
  "discord",
  // T62.5: the translation of a dictation, tables only.
  "dictation_translate",
  // T63.1: "show me once", tables only.
  "show",
  // T79.3: the "Text" window of the island, tables only.
  "text_panel",
]);

/** The commands of M52 under tools of M50: their test phrases may be templates (T52.2 asks for three phrases only). */
const M52_OPS = new Set([
  "bold", "italic", "underline", "home", "end", "doc_start", "doc_end", "select_word_left", "select_line", "tab", "shift_tab",
  "close_window_tab", "zoom_in", "zoom_out", "zoom_reset", "new_folder", "drive", "control_panel", "device_manager",
  "printers", "network", "power", "mouse", "keyboard", "language", "date_time", "accounts", "privacy",
]);

const LANGUAGES = ["en", "zh", "hi", "es", "ar", "fr", "pt", "ru", "de", "ja", "kk"];

// M51 (DATA_MODEL.md 12.4b): `{v:group}` in a template is each verb of the group.
const expand = (p: string, verbs: Record<string, string[]>): string[] => {
  const m = p.match(/\{v:([a-z_]+)\}/);
  if (!m) return [p];
  const words = verbs[m[1]!];
  if (!words?.length) throw new Error(`no verbs of the group ${m[1]}: ${p}`);
  return [...new Set(words.flatMap((w) => expand(p.replace(m[0], w), verbs)))];
};
const expanded = (table: { verbs?: Record<string, string[]> }, patterns: string[]) => [...new Set(patterns.flatMap((p) => expand(p, table.verbs ?? {})))];

describe("Voice phrase tables (T21.3b)", () => {
  const voiceDir = path.resolve(__dirname, "../voice");
  const testsDir = path.resolve(__dirname, "../voice/tests");
  const evalDir = path.resolve(__dirname, "../voice/eval");

  for (const lang of LANGUAGES) {
    it(`validates voice table for ${lang}`, () => {
      const filePath = path.join(voiceDir, `${lang}.json`);
      expect(fs.existsSync(filePath)).toBe(true);

      const content = JSON.parse(fs.readFileSync(filePath, "utf-8"));
      expect(content.lang).toBe(lang);
      expect(Array.isArray(content.yes)).toBe(true);
      expect(content.yes.length).toBeGreaterThan(0);
      expect(Array.isArray(content.no)).toBe(true);
      expect(content.no.length).toBeGreaterThan(0);
      expect(Array.isArray(content.place_prepositions)).toBe(true);
      expect(Array.isArray(content.place_postpositions)).toBe(true);
      expect(Array.isArray(content.place_suffixes)).toBe(true);
      expect(Array.isArray(content.place_ignore)).toBe(true);
      expect(
        content.place_prepositions.length + content.place_postpositions.length + content.place_suffixes.length,
      ).toBeGreaterThan(0);

      expect(Array.isArray(content.intents)).toBe(true);
      expect(content.intents.length).toBeGreaterThanOrEqual(10);
      // M50 added about ninety commands of the PC to every table, M52 about sixty more.
      expect(content.intents.length).toBeLessThanOrEqual(300);

      // M51: ten groups of at least five verbs, at least fifteen misheard words.
      const groups = ["turn_on", "turn_off", "open", "close", "play", "find", "show", "set", "louder", "quieter"];
      expect(Object.keys(content.verbs ?? {}).sort()).toEqual([...groups].sort());
      for (const g of groups) expect(content.verbs[g].length, `${lang} ${g}`).toBeGreaterThanOrEqual(5);
      expect(Object.keys(content.fixes ?? {}).length).toBeGreaterThanOrEqual(15);

      for (const intent of content.intents) {
        expect(VALID_TOOLS.has(intent.tool)).toBe(true);
        expect(Array.isArray(intent.patterns)).toBe(true);
        expect(intent.patterns.length).toBeGreaterThan(0);
        for (const p of intent.patterns) {
          expect(typeof p).toBe("string");
          expect(p.trim().length).toBeGreaterThan(0);
        }
      }
    });

    it(`validates test file for ${lang}`, () => {
      const filePath = path.join(testsDir, `${lang}.json`);
      expect(fs.existsSync(filePath)).toBe(true);

      const tests = JSON.parse(fs.readFileSync(filePath, "utf-8"));
      expect(Array.isArray(tests)).toBe(true);
      // Ten phrases of T21.3b, then at least three for each command of M50 (DATA_MODEL.md 12.5a).
      expect(tests.length).toBeGreaterThanOrEqual(10);
      const table = JSON.parse(fs.readFileSync(path.join(voiceDir, `${lang}.json`), "utf-8"));
      const isM50 = (tool: string) =>
        ["edit_keys", "browser", "brightness", "screen_record", "open_system", "smalltalk", "discord"].includes(tool);
      for (const intent of table.intents.filter((i: { tool: string }) => isM50(i.tool))) {
        const key = JSON.stringify(intent.args ?? {});
        const own = tests.filter((t: { tool: string; args?: Record<string, unknown> }) =>
          t.tool === intent.tool && Object.entries(intent.args ?? {}).every(([k, v]) => t.args?.[k] === v));
        expect(own.length, `${lang} ${intent.tool} ${key}`).toBeGreaterThanOrEqual(3);
        const all = expanded(table, intent.patterns);
        expect(all.length, `${lang} ${intent.tool} ${key}`).toBeGreaterThanOrEqual(6);
        // A test phrase is never a template written as it is.
        if (M52_OPS.has(String(intent.args?.op ?? intent.args?.target))) continue;
        for (const t of own) expect(all.includes(t.say), t.say).toBe(false);
      }

      for (const t of tests) {
        expect(typeof t.say).toBe("string");
        expect(t.say.trim().length).toBeGreaterThan(0);
        expect(VALID_TOOLS.has(t.tool)).toBe(true);
        if (t.args) {
          expect(typeof t.args).toBe("object");
        }
      }
    });

    it(`validates eval set for ${lang} (T21.4b + T36.4b)`, () => {
      const filePath = path.join(evalDir, `${lang}.json`);
      expect(fs.existsSync(filePath)).toBe(true);

      const evalSet = JSON.parse(fs.readFileSync(filePath, "utf-8"));
      expect(Array.isArray(evalSet)).toBe(true);
      expect(evalSet.length).toBeGreaterThanOrEqual(lang === "ru" ? 580 : 220);

      const DANGEROUS_TOOLS = new Set(["system", "close_app", "memory_remove", "list_remove"]);
      let positives = 0;
      let negatives = 0;

      for (const item of evalSet) {
        expect(typeof item.say).toBe("string");
        expect(item.say.trim().length).toBeGreaterThan(0);
        expect(item.tool === "none" || VALID_TOOLS.has(item.tool)).toBe(true);
        expect(typeof item.args).toBe("object");
        expect(item.kind === "positive" || item.kind === "negative").toBe(true);
        if (item.kind === "negative") {
          expect(DANGEROUS_TOOLS.has(item.tool)).toBe(false);
          negatives++;
        } else {
          positives++;
        }
      }

      expect(positives).toBeGreaterThanOrEqual(lang === "ru" ? 480 : 200);
      expect(negatives).toBeGreaterThanOrEqual(lang === "ru" ? 100 : 20);
    });

    it(`validates holdout eval set for ${lang} (T38.1b)`, () => {
      const holdoutPath = path.join(evalDir, "holdout", `${lang}.json`);
      const mainPath = path.join(evalDir, `${lang}.json`);
      expect(fs.existsSync(holdoutPath)).toBe(true);

      const holdoutSet = JSON.parse(fs.readFileSync(holdoutPath, "utf-8"));
      const mainSet = JSON.parse(fs.readFileSync(mainPath, "utf-8"));
      const mainSays = new Set(mainSet.map((i: { say: string }) => i.say.trim().toLowerCase()));

      expect(Array.isArray(holdoutSet)).toBe(true);
      expect(holdoutSet.length).toBeGreaterThanOrEqual(lang === "ru" ? 250 : 120);

      const T38_TOOLS = new Set(["window", "mic", "help"]);
      const DANGEROUS_TOOLS = new Set(["system", "close_app", "memory_remove", "list_remove"]);
      let negatives = 0;

      for (const item of holdoutSet) {
        expect(typeof item.say).toBe("string");
        const norm = item.say.trim().toLowerCase();
        expect(norm.length).toBeGreaterThan(0);
        expect(mainSays.has(norm)).toBe(false);
        expect(item.tool === "none" || VALID_TOOLS.has(item.tool) || T38_TOOLS.has(item.tool)).toBe(true);
        expect(typeof item.args).toBe("object");
        expect(item.kind === "positive" || item.kind === "negative").toBe(true);
        if (item.kind === "negative") {
          expect(DANGEROUS_TOOLS.has(item.tool) || (item.tool === "window" && item.args?.op === "close")).toBe(false);
          negatives++;
        }
      }

      expect(negatives / holdoutSet.length).toBeGreaterThanOrEqual(0.18);
    });

    it(`validates M27 screen/ui_act/guide/controls/danger_words phrases and slots for ${lang}`, () => {
      const table = JSON.parse(fs.readFileSync(path.join(voiceDir, `${lang}.json`), "utf-8"));
      expect(table.intents.some((i: { tool: string }) => i.tool === "find_on_screen")).toBe(true);
      expect(table.intents.some((i: { tool: string; args?: { next?: boolean } }) => i.tool === "find_on_screen" && i.args?.next === true)).toBe(true);

      const uiActions = new Set(
        table.intents
          .filter((i: { tool: string }) => i.tool === "ui_act")
          .map((i: { args?: { action?: string } }) => i.args?.action),
      );
      // M27 actions, plus the keys and clicks M50 added (DATA_MODEL.md 12.5a).
      expect(uiActions).toEqual(
        new Set([
          "click", "scroll_down", "scroll_up", "close_tab",
          "right_click", "double_click", "page_up", "page_down", "scroll_top", "scroll_bottom",
        ]),
      );

      expect(table.intents.some((i: { tool: string }) => i.tool === "guide")).toBe(true);
      expect(table.intents.some((i: { tool: string }) => i.tool === "guide_record")).toBe(true);
      expect(table.intents.some((i: { tool: string }) => i.tool === "read_aloud")).toBe(true);
      expect(table.intents.some((i: { tool: string }) => i.tool === "mode_run")).toBe(true);
      expect(table.intents.some((i: { tool: string }) => i.tool === "mode_save")).toBe(true);

      expect(Array.isArray(table.guide_controls?.next) && table.guide_controls.next.length > 0).toBe(true);
      expect(Array.isArray(table.guide_controls?.back) && table.guide_controls.back.length > 0).toBe(true);
      expect(Array.isArray(table.guide_controls?.stop) && table.guide_controls.stop.length > 0).toBe(true);
      expect(Array.isArray(table.guide_controls?.done) && table.guide_controls.done.length > 0).toBe(true);

      expect(Array.isArray(table.danger_words)).toBe(true);
      expect(table.danger_words.length).toBeGreaterThanOrEqual(7);

      const allowedSlots = new Set([
        "app", "domain", "expr", "goal", "item", "label", "lang", "list", "n", "name", "page", "query", "target", "text", "time",
        // M52: the arguments of `convert`, `alarm` and `info`.
        "at", "from", "to", "letter",
      ]);
      const seenLiterals = new Map<string, string>();
      for (const intent of table.intents) {
        const key = `${intent.tool}:${JSON.stringify(intent.args ?? {})}`;
        for (const p of expanded(table, intent.patterns)) {
          const slots = [...p.matchAll(/\{([^}]*)\}/g)].map((m: RegExpMatchArray) => m[1]!);
          expect(p.split("{").length).toBe(p.split("}").length);
          for (const s of slots) expect(allowedSlots.has(s)).toBe(true);
          if (slots.length === 0) {
            const norm = p.toLowerCase().trim().replace(/\s+/g, " ");
            const prev = seenLiterals.get(norm);
            if (prev) expect(prev).toBe(key);
            seenLiterals.set(norm, key);
          }
        }
      }
    });
  }
});
