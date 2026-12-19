import { afterEach, describe, expect, it } from "vitest";
import { setLanguage } from "@aisana/shared";
import { speechDeleteBlock, speechDeleteText } from "../src/tabs/SpeechLanguages";
import { downloadingText } from "../src/tabs/downloadEta";

afterEach(() => setLanguage("en"));

const GB = 1e9;

describe("T58.1: delete a downloaded language of speech", () => {
  it("asks with the language and the size the download shows", () => {
    setLanguage("ru");
    expect(speechDeleteText("en", 0.19 * GB)).toBe("Удалить распознавание для English? Освободится 0,19 ГБ.");
    setLanguage("en");
    expect(speechDeleteText("ru", 0.14 * GB)).toContain("0.14 GB");
  });

  it("is blocked while another chosen language needs the same files, or while the recognition starts", () => {
    setLanguage("ru");
    const both = { state: "ready" as const, speechLangs: ["ru", "kk"], speechFiles: { ru: 0, kk: 0 } };
    expect(speechDeleteBlock("ru", both)).toContain("Қазақша");
    const alone = { state: "ready" as const, speechLangs: ["ru", "en"], speechFiles: { ru: 0.14 * GB, en: 0.19 * GB } };
    expect([speechDeleteBlock("ru", alone), speechDeleteBlock("en", alone)]).toEqual([null, null]);
    expect(speechDeleteBlock("en", { ...alone, state: "loading" })).toMatch(/запускается/);
  });

  it("the download after a delete names only that language", () => {
    setLanguage("ru");
    expect(downloadingText({ done: 0.12 * GB, total: 0.19 * GB, langs: ["en"] }, "0,19")).toBe("0,12 из 0,19 ГБ · English");
  });
});
