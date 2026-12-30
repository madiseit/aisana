// M38 (0.74.0): the new voice tools in "What can you say".
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { createElement, type FunctionComponent } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { LANGUAGES, setLanguage, t, type VoiceStatus } from "@aisana/shared";
import { enableLabel } from "../src/tabs/downloadEta";
import VoiceSection from "../src/tabs/VoiceSection";
import { resolveTarget } from "../src/App";
import { onShowVoiceCommands, showVoiceCommands } from "../src/tabs/showVoiceCommands";
import { VOICE_COMMAND_GROUPS } from "../src/tabs/voiceCommandsData";

/** The comparison of the phrase table: lower case, letters, marks and digits only. */
const plain = (s: string) => s.toLowerCase().replace(/[^\p{L}\p{M}\p{N}{}]+/gu, "");

describe("T38.2 new voice tools", () => {
  it("shows examples that the phrase table of their language understands", () => {
    const examples = VOICE_COMMAND_GROUPS.flatMap((g) => g.examples).filter((e) => e.key?.startsWith("m38."));
    expect(examples.map((e) => e.tool).sort()).toEqual(["help", "media", "mic", "read_aloud", "window", "window"]);
    for (const lang of LANGUAGES) {
      setLanguage(lang);
      const table = JSON.parse(readFileSync(resolve(__dirname, `../../shared/voice/${lang}.json`), "utf-8"));
      for (const example of examples) {
        const phrase = t(example.key!);
        // M51: `{v:group}` is each verb of the group.
        const expand = (p: string): string[] => {
          const m = p.match(/\{v:([a-z_]+)\}/);
          return m ? (table.verbs[m[1]!] as string[]).flatMap((w) => expand(p.replace(m[0], w))) : [p];
        };
        const patterns: string[] = table.intents.filter((i: { tool: string }) => i.tool === example.tool).flatMap((i: { patterns: string[] }) => i.patterns.flatMap(expand));
        expect(patterns.map(plain), `${lang}: ${phrase}`).toContain(plain(phrase.replace("30", "{n}")));
      }
    }
  });

  it("opens the voice page and brings the list into view, also when it appears later", () => {
    expect(resolveTarget("voice-commands")).toEqual({ tab: "talk", modal: "commands" });
    const first = vi.fn();
    showVoiceCommands();
    const stop = onShowVoiceCommands(first);
    expect(first).toHaveBeenCalledTimes(1);
    showVoiceCommands();
    expect(first).toHaveBeenCalledTimes(2);
    stop();
    // Nothing is left over for a list that appears after the request was served.
    const later = vi.fn();
    onShowVoiceCommands(later)();
    expect(later).not.toHaveBeenCalled();
  });
});

describe("T38.4 a paused download", () => {
  const status: VoiceStatus = { state: "off", hardware: { ramGb: 16 }, model: "standard", downloadGb: 4.1, hotkey: ["ctrl", "alt", "space"], keepLoaded: false, unloadAfterMin: 10, speak: false, speechPercent: 105, phoneButton: true, smart: { ready: false, leftBytes: 0 }, mics: [], suggestLight: false, lightStt: false, suggestLightStt: false, autoLightStt: false };
  const section = VoiceSection as FunctionComponent<{ initialStatus: VoiceStatus }>;

  it("offers to go on with what is left instead of the whole size", () => {
    setLanguage("ru");
    expect(enableLabel({ remainingBytes: 1_234_000_000 }, "4.1")).toBe("Продолжить (осталось 1,2 ГБ)");
    expect(enableLabel({ remainingBytes: 3 }, "4.1")).toContain("0,1");
    expect(enableLabel({}, "4.1")).toContain("4.1");
    const paused = renderToStaticMarkup(createElement(section, { initialStatus: { ...status, remainingBytes: 1_234_000_000 } }));
    expect(paused).toContain("Продолжить (осталось 1,2 ГБ)");
    expect(renderToStaticMarkup(createElement(section, { initialStatus: status }))).not.toContain("Продолжить (осталось");
  });
});
