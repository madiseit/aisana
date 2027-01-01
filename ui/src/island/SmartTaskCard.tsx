import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { t } from "@aisana/shared";

export const SMART_TASK_MAX_VISIBLE_STEPS = 5;
export const SMART_TASK_HOVER_OPEN_MS = 300;
export const SMART_TASK_HOVER_CLOSE_MS = 400;
const MULTILINE_THRESHOLD = 44;

export type SmartTaskStatus =
  | "running"
  | "paused"
  | "confirm_send"
  | "done"
  | "failed"
  | "offline"
  | "limit";

export interface SmartTaskStep {
  id: string;
  label: string;
  state: "done" | "current" | "pending";
}

export interface SmartTaskConfirm {
  recipient: string;
  text: string;
}

export interface SmartTaskCardProps {
  /** Task id matching PROTOCOL §11 `TaskCard.id`. */
  id?: string;
  request: string;
  status: SmartTaskStatus;
  /** Steps appended as the plan arrives (total count is unknown upfront; up to 5 shown). */
  steps: readonly SmartTaskStep[];
  /** Main outcome shown on `done` (e.g. "391" or multi-line text), or brief reason on error. */
  summary?: string;
  /** What was already completed before `failed`, `offline`, or `limit`. */
  doneSummary?: string;
  /** Active provider name shown in limit copy (e.g. "ChatGPT" or "Claude Code"). */
  provider?: "chatgpt" | "claude";
  /** Optional formatted reset time (e.g. "14:30"). Omitted when unknown. */
  limitResetTime?: string;
  confirm?: SmartTaskConfirm;
  ringSlot?: ReactNode;
  theme?: "dark" | "light";
  /** Default expanded state (defaults to false: 1-line capsule per DESIGN §14.20; confirm_send always auto-expands). */
  defaultExpanded?: boolean;
  /** Optional controlled expanded state. */
  expanded?: boolean;
  onExpandedChange?: (expanded: boolean) => void;
  /** Hover expand delay in ms (default 300). */
  hoverOpenMs?: number;
  /** Hover collapse delay in ms (default 400). */
  hoverCloseMs?: number;
  /** Whether the Retry icon/button makes sense on failed/offline (defaults to true for failed/offline, false for limit). */
  canRetry?: boolean;
  onStop?: () => void;
  onResume?: () => void;
  onConfirmSend?: () => void;
  onCancelConfirm?: () => void;
  onRefineSubmit?: (text: string) => void;
  onRetry?: () => void;
  onClose?: () => void;
}

const PROVIDER_NAMES = {
  chatgpt: "ChatGPT",
  claude: "Claude Code",
} as const;

function activeStepLabel(steps: readonly SmartTaskStep[]): string {
  const current = steps.find((s) => s.state === "current");
  if (current?.label.trim()) return current.label.trim();
  const done = [...steps].reverse().find((s) => s.state === "done" && s.label.trim());
  return done?.label.trim() ?? "";
}

function isMultiLineSummary(text: string): boolean {
  return text.includes("\n") || text.length > MULTILINE_THRESHOLD;
}

/** 16 px Phosphor-style crisp icon SVGs (matching DESIGN §14.11 without extra imports). */
function StopIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.75" aria-hidden="true">
      <rect x="6" y="6" width="12" height="12" rx="2" />
    </svg>
  );
}

function PlayIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinejoin="round" aria-hidden="true">
      <polygon points="7 5 19 12 7 19 7 5" />
    </svg>
  );
}

function RetryIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M4 12a8 8 0 1 0 2.34-5.66L4 8.5" />
      <polyline points="4 4 4 8.5 8.5 8.5" />
    </svg>
  );
}

function CheckIcon({ size = 16 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <polyline points="20 6 9 17 4 12" />
    </svg>
  );
}

/**
 * T80.9 (DESIGN §14.20) + T80.5 (Variant A):
 * - Compact 1-line 48 px capsule by default for `IslandEvent.smartTask` (ring 28 px, 14/600 text, 16 px icons in 32×32 buttons).
 * - `confirm_send` always auto-expands immediately without truncating text.
 * - Hover 300 ms, click, or focus expands into the full T80.5 card; mouse leave collapses after 400 ms.
 * - Stays expanded while typing or focusing inside the Refine input.
 * - Single opaque surface transitions width/padding/radius in 180 ms; reduced-motion disables animation.
 */
