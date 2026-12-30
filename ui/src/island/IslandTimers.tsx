import { useEffect, useState } from "react";
import { t, type VoiceTimer } from "@aisana/shared";
import {
  MAX_ISLAND_TIMER_ROWS,
  formatTimerLeft,
  isTimerSoon,
  sortTimers,
  timerDoneText,
  timerLabel,
  timerSummary,
} from "./timerModel";

export type TimerOp = "add1" | "add5" | "cancel" | "dismiss";

export interface IslandTimersProps {
  /** Active / recently finished timers ordered by `endsAt` (PROTOCOL §11). */
  timers: readonly VoiceTimer[];
  /** Action callback (`voice_timer_change`). */
  onTimerChange?: (id: string, op: TimerOp) => void;
  /** Render variant: capsule (64 px, no arc), expanded (hover/focus list), done (finished prompt), or inline (bottom-right reply note). */
  mode: "capsule" | "expanded" | "done" | "inline";
  /** Optional frozen timestamp for tests and visual snapshots. */
  nowMs?: number;
  /** Optional flag to expand the list immediately on hover/focus (or snapshot). */
  defaultExpanded?: boolean;
}

/** Tick once per second only while running timers are visible. */
function useTimerNow(active: boolean, frozenMs?: number): number {
  const [tick, setTick] = useState(() => frozenMs ?? Date.now());
  useEffect(() => {
    if (frozenMs !== undefined) {
      setTick(frozenMs);
      return;
    }
    if (!active) return;
    setTick(Date.now());
    const id = window.setInterval(() => setTick(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [active, frozenMs]);
  return frozenMs ?? tick;
}

/**
 * T78.6b (DESIGN §14.17, Variant C WITHOUT arc around the ring):
 * - No arc and no second line around Aisana's ring.
 * - Time digits & "+N" badge always use `dir="ltr"` (including Arabic RTL).
 * - Under 10 s: digits colored with `--island-accent`.
 * - Hover/focus expands up to 4 rows with keyboard-reachable `+1 min`, `+5 min`, `Cancel`.
 */
export default function IslandTimers({
  timers,
  onTimerChange,
  mode,
  nowMs: frozenMs,
  defaultExpanded = false,
}: IslandTimersProps) {
  const [expanded, setExpanded] = useState(defaultExpanded);
  const ordered = sortTimers(timers);
  const hasRunning = ordered.some((x) => !x.done);
  const nowMs = useTimerNow(hasRunning, frozenMs);

  if (ordered.length === 0) return null;

  if (mode === "inline") {
    const summary = timerSummary(ordered, nowMs);
    if (!summary) return null;
    return (
      <div className={`island-timer-inline${summary.soon ? " is-soon" : ""}`}>
        <span className="island-timer-inline-label">{summary.label}</span>
        <span aria-hidden="true"> · </span>
        <span className="island-timer-digits" dir="ltr">
          {summary.timeText}
        </span>
        {summary.extra > 0 && (
          <>
            <span aria-hidden="true"> · </span>
            <span className="island-timer-extra" dir="ltr">
              +{summary.extra}
            </span>
          </>
        )}
      </div>
    );
  }

  const doneTimer = ordered.find((x) => x.done);
  if (mode === "done" && doneTimer) {
    return (
      <div className="island-timer-done">
        <span className="island-timer-done-text">{timerDoneText(doneTimer)}</span>
        <div className="island-timer-actions">
          <button
            type="button"
            className="island-timer-btn is-primary"
            onClick={() => onTimerChange?.(doneTimer.id, "dismiss")}
          >
            {t("timer.dismiss")}
          </button>
          <button
            type="button"
            className="island-timer-btn"
            onClick={() => onTimerChange?.(doneTimer.id, "add1")}
          >
            {t("timer.add1")}
          </button>
        </div>
      </div>
    );
  }

  const showList = mode === "expanded" || expanded;
  if (showList) {
    const rows = ordered.slice(0, MAX_ISLAND_TIMER_ROWS);
    return (
      <div
        className="island-timer-list"
        role="group"
        aria-label={t("timer.default_label")}
        onMouseLeave={() => {
          if (!defaultExpanded && mode !== "expanded") setExpanded(false);
        }}
      >
        {rows.map((item) => {
          const soon = isTimerSoon(item, nowMs);
          const timeText = formatTimerLeft(item.endsAt, nowMs);
          return (
            <div key={item.id} className="island-timer-row">
              <span className="island-timer-row-label">{timerLabel(item)}</span>
              <span className={`island-timer-row-time island-timer-digits${soon ? " is-soon" : ""}`} dir="ltr">
                {item.done ? "00:00" : timeText}
              </span>
              <div className="island-timer-actions">
                <button
                  type="button"
                  className="island-timer-btn"
                  onClick={() => onTimerChange?.(item.id, "add1")}
                >
                  {t("timer.add1")}
                </button>
                <button
                  type="button"
                  className="island-timer-btn"
                  onClick={() => onTimerChange?.(item.id, "add5")}
                >
                  {t("timer.add5")}
                </button>
                <button
                  type="button"
                  className="island-timer-btn is-ghost"
                  onClick={() => onTimerChange?.(item.id, item.done ? "dismiss" : "cancel")}
                >
                  {t(item.done ? "timer.dismiss" : "timer.cancel")}
                </button>
              </div>
            </div>
          );
        })}
      </div>
    );
  }

  const summary = timerSummary(ordered, nowMs);
  if (!summary) return null;
  return (
    <button
      type="button"
      className="island-timer-capsule"
      onMouseEnter={() => setExpanded(true)}
      onFocus={() => setExpanded(true)}
      onClick={() => setExpanded(true)}
      aria-label={`${summary.label} ${summary.timeText}`}
    >
      <span className={`island-timer-capsule-time island-timer-digits${summary.soon ? " is-soon" : ""}`} dir="ltr">
        {summary.timeText}
      </span>
      <span className="island-timer-capsule-label">
        {summary.label}
        {summary.extra > 0 && (
          <>
            <span aria-hidden="true"> · </span>
            <span className="island-timer-extra" dir="ltr">
              +{summary.extra}
            </span>
          </>
        )}
      </span>
    </button>
  );
}
