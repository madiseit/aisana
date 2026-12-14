import { describe, expect, it } from "vitest";
import ru from "../../../shared/voice/ru.json";
import en from "../../../shared/voice/en.json";
import { VOICE_HELP_CATEGORIES, type VoiceTable } from "./VoiceHelp";
import {
  appSlotToken,
  buildCommandGroups,
  COMMAND_GROUP_COLLAPSE_LIMIT,
  filterCommandGroups,
  formatCommandPattern,
  sliceGroupCommands,
  splitHighlight,
  type CommandEntry,
} from "./commandsModel";

describe("splitHighlight (search highlight keeps words whole)", () => {
  const texts = (text: string, q: string) => splitHighlight(text, q).map((p) => p.text);

  it("splits inside a word without adding spaces", () => {
    const parts = splitHighlight("прибавь яркость", "ярк");
    expect(parts.map((p) => p.text)).toEqual(["прибавь ", "ярк", "ость"]);
    expect(parts.map((p) => p.match)).toEqual([false, true, false]);
    expect(parts.map((p) => p.text).join("")).toBe("прибавь яркость");
  });

  it("handles a match at the start and at the end", () => {
    expect(texts("яркость {N}", "ярк")).toEqual(["ярк", "ость {N}"]);
    expect(texts("прибавь яркость", "кость")).toEqual(["прибавь яр", "кость"]);
  });

  it("is case-insensitive and keeps the original case", () => {
    const parts = splitHighlight("Прибавь ЯРКОСТЬ", "ярк");
    expect(parts.map((p) => p.text)).toEqual(["Прибавь ", "ЯРК", "ОСТЬ"]);
    expect(parts.map((p) => p.text).join("")).toBe("Прибавь ЯРКОСТЬ");
  });

  it("treats ё and е as different letters, like filterCommandGroups", () => {
    expect(splitHighlight("ещё", "еще").some((p) => p.match)).toBe(false);
    expect(filterCommandGroups([{ id: "g", title: "x", commands: [{ variants: ["ещё"] } as CommandEntry] } as never], "all", "еще")).toEqual([]);
  });

  it("returns the whole text for an empty query", () => {
    expect(splitHighlight("яркость", "  ")).toEqual([{ text: "яркость", match: false }]);
  });
});

const SYNTHETIC_TABLE: VoiceTable = {
  lang: "ru",
  yes: ["да"],
  no: ["нет"],
  verbs: { set: ["установи", "задай"] },
  intents: [
    {
      tool: "brightness",
      args: { op: "up" },
      patterns: ["ярче", "сделай ярче", "яркость выше", "ярче"],
    },
    {
      tool: "brightness",
      args: { op: "up" },
      patterns: ["экран ярче"],
    },
    {
      tool: "brightness",
      args: { op: "set" },
      patterns: ["яркость на {n}", "{v:set} яркость {n}"],
    },
    {
      tool: "media",
      args: { op: "seek", seconds: 1 },
      patterns: ["перемотай на {n} секунд вперёд"],
    },
  ],
};

const SYNTHETIC_CATS = [
  { id: "system", titleKey: "voice.help_cat_system" as const, tools: ["brightness"] },
  { id: "media", titleKey: "voice.help_cat_media" as const, tools: ["media"] },
];

