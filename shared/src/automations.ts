import { getLanguage, translate, type Language } from "./i18n";

/** M75 (DATA_MODEL.md §25, D-66): schedules and event automations. */
export const MAX_AUTOMATIONS = 50;
export const MAX_AUTOMATION_NAME = 80;
export const MAX_AUTOMATION_STEPS = 5;
export const MIN_AUTOMATION_VOLUME = 0;
export const MAX_AUTOMATION_VOLUME = 60;
export const MAX_AUTOMATION_TEXT = 200;
export const MIN_CALENDAR_OFFSET = -60;
export const MAX_CALENDAR_OFFSET = 120;

export type AutomationTrigger =
  | { type: "time"; at: string; days: number[] }
  | { type: "audio"; deviceId: string; deviceName: string }
  | { type: "calendar"; edge: "start" | "end"; offsetMin: number; match?: string; once?: boolean };

export type AutomationStep =
  | { do: "open_app"; app: string }
  | { do: "mode"; modeId: string }
  | { do: "music_play" }
  | { do: "volume"; level: number }
  | { do: "say"; what: "weather" | "brief" | "text"; text?: string }
  | { do: "remind"; text: string };

/** Unrecognized trigger or step read from disk (kept intact, marked unsupported in the UI). */
export type RawAutomationTrigger = AutomationTrigger | { type: string; [key: string]: unknown };
export type RawAutomationStep = AutomationStep | { do: string; [key: string]: unknown };

export type AutomationResult = "done" | "missed" | "failed";

export interface AutomationLast {
  key: string;
  at: string;
  result: AutomationResult;
  /** 1-based step number (1..5) that failed, when result === "failed" (DATA_MODEL.md §25). */
  step?: number;
}

export interface Automation {
  id: string;
  name: string;
  on: boolean;
  createdAt: string;
  trigger: AutomationTrigger;
  steps: AutomationStep[];
  last?: AutomationLast;
  /** Set when reading an older/newer file containing an unknown trigger or step type. */
  unsupported?: boolean;
  /** T78.9: restored from a backup of another PC and not looked at yet: off until it is saved or switched on. */
  check?: boolean;
}

export interface AutomationDraft {
  id?: string;
  name: string;
  on: boolean;
  trigger: AutomationTrigger;
  steps: AutomationStep[];
}

export interface AutomationFile {
  version: 1;
  items: Automation[];
}

/** utomation_options: the lists of the editor. Protected programs are not offered. */
export interface AutomationOptions {
  apps: { id: string; name: string }[];
  modes: { id: string; name: string }[];
  audio: { id: string; name: string; connected: boolean }[];
  calendar: boolean;
}

export type AutomationValidationError =
  | { code: "name_too_long" }
  | { code: "bad_time" }
  | { code: "no_days" }
  | { code: "missing_audio" }
  | { code: "bad_offset" }
  | { code: "no_steps" }
  | { code: "too_many_steps" }
  | { code: "missing_app"; stepIndex: number }
  | { code: "missing_mode"; stepIndex: number }
  | { code: "bad_volume"; stepIndex: number }
  | { code: "empty_text"; stepIndex: number }
  | { code: "text_too_long"; stepIndex: number };

const KNOWN_TRIGGER_TYPES = new Set(["time", "audio", "calendar"]);
const KNOWN_STEP_DOS = new Set(["open_app", "mode", "music_play", "volume", "say", "remind"]);
const HHMM_RE = /^([01]\d|2[0-3]):([0-5]\d)$/;

export function isKnownTrigger(trigger: RawAutomationTrigger): trigger is AutomationTrigger {
  return Boolean(trigger && typeof trigger === "object" && KNOWN_TRIGGER_TYPES.has(trigger.type));
}

export function isKnownStep(step: RawAutomationStep): step is AutomationStep {
  return Boolean(step && typeof step === "object" && KNOWN_STEP_DOS.has(step.do));
}

export function isAutomationUnsupported(item: {
  trigger: RawAutomationTrigger;
  steps: RawAutomationStep[];
  unsupported?: boolean;
}): boolean {
  if (item.unsupported) return true;
  if (!isKnownTrigger(item.trigger)) return true;
  return item.steps.some((s) => !isKnownStep(s));
}

