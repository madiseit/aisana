import { describe, expect, it } from "vitest";
import { setLanguage } from "@aisana/shared";
import { formatDateTime, formatShortDate } from "./formatDate";

describe("formatDate", () => {
  it("formats short dates without numeric ISO or dot formats", () => {
    setLanguage("ru");
    expect(formatShortDate("2026-12-21")).toBe("21 дек.");
    expect(formatShortDate("22.12.2026")).toBe("22 дек.");
  });

  it("formats today, yesterday, tomorrow, and other dates without seconds", () => {
    setLanguage("ru");
    const now = new Date(2026, 11, 22, 12, 0, 0);
    expect(formatDateTime(new Date(2026, 11, 22, 1, 16, 45), now)).toBe("сегодня в 01:16");
    expect(formatDateTime(new Date(2026, 11, 21, 18, 40, 12), now)).toBe("вчера в 18:40");
    expect(formatDateTime(new Date(2026, 11, 23, 9, 5, 0), now)).toBe("завтра в 09:05");
    expect(formatDateTime("2026-12-10T14:05:30", now)).toBe("10 дек., 14:05");
  });
});