export default function SmartTaskCard({
  request,
  status,
  steps,
  summary,
  doneSummary,
  provider = "chatgpt",
  limitResetTime,
  confirm,
  ringSlot,
  theme = "dark",
  defaultExpanded = false,
  expanded: controlledExpanded,
  onExpandedChange,
  hoverOpenMs = SMART_TASK_HOVER_OPEN_MS,
  hoverCloseMs = SMART_TASK_HOVER_CLOSE_MS,
  canRetry,
  onStop,
  onResume,
  onConfirmSend,
  onCancelConfirm,
  onRefineSubmit,
  onRetry,
  onClose,
}: SmartTaskCardProps) {
  const [innerExpanded, setInnerExpanded] = useState(defaultExpanded);
  const [refineText, setRefineText] = useState("");
  const [refineFocused, setRefineFocused] = useState(false);
  const [stepsExpanded, setStepsExpanded] = useState(false);
  const openTimer = useRef<number | null>(null);
  const closeTimer = useRef<number | null>(null);
  const rootRef = useRef<HTMLDivElement>(null);

  const clearTimers = () => {
    if (openTimer.current !== null) {
      window.clearTimeout(openTimer.current);
      openTimer.current = null;
    }
    if (closeTimer.current !== null) {
      window.clearTimeout(closeTimer.current);
      closeTimer.current = null;
    }
  };

  useEffect(() => () => clearTimers(), []);

  const setExpanded = (next: boolean) => {
    if (controlledExpanded === undefined) setInnerExpanded(next);
    onExpandedChange?.(next);
  };

  // A question before an action always auto-expands immediately, with nothing truncated.
  const isExpanded = status === "confirm_send" || (controlledExpanded ?? innerExpanded);
  const visibleSteps = steps.slice(-SMART_TASK_MAX_VISIBLE_STEPS);
  const showStop = status === "running";
  const isFinished = status === "done" || status === "failed" || status === "offline" || status === "limit";
  const allowRetry = canRetry ?? (status === "failed" || status === "offline");

  const providerName = PROVIDER_NAMES[provider];
  const limitMessage = limitResetTime
    ? t("smart.limit_provider_until", { provider: providerName, time: limitResetTime })
    : t("smart.limit_provider", { provider: providerName });
  const limitCompact = limitResetTime
    ? t("smart.limit_short_until", { time: limitResetTime })
    : t("smart.limit_short");

  const currentStepText = activeStepLabel(steps);
  const trimmedSummary = summary?.trim() ?? "";

  // Determine exact compact capsule content per DESIGN §14.20.
  let compactText = "";
  let compactCheck = false;
  let compactMultiline = false;
  let compactRingOnly = false;

  if (status === "running") {
    if (currentStepText) {
      compactText = currentStepText;
    } else {
      compactRingOnly = true;
    }
  } else if (status === "paused") {
    compactText = t("smart.paused_title");
  } else if (status === "done") {
    if (trimmedSummary) {
      compactText = trimmedSummary;
      compactMultiline = isMultiLineSummary(trimmedSummary);
    } else {
      compactCheck = true;
    }
  } else if (status === "failed") {
    compactText = trimmedSummary || t("smart.status_failed");
  } else if (status === "offline") {
    compactText = trimmedSummary || t("smart.status_offline");
  } else if (status === "limit") {
    compactText = limitCompact;
  }

  const handleMouseEnter = () => {
    if (status === "confirm_send") return;
    if (closeTimer.current !== null) {
      window.clearTimeout(closeTimer.current);
      closeTimer.current = null;
    }
    if (!isExpanded && openTimer.current === null) {
      openTimer.current = window.setTimeout(() => {
        openTimer.current = null;
        setExpanded(true);
      }, hoverOpenMs);
    }
  };

  const handleMouseLeave = () => {
    if (status === "confirm_send") return;
    if (openTimer.current !== null) {
      window.clearTimeout(openTimer.current);
      openTimer.current = null;
    }
    // Keep expanded while user is typing or focused inside the Refine field.
    if (refineFocused || refineText.length > 0) return;
    if (isExpanded && closeTimer.current === null) {
      closeTimer.current = window.setTimeout(() => {
        closeTimer.current = null;
        setExpanded(false);
      }, hoverCloseMs);
    }
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      clearTimers();
      if (status === "confirm_send" && onCancelConfirm) {
        onCancelConfirm();
      } else if (isExpanded && !isFinished && !refineFocused && status === "running" && onStop) {
        onStop();
      } else if (isExpanded && status !== "confirm_send" && !isFinished) {
        setExpanded(false);
      } else {
        onClose?.();
      }
    }
  };

  const handleRefineKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter" && refineText.trim().length > 0) {
      e.preventDefault();
      onRefineSubmit?.(refineText.trim());
      setRefineText("");
    }
  };

  const renderStepsList = () => (
    <ul className="island100-steps">
      {visibleSteps.map((step) => (
        <li
          key={step.id}
          className={`island100-step${step.state === "current" ? " is-current" : ""}`}
        >
          <span className="island100-step-mark" aria-hidden="true">
            {step.state === "done" ? (
              <CheckIcon size={13} />
            ) : step.state === "current" ? (
              <span className="island100-step-dot" />
            ) : (
              <span className="island100-step-circle" />
            )}
          </span>
          <span className="island100-step-text">{step.label}</span>
        </li>
      ))}
    </ul>
  );

  if (!isExpanded) {
    return (
      <div
        ref={rootRef}
        className={`island100-panel is-smart-task is-compact${compactRingOnly ? " is-ring-only" : ""}${compactMultiline ? " is-multiline" : ""}`}
        data-theme={theme}
        role="region"
        aria-label={request}
        aria-live="polite"
        onMouseEnter={handleMouseEnter}
        onMouseLeave={handleMouseLeave}
        onKeyDown={handleKeyDown}
      >
        <div className={`island100-compact-row${compactMultiline ? " is-multiline" : ""}`}>
          <button
            type="button"
            className={`island100-compact-open${compactMultiline ? " is-multiline" : ""}`}
            aria-expanded={false}
            aria-label={compactCheck ? t("smart.status_done") : compactText ? `${compactText}. ${t("smart.expand_task")}` : t("smart.expand_task")}
            onClick={() => {
              clearTimers();
              setExpanded(true);
            }}
            onFocus={() => {
              clearTimers();
              setExpanded(true);
            }}
          >
            {ringSlot && (
              <span className="island100-ring-slot is-compact" aria-hidden="true">
                {ringSlot}
              </span>
            )}
            {compactCheck ? (
              <span className="island100-compact-check" role="img" aria-label={t("smart.status_done")}>
                <CheckIcon size={16} />
              </span>
            ) : (
              compactText && (
                <span
                  key={compactText}
                  className={`island100-compact-text${compactMultiline ? " is-multiline" : ""}`}
                >
                  {compactText}
                </span>
              )
            )}
          </button>

          <div className="island100-compact-actions">
            {status === "paused" && (
              <button
                type="button"
                className="island100-icon-btn"
                title={t("smart.resume")}
                aria-label={t("smart.resume")}
                onClick={onResume}
              >
                <PlayIcon />
              </button>
            )}
            {(status === "running" || status === "paused") && (
              <button
                type="button"
                className="island100-icon-btn"
                title={t("smart.stop")}
                aria-label={t("smart.stop")}
                onClick={onStop}
              >
                <StopIcon />
              </button>
            )}
            {(status === "failed" || status === "offline" || status === "limit") && allowRetry && (
              <button
                type="button"
                className="island100-icon-btn"
                title={t("text.retry")}
                aria-label={t("text.retry")}
                onClick={onRetry}
              >
                <RetryIcon />
              </button>
            )}
          </div>
        </div>
      </div>
    );
  }

  return (
    <div
      ref={rootRef}
      className="island100-panel is-smart-task is-expanded"
      data-theme={theme}
      role="region"
      aria-label={request}
      onMouseEnter={handleMouseEnter}
      onMouseLeave={handleMouseLeave}
      onKeyDown={handleKeyDown}
    >
      <div className="island100-row" style={{ alignItems: "center" }}>
        {ringSlot && <div className="island100-ring-slot" aria-hidden="true">{ringSlot}</div>}
        <div className="island100-title" style={{ flex: 1, minWidth: 0 }}>{request}</div>
        {showStop && (
          <button
            type="button"
            className="island100-stop-btn"
            aria-label={t("smart.stop")}
            title={t("smart.stop")}
            onClick={onStop}
          >
            <StopIcon />
            <span>{t("smart.stop")}</span>
          </button>
        )}
      </div>

      {status === "running" && (
        <div className="island100-progress" role="progressbar" aria-label={request}>
          <div className="island100-progress-bar" />
        </div>
      )}

      <div style={{ paddingInlineStart: ringSlot ? 54 : 0, display: "flex", flexDirection: "column", gap: 10 }}>
        {status === "confirm_send" && confirm && (
          <>
            <div>
              <div className="island100-title">{t("smart.confirm_send_title")}</div>
              <div className="island100-muted" style={{ marginTop: 2 }}>{confirm.recipient}</div>
              <div className="island100-result" style={{ marginTop: 6 }}>{confirm.text}</div>
            </div>
            <div className="island100-footer">
              <div className="island100-footer-actions">
                <button type="button" className="island100-btn" onClick={onCancelConfirm}>
                  {t("smart.consent_cancel")}
                </button>
                <button type="button" className="island100-btn is-primary" onClick={onConfirmSend}>
                  {t("smart.confirm_send_btn")}
                </button>
              </div>
            </div>
          </>
        )}

        {status === "paused" && (
          <>
            {visibleSteps.length > 0 && renderStepsList()}
            <div className="island100-footer">
              <span className="island100-muted">{t("smart.paused_title")}</span>
              <div className="island100-footer-actions">
                <button type="button" className="island100-btn" onClick={onStop}>
                  {t("smart.stop")}
                </button>
                <button type="button" className="island100-btn is-primary" onClick={onResume}>
                  {t("smart.resume")}
                </button>
              </div>
            </div>
          </>
        )}

        {status === "done" && (
          <>
            <div className="island100-result" style={{ fontSize: 16, fontWeight: 600 }} role="status">
              {summary ?? t("smart.status_done")}
            </div>
            {visibleSteps.length > 0 && (
              <div>
                <button
                  type="button"
                  className="island100-adv-trigger"
                  aria-expanded={stepsExpanded}
                  onClick={() => setStepsExpanded((v) => !v)}
                >
                  <svg
                    width="13"
                    height="13"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="2"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    style={{ transform: stepsExpanded ? "rotate(90deg)" : undefined }}
                    aria-hidden="true"
                  >
                    <polyline points="9 18 15 12 9 6" />
                  </svg>
                  <span>{t(stepsExpanded ? "smart.steps_hide" : "smart.steps_show")}</span>
                </button>
                {stepsExpanded && renderStepsList()}
              </div>
            )}
          </>
        )}

        {status === "failed" && (
          <div>
            <div className="island100-result" style={{ fontSize: 14 }} role="alert">
              {summary ?? t("smart.status_failed")}
            </div>
            {doneSummary && <div className="island100-muted" style={{ marginTop: 4 }}>{doneSummary}</div>}
          </div>
        )}

        {status === "offline" && (
          <div>
            <div className="island100-result" style={{ fontSize: 14 }} role="alert">
              {summary ?? t("smart.status_offline")}
            </div>
            {doneSummary && <div className="island100-muted" style={{ marginTop: 4 }}>{doneSummary}</div>}
          </div>
        )}

        {status === "limit" && (
          <div>
            <div className="island100-result" style={{ fontSize: 14 }} role="status">
              {limitMessage}
            </div>
            {doneSummary && <div className="island100-muted" style={{ marginTop: 4 }}>{doneSummary}</div>}
          </div>
        )}

        {status === "running" && visibleSteps.length > 0 && renderStepsList()}

        {status === "running" && (
          <input
            type="text"
            className="island100-refine-input"
            value={refineText}
            placeholder={t("smart.refine_placeholder")}
            aria-label={t("smart.refine_placeholder")}
            onChange={(e) => setRefineText(e.target.value)}
            onFocus={() => {
              setRefineFocused(true);
              if (closeTimer.current !== null) {
                window.clearTimeout(closeTimer.current);
                closeTimer.current = null;
              }
            }}
            onBlur={() => setRefineFocused(false)}
            onKeyDown={handleRefineKeyDown}
          />
        )}

        {isFinished && (
          <div className="island100-footer">
            <span className="island100-muted">{t("text.esc_close")}</span>
            <div className="island100-footer-actions">
              {allowRetry && (
                <button type="button" className="island100-btn is-soft" onClick={onRetry}>
                  {t("text.retry")}
                </button>
              )}
              <button type="button" className="island100-btn" onClick={onClose}>
                {t("smart.close")}
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