/** Normalizes and clamps days to unique sorted numbers 1 (Mon) .. 7 (Sun). */
export function normalizeDays(days: readonly number[]): number[] {
  const seen = new Set<number>();
  for (const d of days) {
    if (Number.isInteger(d) && d >= 1 && d <= 7) seen.add(d);
  }
  return [...seen].sort((a, b) => a - b);
}

export function clampVolume(level: number): number {
  if (!Number.isFinite(level)) return MIN_AUTOMATION_VOLUME;
  return Math.max(MIN_AUTOMATION_VOLUME, Math.min(MAX_AUTOMATION_VOLUME, Math.round(level)));
}

export function clampCalendarOffset(offsetMin: number): number {
  if (!Number.isFinite(offsetMin)) return 0;
  return Math.max(MIN_CALENDAR_OFFSET, Math.min(MAX_CALENDAR_OFFSET, Math.round(offsetMin)));
}

export function validateAutomationDraft(draft: AutomationDraft): AutomationValidationError[] {
  const errors: AutomationValidationError[] = [];
  if (draft.name.length > MAX_AUTOMATION_NAME) {
    errors.push({ code: "name_too_long" });
  }
  if (draft.trigger.type === "time") {
    if (!HHMM_RE.test(draft.trigger.at.trim())) errors.push({ code: "bad_time" });
    if (normalizeDays(draft.trigger.days).length === 0) errors.push({ code: "no_days" });
  } else if (draft.trigger.type === "audio") {
    if (!draft.trigger.deviceId.trim() && !draft.trigger.deviceName.trim()) {
      errors.push({ code: "missing_audio" });
    }
  } else if (draft.trigger.type === "calendar") {
    const off = draft.trigger.offsetMin;
    if (!Number.isFinite(off) || off < MIN_CALENDAR_OFFSET || off > MAX_CALENDAR_OFFSET) {
      errors.push({ code: "bad_offset" });
    }
  }

  if (draft.steps.length === 0) {
    errors.push({ code: "no_steps" });
  } else if (draft.steps.length > MAX_AUTOMATION_STEPS) {
    errors.push({ code: "too_many_steps" });
  }

  draft.steps.forEach((step, stepIndex) => {
    if (step.do === "open_app") {
      if (!step.app.trim()) errors.push({ code: "missing_app", stepIndex });
    } else if (step.do === "mode") {
      if (!step.modeId.trim()) errors.push({ code: "missing_mode", stepIndex });
    } else if (step.do === "volume") {
      if (!Number.isFinite(step.level) || step.level < MIN_AUTOMATION_VOLUME || step.level > MAX_AUTOMATION_VOLUME) {
        errors.push({ code: "bad_volume", stepIndex });
      }
    } else if (step.do === "say") {
      if (step.what === "text") {
        const len = (step.text ?? "").trim().length;
        if (len === 0) errors.push({ code: "empty_text", stepIndex });
        else if ((step.text ?? "").length > MAX_AUTOMATION_TEXT) errors.push({ code: "text_too_long", stepIndex });
      }
    } else if (step.do === "remind") {
      const len = step.text.trim().length;
      if (len === 0) errors.push({ code: "empty_text", stepIndex });
      else if (step.text.length > MAX_AUTOMATION_TEXT) errors.push({ code: "text_too_long", stepIndex });
    }
  });

  return errors;
}

/** "missed" ("PC was off") only applies to time and calendar triggers, never headphones. */
export function canShowMissedResult(trigger: AutomationTrigger | RawAutomationTrigger): boolean {
  return trigger.type === "time" || trigger.type === "calendar";
}

export interface AutomationPhraseContext {
  language?: Language;
  /** Optional lookup from modeId to human-readable mode name. */
  modeName?: (modeId: string) => string;
  /** Optional lookup from app identifier to display label. */
  appName?: (app: string) => string;
}

function joinNaturalList(items: readonly string[], lang: Language): string {
  if (items.length === 0) return "";
  if (items.length === 1) return items[0]!;
  if (items.length === 2) {
    return translate(lang, "sched.list_pair", { a: items[0]!, b: items[1]! });
  }
  const head = items.slice(0, -1).join(translate(lang, "sched.list_sep"));
  return translate(lang, "sched.list_pair", { a: head, b: items[items.length - 1]! });
}

