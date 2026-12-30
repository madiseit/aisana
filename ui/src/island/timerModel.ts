import { t, type IslandVoiceState, type VoiceTimer } from "@aisana/shared";

/** Maximum timer rows shown in the expanded island list (DESIGN §14.17). */
export const MAX_ISLAND_TIMER_ROWS = 4;

/** Seconds remaining threshold where digits turn accent color (DESIGN §14.17: "less than 10 s"). */
export const TIMER_SOON_SEC = 10;

/** Sort timers by end timestamp ascending (matching PROTOCOL §11). */
export function sortTimers(timers: readonly VoiceTimer[]): VoiceTimer[] {
  return [...timers].sort((a, b) => a.endsAt - b.endsAt);
}

/** Remaining whole seconds (rounded up, clamped at 0). */
export function timerLeftSec(timer: VoiceTimer, nowMs: number): number {
  if (timer.done) return 0;
  return Math.max(0, Math.ceil((timer.endsAt - nowMs) / 1000));
}

/** Format remaining time: `MM:SS` below 1 h, `H:MM:SS` from 1 h up (DESIGN §14.17). */
export function formatTimerLeft(endsAt: number, nowMs: number): string {
  const total = Math.max(0, Math.ceil((endsAt - nowMs) / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const mm = String(m).padStart(2, "0");
  const ss = String(s).padStart(2, "0");
  return h > 0 ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
}

/** True when less than 10 seconds remain (digits colored with `--accent`). */
export function isTimerSoon(timer: VoiceTimer, nowMs: number): boolean {
  if (timer.done) return false;
  const left = timerLeftSec(timer, nowMs);
  return left > 0 && left < TIMER_SOON_SEC;
}

/** Remaining ratio 0..1 for the 2 px Home hairline progress bar. */
export function timerRemainingRatio(timer: VoiceTimer, nowMs: number): number {
  if (timer.done || timer.totalSec <= 0) return 0;
  const leftMs = Math.max(0, timer.endsAt - nowMs);
  return Math.max(0, Math.min(1, leftMs / (timer.totalSec * 1000)));
}

/** Visible label of a timer (falls back to localized "Timer"). */
export function timerLabel(timer: VoiceTimer): string {
  const trimmed = timer.label?.trim();
  return trimmed && trimmed.length > 0 ? trimmed : t("timer.default_label");
}

/** Text shown when a timer finishes (DESIGN §14.17). */
export function timerDoneText(timer: VoiceTimer): string {
  const trimmed = timer.label?.trim();
  if (trimmed && trimmed.length > 0) return t("timer.done_named", { name: trimmed });
  return t("timer.done");
}

/** True when the island is busy with a question, choice list, confirmation, send prompt, or active work. */
export function isIslandBusyForTimer(voice: IslandVoiceState | null | undefined): boolean {
  if (!voice) return false;
  if (voice.phase === "confirm" || voice.phase === "listening" || voice.phase === "thinking" || voice.phase === "recognizing") {
    return true;
  }
  if (voice.confirm || voice.choices?.items?.length || voice.executing || voice.slow || voice.download) {
    return true;
  }
  if (
    voice.replyKey === "voice.reply.chat_who" ||
    voice.replyKey === "voice.reply.chat_which" ||
    voice.replyKey === "voice.reply.chat_what" ||
    voice.replyKey === "voice.reply.task_paused"
  ) {
    return true;
  }
  return false;
}

/** Inline bottom-right timer note is allowed ONLY when the island is open for a plain reply. */
export function canShowInlineTimer(voice: IslandVoiceState | null | undefined): boolean {
  if (!voice || isIslandBusyForTimer(voice)) return false;
  return voice.phase === "done" && Boolean(voice.reply);
}

/** Compact summary of the active timer list: nearest timer + extra count (`+2`). */
export function timerSummary(timers: readonly VoiceTimer[], nowMs: number): {
  lead: VoiceTimer;
  extra: number;
  timeText: string;
  soon: boolean;
  label: string;
} | null {
  const ordered = sortTimers(timers);
  const lead = ordered.find((x) => !x.done) ?? ordered[0];
  if (!lead) return null;
  return {
    lead,
    extra: Math.max(0, ordered.length - 1),
    timeText: formatTimerLeft(lead.endsAt, nowMs),
    soon: isTimerSoon(lead, nowMs),
    label: timerLabel(lead),
  };
}