describe("commandsModel (DESIGN §10.5 compact view)", () => {
  it("groups synonyms by tool + args into one command and deduplicates variants", () => {
    const groups = buildCommandGroups(SYNTHETIC_TABLE, SYNTHETIC_CATS, {}, (k) => k);
    const sys = groups.find((g) => g.id === "system");
    expect(sys).toBeDefined();
    expect(sys!.commands).toHaveLength(2);

    const up = sys!.commands[0]!;
    expect(up.primary).toBe("ярче");
    expect(up.variants).toEqual(["ярче", "сделай ярче", "яркость выше", "экран ярче"]);
  });

  it("formats {n} as {N} template instead of 10", () => {
    expect(formatCommandPattern("яркость на {n}", SYNTHETIC_TABLE)).toBe("яркость на {N}");
    expect(formatCommandPattern("перемотай на {n} секунд вперёд", SYNTHETIC_TABLE)).toBe(
      "перемотай на {N} секунд вперёд",
    );

    const groups = buildCommandGroups(SYNTHETIC_TABLE, SYNTHETIC_CATS, {}, (k) => k);
    const setCmd = groups[0]!.commands[1]!;
    expect(setCmd.primary).toBe("яркость на {N}");
    expect(setCmd.variants).toEqual(["яркость на {N}", "установи яркость {N}"]);
  });

  it("T60.F: shows the program slot as {программа} / {app}, never a sample name, and finds it by that word", () => {
    const ruWord = (k: string) => (k === "commands.slot_app" ? "программа" : k);
    expect(formatCommandPattern("громче в {app}", SYNTHETIC_TABLE, appSlotToken(ruWord))).toBe("громче в {программа}");
    expect(formatCommandPattern("louder in {app}", SYNTHETIC_TABLE, appSlotToken((k) => (k === "commands.slot_app" ? "app" : k)))).toBe("louder in {app}");
    const groups = buildCommandGroups(ru as VoiceTable, VOICE_HELP_CATEGORIES, {}, ruWord as never);
    const all = groups.flatMap((g) => g.commands).flatMap((c) => c.variants);
    expect(all).toContain("громче в {программа}");
    expect(all.some((v) => /калькулятор/i.test(v) && v.includes("громче"))).toBe(false);
    const found = filterCommandGroups(groups, "all", "громк").flatMap((g) => g.commands).flatMap((c) => c.variants);
    expect(found.some((v) => v.includes("{программа}"))).toBe(true);
    const byWord = filterCommandGroups(groups, "all", "программа").flatMap((g) => g.commands);
    expect(byWord.length).toBeGreaterThan(0);
  });

  it("searches across all synonym variants and supports group filtering", () => {
    const groups = buildCommandGroups(SYNTHETIC_TABLE, SYNTHETIC_CATS, {}, (k) => k);

    const bySynonym = filterCommandGroups(groups, "all", "экран ярче");
    expect(bySynonym).toHaveLength(1);
    expect(bySynonym[0]!.commands).toHaveLength(1);
    expect(bySynonym[0]!.commands[0]!.primary).toBe("ярче");

    const byMediaChip = filterCommandGroups(groups, "media", "");
    expect(byMediaChip).toHaveLength(1);
    expect(byMediaChip[0]!.id).toBe("media");

    const miss = filterCommandGroups(groups, "media", "ярче");
    expect(miss).toHaveLength(0);
  });

  it("groups real ru/en voice tables into fewer commands than raw intents and preserves {N}", () => {
    for (const table of [ru as VoiceTable, en as VoiceTable]) {
      const groups = buildCommandGroups(table, VOICE_HELP_CATEGORIES, {}, (k) => k);
      expect(groups.length).toBe(VOICE_HELP_CATEGORIES.length);
      const allCommands = groups.flatMap((g) => g.commands);
      expect(allCommands.some((c) => c.variants.some((v) => v.includes("{N}")))).toBe(true);
      expect(allCommands.some((c) => c.variants.length > 1)).toBe(true);
    }
  });

  it("truncates groups > 8 in All mode without search and expands on chip, search or toggle", () => {
    const makeList = (n: number): CommandEntry[] =>
      Array.from({ length: n }, (_, i) => ({
        id: `cmd-${i}`,
        tool: "test",
        primary: `cmd ${i}`,
        variants: [`cmd ${i}`],
        isInstant: true,
      }));

    const long = makeList(12);
    const collapsed = sliceGroupCommands(long, {
      selectedGroupId: "all",
      query: "",
      isGroupExpanded: false,
    });
    expect(collapsed.commands).toHaveLength(COMMAND_GROUP_COLLAPSE_LIMIT);
    expect(collapsed.hiddenCount).toBe(12 - 8);
    expect(collapsed.canToggle).toBe(true);
    expect(collapsed.isExpanded).toBe(false);

    const expanded = sliceGroupCommands(long, {
      selectedGroupId: "all",
      query: "",
      isGroupExpanded: true,
    });
    expect(expanded.commands).toHaveLength(12);
    expect(expanded.hiddenCount).toBe(0);
    expect(expanded.canToggle).toBe(true);
    expect(expanded.isExpanded).toBe(true);

    const byChip = sliceGroupCommands(long, {
      selectedGroupId: "system",
      query: "",
      isGroupExpanded: false,
    });
    expect(byChip.commands).toHaveLength(12);
    expect(byChip.canToggle).toBe(false);

    const bySearch = sliceGroupCommands(long, {
      selectedGroupId: "all",
      query: "cmd",
      isGroupExpanded: false,
    });
    expect(bySearch.commands).toHaveLength(12);
    expect(bySearch.canToggle).toBe(false);

    const short = makeList(8);
    const shortView = sliceGroupCommands(short, {
      selectedGroupId: "all",
      query: "",
      isGroupExpanded: false,
    });
    expect(shortView.commands).toHaveLength(8);
    expect(shortView.hiddenCount).toBe(0);
    expect(shortView.canToggle).toBe(false);
  });
});