function formatTimeDisplay(hhmm: string): string {
  const m = /^(\d{1,2}):(\d{2})$/.exec(hhmm.trim());
  if (!m) return hhmm;
  return `${Number(m[1])}:${m[2]}`;
}

export function formatDaysPhrase(days: readonly number[], lang: Language = getLanguage()): string {
  const clean = normalizeDays(days);
  if (clean.length === 0) return translate(lang, "sched.days_none");
  if (clean.length === 7) return translate(lang, "sched.days_every");
  if (clean.length === 5 && clean[0] === 1 && clean[4] === 5) return translate(lang, "sched.days_weekdays");
  if (clean.length === 2 && clean[0] === 6 && clean[1] === 7) return translate(lang, "sched.days_weekends");

  const dayKey = (d: number) => `sched.day_phrase.${d}` as Parameters<typeof translate>[1];
  const labels = clean.map((d) => translate(lang, dayKey(d)));
  if (labels.length === 1) {
    return translate(lang, "sched.days_single", { day: labels[0]! });
  }
  return translate(lang, "sched.days_multi", { days: joinNaturalList(labels, lang) });
}

export function formatTriggerPhrase(trigger: AutomationTrigger, lang: Language = getLanguage()): string {
  if (trigger.type === "time") {
    const time = formatTimeDisplay(trigger.at);
    const clean = normalizeDays(trigger.days);
    if (clean.length === 7) return translate(lang, "sched.when_every_day_at", { time });
    if (clean.length === 5 && clean[0] === 1 && clean[4] === 5) {
      return translate(lang, "sched.when_weekdays_at", { time });
    }
    if (clean.length === 2 && clean[0] === 6 && clean[1] === 7) {
      return translate(lang, "sched.when_weekends_at", { time });
    }
    if (clean.length === 0) {
      return translate(lang, "sched.when_at_only", { time });
    }
    const dayPhrase = formatDaysPhrase(clean, lang);
    return translate(lang, "sched.when_days_at", { days: dayPhrase, time });
  }

  if (trigger.type === "audio") {
    const device = trigger.deviceName.trim() || trigger.deviceId.trim();
    return device
      ? translate(lang, "sched.when_audio_device", { device })
      : translate(lang, "sched.when_audio_any");
  }

  // calendar
  const match = trigger.match?.trim();
  const off = clampCalendarOffset(trigger.offsetMin);
  let base: string;
  if (trigger.edge === "start") {
    if (off < 0) base = translate(lang, "sched.when_cal_before_start", { min: Math.abs(off) });
    else if (off > 0) base = translate(lang, "sched.when_cal_after_start", { min: off });
    else base = translate(lang, "sched.when_cal_start");
  } else {
    if (off < 0) base = translate(lang, "sched.when_cal_before_end", { min: Math.abs(off) });
    else if (off > 0) base = translate(lang, "sched.when_cal_after_end", { min: off });
    else base = translate(lang, "sched.when_cal_end");
  }
  if (match) {
    base = translate(lang, "sched.when_cal_match", { base, match });
  }
  return base;
}

/** Lowercase-initial step phrase used after the colon in `"When: step 1 and step 2"`. */
export function formatStepPhrase(step: AutomationStep, ctx: AutomationPhraseContext = {}): string {
  const lang = ctx.language ?? getLanguage();
  switch (step.do) {
    case "open_app": {
      const app = (ctx.appName ? ctx.appName(step.app) : step.app).trim();
      return app ? translate(lang, "sched.do_open_app", { app }) : translate(lang, "sched.do_open_app_empty");
    }
    case "mode": {
      const mode = (ctx.modeName ? ctx.modeName(step.modeId) : step.modeId).trim();
      return mode ? translate(lang, "sched.do_mode", { mode }) : translate(lang, "sched.do_mode_empty");
    }
    case "music_play":
      return translate(lang, "sched.do_music_play");
    case "volume":
      return translate(lang, "sched.do_volume", { level: clampVolume(step.level) });
    case "say": {
      if (step.what === "weather") return translate(lang, "sched.do_say_weather");
      if (step.what === "brief") return translate(lang, "sched.do_say_brief");
      const text = (step.text ?? "").trim();
      return text ? translate(lang, "sched.do_say_text", { text }) : translate(lang, "sched.do_say_text_empty");
    }
    case "remind": {
      const text = step.text.trim();
      return text ? translate(lang, "sched.do_remind", { text }) : translate(lang, "sched.do_remind_empty");
    }
  }
}

