import { describe, expect, test } from "vitest";
import { shownWallpaper, storedWallpaper, type ShownWallpaper } from "./wallpapers";

describe("T77.14: the wallpaper of the Glass theme is kept", () => {
  test("each of the five is written by its old name and shown as it was chosen", () => {
    const chosen: ShownWallpaper[] = ["interior", "morning", "water", "linen", "album"];
    // The names `validate.rs` takes (its test `t7714_the_stored_wallpapers_are_taken`).
    expect(chosen.map(storedWallpaper)).toEqual(["aurora", "sunset", "ocean", "graphite", "album"]);
    expect(chosen.map((w) => shownWallpaper(storedWallpaper(w)))).toEqual(chosen);
    expect(shownWallpaper(undefined)).toBe("interior");
  });
});
