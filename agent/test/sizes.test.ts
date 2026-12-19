import { afterEach, describe, expect, it } from "vitest";
import { gbText, sizeNumber, setLanguage } from "@aisana/shared";
import { downloadingText, enableLabel } from "../src/tabs/downloadEta";

afterEach(() => setLanguage("en"));

const GB = 1e9;

describe("sizes follow the language of the interface", () => {
  it("writes a comma in Russian and a dot in English", () => {
    setLanguage("ru");
    expect([gbText(3.6 * GB), gbText(0.14 * GB), sizeNumber(1.5, 1)]).toEqual(["3,6 ГБ", "0,14 ГБ", "1,5"]);
    expect(enableLabel({ remainingBytes: 3.6 * GB }, "")).toContain("3,6 ГБ");
    setLanguage("en");
    expect([gbText(3.6 * GB), gbText(0.14 * GB), sizeNumber(1.5, 1)]).toEqual(["3.6 GB", "0.14 GB", "1.5"]);
    expect(enableLabel({ remainingBytes: 3.6 * GB }, "")).toContain("3.6 GB");
  });

  it("shows what is downloading now, with its language", () => {
    const progress = { done: 0.12 * GB, total: 0.19 * GB, langs: ["en"] };
    setLanguage("ru");
    expect(downloadingText(progress, "3,8")).toBe("0,12 из 0,19 ГБ · English");
    expect(downloadingText({ done: 3.6 * GB, total: 3.8 * GB }, "3,8")).toBe("3,6 из 3,8 ГБ");
    setLanguage("en");
    expect(downloadingText(progress, "3.8")).toBe("0.12 of 0.19 GB · English");
    // Not counted yet: the size of the whole package.
    expect(downloadingText({ done: 0, total: 0 }, "3.8")).toBe("0.0 of 3.8 GB");
  });
});