export function formatStepsPhrase(steps: readonly AutomationStep[], ctx: AutomationPhraseContext = {}): string {
  const lang = ctx.language ?? getLanguage();
  if (steps.length === 0) return translate(lang, "sched.do_empty");
  return joinNaturalList(
    steps.map((s) => formatStepPhrase(s, ctx)),
    lang,
  );
}

/**
 * Single phrase builder used in the list row, editor preview, and Talk card:
 * e.g. `"Каждый день в 9:00: открыть Outlook и сказать погоду"` (lowercase after colon).
 */
export function formatAutomationPhrase(
  item: Pick<AutomationDraft, "trigger" | "steps">,
  ctx: AutomationPhraseContext = {},
): string {
  const lang = ctx.language ?? getLanguage();
  const when = formatTriggerPhrase(item.trigger, lang);
  const what = formatStepsPhrase(item.steps, ctx);
  return translate(lang, "sched.full_phrase", { when, what });
}

export function createEmptyScheduleDraft(trigger: AutomationTrigger = { type: "time", at: "09:00", days: [1, 2, 3, 4, 5, 6, 7] }): AutomationDraft {
  return {
    name: "",
    on: true,
    trigger,
    steps: [{ do: "open_app", app: "" }],
  };
}

export type ScheduleExampleId = "morning" | "headphones" | "meeting";

export function buildExampleDraft(
  id: ScheduleExampleId,
  lang: Language = getLanguage(),
  defaults?: { mailApp?: string; headphones?: { id: string; name: string } },
): AutomationDraft {
  switch (id) {
    case "morning":
      return {
        name: "",
        on: true,
        trigger: { type: "time", at: "09:00", days: [1, 2, 3, 4, 5, 6, 7] },
        steps: [
          { do: "open_app", app: defaults?.mailApp ?? "Microsoft Outlook" },
          { do: "say", what: "weather" },
        ],
      };
    case "headphones":
      return {
        name: "",
        on: true,
        trigger: {
          type: "audio",
          deviceId: defaults?.headphones?.id ?? "",
          deviceName: defaults?.headphones?.name ?? "",
        },
        steps: [{ do: "music_play" }],
      };
    case "meeting":
      return {
        name: "",
        on: true,
        trigger: { type: "calendar", edge: "end", offsetMin: 0 },
        steps: [{ do: "remind", text: translate(lang, "sched.example_meeting_remind_text") }],
      };
  }
}

export function normalizeDraftForSave(draft: AutomationDraft): AutomationDraft {
  const trigger: AutomationTrigger =
    draft.trigger.type === "time"
      ? { type: "time", at: draft.trigger.at.trim(), days: normalizeDays(draft.trigger.days) }
      : draft.trigger.type === "audio"
        ? { type: "audio", deviceId: draft.trigger.deviceId.trim(), deviceName: draft.trigger.deviceName.trim() }
        : {
            type: "calendar",
            edge: draft.trigger.edge,
            offsetMin: clampCalendarOffset(draft.trigger.offsetMin),
            ...(draft.trigger.match?.trim() ? { match: draft.trigger.match.trim() } : {}),
            ...(draft.trigger.once ? { once: true } : {}),
          };

  const steps: AutomationStep[] = draft.steps.slice(0, MAX_AUTOMATION_STEPS).map((step) => {
    if (step.do === "volume") return { do: "volume", level: clampVolume(step.level) };
    if (step.do === "say") {
      return step.what === "text"
        ? { do: "say", what: "text", text: (step.text ?? "").trim().slice(0, MAX_AUTOMATION_TEXT) }
        : { do: "say", what: step.what };
    }
    if (step.do === "remind") {
      return { do: "remind", text: step.text.trim().slice(0, MAX_AUTOMATION_TEXT) };
    }
    if (step.do === "open_app") {
      return { do: "open_app", app: step.app.trim() };
    }
    if (step.do === "mode") {
      return { do: "mode", modeId: step.modeId.trim() };
    }
    return { do: "music_play" };
  });

  return {
    ...(draft.id ? { id: draft.id } : {}),
    name: draft.name.trim().slice(0, MAX_AUTOMATION_NAME),
    on: draft.on,
    trigger,
    steps,
  };
}
