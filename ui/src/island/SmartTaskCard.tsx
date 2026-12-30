import { useState, type KeyboardEvent, type ReactNode } from "react";
import { t } from "@aisana/shared";

export const SMART_TASK_MAX_VISIBLE_STEPS = 5;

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
  request: string;
  status: SmartTaskStatus;
  steps: readonly SmartTaskStep[];
  summary?: string;
  confirm?: SmartTaskConfirm;
  limitResetTime?: string;
  ringSlot?: ReactNode;
  theme?: "dark" | "light";
  onStop?: () => void;
  onResume?: () => void;
  onConfirmSend?: () => void;
  onCancelConfirm?: () => void;
  onRefineSubmit?: (text: string) => void;
  onRetry?: () => void;
  onClose?: () => void;
}

/**
 * T80.5 Variant A: calm smart task card on the island (props-only, not yet wired).
 * - Indeterminate progress bar while running (total duration is unknown).
 * - Up to 5 visible steps (newest appended at bottom).
 * - Clear >= 32 px Stop button with title/aria-label.
 * - Inline Refine input for changing the task while it runs.
 */
export default function SmartTaskCard({
  request,
  status,
  steps,
  summary,
  confirm,
  limitResetTime,
  ringSlot,
  theme = "dark",
  onStop,
  onResume,
  onConfirmSend,
  onCancelConfirm,
  onRefineSubmit,
  onRetry,
  onClose,
}: SmartTaskCardProps) {
  const [refineText, setRefineText] = useState("");
  const visibleSteps = steps.slice(-SMART_TASK_MAX_VISIBLE_STEPS);

  const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      if (status === "confirm_send" && onCancelConfirm) onCancelConfirm();
      else if (status === "running" && onStop) onStop();
      else onClose?.();
    }
  };

  const handleRefineKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter" && refineText.trim().length > 0) {
      e.preventDefault();
      onRefineSubmit?.(refineText.trim());
      setRefineText("");
    }
  };

  const showStop = status === "running";

  return (
    <div
      className="island100-panel"
      data-theme={theme}
      role="region"
      aria-label={request}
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
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
              <rect x="6" y="6" width="12" height="12" rx="2" />
            </svg>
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
        )}

        {status === "done" && (
          <div className="island100-muted" role="status">
            {summary ?? t("smart.status_done")}
          </div>
        )}

        {status === "failed" && (
          <div className="island100-footer">
            <span className="island100-muted" role="alert">{summary ?? t("smart.status_failed")}</span>
            <div className="island100-footer-actions">
              <button type="button" className="island100-btn is-soft" onClick={onRetry}>
                {t("text.retry")}
              </button>
            </div>
          </div>
        )}

        {status === "offline" && (
          <div className="island100-footer">
            <span className="island100-muted" role="alert">{t("smart.status_offline")}</span>
            <div className="island100-footer-actions">
              <button type="button" className="island100-btn is-soft" onClick={onRetry}>
                {t("text.retry")}
              </button>
            </div>
          </div>
        )}

        {status === "limit" && (
          <div className="island100-muted" role="status">
            {limitResetTime
              ? t("smart.status_limit_until", { time: limitResetTime })
              : t("smart.limit_reached")}
          </div>
        )}

        {(status === "running" || status === "paused" || status === "done") && visibleSteps.length > 0 && (
          <ul className="island100-steps">
            {visibleSteps.map((step) => (
              <li
                key={step.id}
                className={`island100-step${step.state === "current" ? " is-current" : ""}`}
              >
                <span className="island100-step-mark" aria-hidden="true">
                  {step.state === "done" ? (
                    <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
                      <polyline points="20 6 9 17 4 12" />
                    </svg>
                  ) : step.state === "current" ? (
                    <span className="island100-step-dot" />
                  ) : (
                    <span className="island100-step-circle" />
                  )}
                </span>
                <span>{step.label}</span>
              </li>
            ))}
          </ul>
        )}

        {status === "running" && (
          <input
            type="text"
            className="island100-refine-input"
            value={refineText}
            placeholder={t("smart.refine_placeholder")}
            aria-label={t("smart.refine_placeholder")}
            onChange={(e) => setRefineText(e.target.value)}
            onKeyDown={handleRefineKeyDown}
          />
        )}
      </div>
    </div>
  );
}
