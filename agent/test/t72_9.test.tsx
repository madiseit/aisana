// T72.9: the size of the wake word download is shown only when the manifest knows it.
import { describe, expect, it } from "vitest";
import { setLanguage, type WakeStatus } from "@aisana/shared";
import { wakeStateText } from "../src/tabs/WakeWordBlock";

const base: WakeStatus = { enabled: false, sensitivity: "medium", installed: false, state: "off", reason: null, percent: null, heard: 0, testing: false, silent: false };

describe("wake word download size (T72.9)", () => {
  it("says how much is downloaded when the size is known", () => {
    setLanguage("ru");
    expect(wakeStateText({ ...base, size: 36_880_000 })).toContain("37");
  });
  it("says nothing about a size that is not known, instead of 0 MB", () => {
    setLanguage("ru");
    expect(wakeStateText(base)).toBeNull();
    expect(wakeStateText({ ...base, size: 0 })).toBeNull();
  });
});