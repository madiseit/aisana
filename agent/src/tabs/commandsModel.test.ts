import { describe, expect, it } from "vitest";
import ru from "../../../shared/voice/ru.json";
import en from "../../../shared/voice/en.json";
import { VOICE_HELP_CATEGORIES, type VoiceTable } from "./VoiceHelp";
import { buildCommandGroups, filterCommandGroups, formatCommandPattern } from "./commandsModel";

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
});
