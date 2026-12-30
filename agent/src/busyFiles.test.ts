import { describe, expect, it } from "vitest";
import { busyLine } from "./busyFiles";

describe("T77.8: what a page says while a file is held", () => {
  it("replaces the deck page while the buttons or the actions are not read", () => {
    for (const file of ["layout.json", "actions.json"]) {
      expect(busyLine("deck", [file])).toEqual({ line: "files.busy_deck", instead: true });
      expect(busyLine("settings", [file])).toBeNull();
    }
  });

  it("says the settings line everywhere and replaces the pages that edit them", () => {
    expect(busyLine("settings", ["config.json"])).toEqual({ line: "files.busy_settings", instead: true });
    expect(busyLine("deck", ["config.json"])).toEqual({ line: "files.busy_settings", instead: true });
    expect(busyLine("talk", ["config.json"])).toEqual({ line: "files.busy_settings", instead: false });
  });

  it("says nothing when every file is read", () => {
    expect(busyLine("deck", [])).toBeNull();
  });
});
