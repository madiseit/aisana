import { t } from "@aisana/shared";
import PhIcon from "../ui/PhIcon";
import type { SmartTaskCardData, SmartTaskState, SmartTaskStep } from "./smartModeSample";

function statusWord(state: SmartTaskState): string {
  switch (state) {
    case "handing_off":
      return t("smart.status_handing_off");
    case "working":
      return t("talk.status_working").toLocaleLowerCase();
    case "confirm":
      return t("talk.waiting_reply");
    case "done":
      return t("talk.status_done").toLocaleLowerCase();
    case "cancelled":
      return t("talk.status_cancelled").toLocaleLowerCase();
    case "limit":
      return t("smart.status_limit");
    case "timeout":
      return t("smart.status_timeout");
  }
}

function stepIcon(state: SmartTaskStep["state"]): string {
  switch (state) {
    case "done":
      return "check";
    case "running":
      return "circle-notch";
    case "failed":
      return "x";
    default:
      return "circle";
  }
}

/**
 * T73.2 Stage A v2: Talk card with quiet gray agent attribution (`через Claude Code`),
 * no pill/badge/colored borders, obeying DESIGN §14.
 */
export default function SmartTaskCard({ card }: { card: SmartTaskCardData }) {
  const isQuietRow = card.state === "done" || card.state === "cancelled";
  const agentNote = t("smart.via_agent", { agent: card.agentName });

  if (isQuietRow) {
    return (
      <div role="listitem" className="talk-history-item smart-history-item">
        <div className="talk-history-row smart-history-static">
          <span className="talk-history-time">{card.timeLabel}</span>
          <span aria-hidden="true">·</span>
          <span className="talk-history-heard">{card.heard}</span>
          <span aria-hidden="true">·</span>
          <span className="smart-via-text">{agentNote}</span>
          <span aria-hidden="true">·</span>
          <span className="talk-history-outcome">{statusWord(card.state)}</span>
        </div>
        {card.resultText && <div className="talk-history-detail smart-history-detail">{card.resultText}</div>}
      </div>
    );
  }

  const isRunning = card.state === "handing_off" || card.state === "working";
  const isWaiting = card.state === "confirm";

  return (
    <article
      role="listitem"
      className={`talk-card${isRunning ? " is-working" : ""}`}
    >
      <div className="talk-card-top">
        <div className="talk-card-meta">
          {isWaiting && <span className="talk-status-dot" aria-hidden="true" />}
          <span>{card.timeLabel}</span>
          <span aria-hidden="true">·</span>
          <span>{statusWord(card.state)}</span>
          <span aria-hidden="true">·</span>
          <span className="smart-via-text">{agentNote}</span>
        </div>
        {isRunning && (
          <button type="button" className="talk-btn-stop" onClick={card.onCancel}>
            {t("talk.btn_stop")}
          </button>
        )}
      </div>

      <div className="talk-card-req">{card.heard}</div>

      {card.steps && card.steps.length > 0 && (
        <ul className="talk-steps-list smart-card-steps">
          {card.steps.map((step, i) => (
            <li key={i} className={`talk-step-item is-${step.state}`}>
              <PhIcon
                name={stepIcon(step.state)}
                size={15}
                className={step.state === "running" ? "talk-spin" : undefined}
              />
              <span>{step.label}</span>
            </li>
          ))}
        </ul>
      )}

      {card.state === "confirm" && (
        <div className="talk-confirm-block">
          {card.confirmPrompt && <div className="smart-confirm-prompt">{card.confirmPrompt}</div>}
          <div className="talk-confirm-actions">
            <button type="button" className="talk-btn-primary" onClick={card.onAction}>
              {card.confirmActionLabel ?? t("talk.btn_send")}
            </button>
            <button type="button" className="talk-btn-text" onClick={card.onCancel}>
              {t("common.cancel")}
            </button>
          </div>
        </div>
      )}

      {card.state === "limit" && (
        <div className="smart-card-footer">
          <p className="talk-meta-text smart-card-msg">{t("smart.limit_body")}</p>
          <div className="talk-confirm-actions">
            <button type="button" className="talk-btn-text smart-left-action" onClick={card.onAction}>
              {t("smart.limit_action")}
            </button>
          </div>
        </div>
      )}

      {card.state === "timeout" && (
        <div className="smart-card-footer">
          <p className="talk-meta-text smart-card-msg">{t("smart.timeout_body")}</p>
          <div className="talk-confirm-actions">
            <button type="button" className="talk-btn-text smart-left-action" onClick={card.onAction}>
              {t("smart.timeout_action")}
            </button>
          </div>
        </div>
      )}
    </article>
  );
}
