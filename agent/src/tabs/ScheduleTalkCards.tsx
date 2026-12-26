import { formatAutomationPhrase, t, type AutomationDraft } from "@aisana/shared";

export interface ScheduleTalkConfirmCard {
  kind: "confirm";
  id: string;
  draft: AutomationDraft;
  onTurnOn: (id: string) => void;
  onCancel: (id: string) => void;
}

export interface ScheduleTalkClarifyCard {
  kind: "clarify";
  id: string;
  question: string;
  options: { id: string; label: string }[];
  onPick: (id: string, optionId: string) => void;
  onCancel: (id: string) => void;
}

export type ScheduleTalkWaitingCard = ScheduleTalkConfirmCard | ScheduleTalkClarifyCard;

/**
 * T75.4 (DESIGN §14): Talk cards for voice-created schedules.
 * Strictly one waiting card at a time; uses the single phrase builder with lowercase after colon.
 * No "Installed" badge next to options.
 */
export default function ScheduleTalkCards({ card }: { card: ScheduleTalkWaitingCard | null }) {
  if (!card) return null;

  if (card.kind === "confirm") {
    const phrase = formatAutomationPhrase(card.draft);
    return (
      <article className="talk-card sched-talk-card" role="listitem">
        <div className="talk-card-meta">
          <span className="talk-status-dot" aria-hidden="true" />
          <span>{t("talk.waiting_reply")}</span>
        </div>
        <div className="talk-card-req">{t("sched.talk_confirm_title")}</div>
        <div className="sched-talk-phrase">{phrase}</div>
        <div className="talk-confirm-actions">
          <button
            type="button"
            className="talk-btn-primary"
            onClick={() => card.onTurnOn(card.id)}
          >
            {t("sched.talk_turn_on")}
          </button>
          <button
            type="button"
            className="talk-btn-text"
            onClick={() => card.onCancel(card.id)}
          >
            {t("common.cancel")}
          </button>
        </div>
      </article>
    );
  }

  return (
    <article className="talk-card sched-talk-card" role="listitem">
      <div className="talk-card-meta">
        <span className="talk-status-dot" aria-hidden="true" />
        <span>{t("talk.waiting_reply")}</span>
      </div>
      <div className="talk-card-req">{card.question}</div>
      <div className="sched-clarify-options">
        {card.options.map((opt) => (
          <button
            key={opt.id}
            type="button"
            className="sched-clarify-btn"
            onClick={() => card.onPick(card.id, opt.id)}
          >
            {opt.label}
          </button>
        ))}
      </div>
      <div className="talk-confirm-actions">
        <button
          type="button"
          className="talk-btn-text"
          onClick={() => card.onCancel(card.id)}
        >
          {t("common.cancel")}
        </button>
      </div>
    </article>
  );
}
