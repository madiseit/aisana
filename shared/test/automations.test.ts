import { describe, expect, test } from "vitest";
import {
  buildExampleDraft,
  canShowMissedResult,
  clampVolume,
  formatAutomationPhrase,
  formatDaysPhrase,
  isAutomationUnsupported,
  MAX_AUTOMATION_STEPS,
  MAX_AUTOMATION_TEXT,
  MAX_AUTOMATION_VOLUME,
  normalizeDraftForSave,
  validateAutomationDraft,
  type AutomationDraft,
} from "../src";

describe("M75 automations model & phrase builder", () => {
  test("Russian day cases and lowercase verb after colon (owner correction #1)", () => {
    expect(formatDaysPhrase([1, 2, 3, 4, 5, 6, 7], "ru")).toBe("Каждый день");
    expect(formatDaysPhrase([1, 2, 3, 4, 5], "ru")).toBe("По будням");
    expect(formatDaysPhrase([6, 7], "ru")).toBe("По выходным");
    expect(formatDaysPhrase([1], "ru")).toBe("По понедельникам");
    expect(formatDaysPhrase([1, 3], "ru")).toBe("По понедельникам и средам");
    expect(formatDaysPhrase([1, 3, 5], "ru")).toBe("По понедельникам, средам и пятницам");

    const draft: AutomationDraft = {
      name: "",
      on: true,
      trigger: { type: "time", at: "09:00", days: [1, 2, 3, 4, 5, 6, 7] },
      steps: [
        { do: "open_app", app: "Outlook" },
        { do: "say", what: "weather" },
      ],
    };
    expect(formatAutomationPhrase(draft, { language: "ru" })).toBe(
      "Каждый день в 9:00: открыть Outlook и сказать погоду",
    );
    expect(formatAutomationPhrase(draft, { language: "en" })).toBe(
      "Every day at 9:00: open Outlook and say the weather",
    );
    expect(formatAutomationPhrase(draft, { language: "de" })).toBe(
      "Jeden Tag um 9:00: Outlook öffnen und Wetter ansagen",
    );
    expect(formatAutomationPhrase(draft, { language: "ar" })).toBe(
      "كل يوم الساعة 9:00: فتح Outlook وقول الطقس",
    );
  });

  test("missed result only allowed for time and calendar, never headphones (owner correction #2)", () => {
    expect(canShowMissedResult({ type: "time", at: "09:00", days: [1] })).toBe(true);
    expect(canShowMissedResult({ type: "calendar", edge: "end", offsetMin: 0 })).toBe(true);
    expect(canShowMissedResult({ type: "audio", deviceId: "d1", deviceName: "Sony" })).toBe(false);
  });

  test("limits: up to 5 steps, volume 0..60, text up to 200 chars", () => {
    expect(clampVolume(-5)).toBe(0);
    expect(clampVolume(85)).toBe(MAX_AUTOMATION_VOLUME);
    expect(clampVolume(35)).toBe(35);

    const tooMany: AutomationDraft = {
      name: "",
      on: true,
      trigger: { type: "time", at: "09:00", days: [1, 2, 3, 4, 5] },
      steps: Array.from({ length: MAX_AUTOMATION_STEPS + 1 }, () => ({ do: "music_play" as const })),
    };
    expect(validateAutomationDraft(tooMany).map((e) => e.code)).toContain("too_many_steps");

    const badVol: AutomationDraft = {
      name: "",
      on: true,
      trigger: { type: "time", at: "09:00", days: [1] },
      steps: [{ do: "volume", level: 65 }],
    };
    expect(validateAutomationDraft(badVol).map((e) => e.code)).toContain("bad_volume");

    const longText: AutomationDraft = {
      name: "",
      on: true,
      trigger: { type: "time", at: "09:00", days: [1] },
      steps: [{ do: "remind", text: "a".repeat(MAX_AUTOMATION_TEXT + 1) }],
    };
    expect(validateAutomationDraft(longText).map((e) => e.code)).toContain("text_too_long");

    const normalized = normalizeDraftForSave(tooMany);
    expect(normalized.steps).toHaveLength(MAX_AUTOMATION_STEPS);
  });

  test("unknown trigger or step marks item unsupported without losing data", () => {
    expect(
      isAutomationUnsupported({
        trigger: { type: "future_sensor" },
        steps: [{ do: "music_play" }],
      }),
    ).toBe(true);
    expect(
      isAutomationUnsupported({
        trigger: { type: "time", at: "09:00", days: [1] },
        steps: [{ do: "future_action" }],
      }),
    ).toBe(true);
    expect(isAutomationUnsupported(buildExampleDraft("morning", "ru"))).toBe(false);
  });

  test("three owner examples produce valid phrases without jargon", () => {
    for (const id of ["morning", "headphones", "meeting"] as const) {
      const draft = buildExampleDraft(id, "ru", {
        mailApp: "Outlook",
        headphones: { id: "hp1", name: "Sony WH-1000XM5" },
      });
      expect(validateAutomationDraft(draft)).toEqual([]);
      const phrase = formatAutomationPhrase(draft, { language: "ru" });
      expect(phrase).not.toMatch(/триггер|услови|действи/i);
    }
  });
});
