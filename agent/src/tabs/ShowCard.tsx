import { useCallback, useEffect, useState } from "react";
import { t, type ShowState, type ShowStep } from "@aisana/shared";
import { call, onShowState } from "../ipc";
import Banner from "../ui/Banner";
import Button from "../ui/Button";
import PhIcon from "../ui/PhIcon";

const MAX_NAME = 40;

function stepIcon(kind: ShowStep["kind"]): string {
  if (kind === "launch") return "app-window";
  if (kind === "windows_layout") return "squares-four";
  if (kind === "media_play") return "music-notes";
  if (kind === "skipped") return "warning";
  return "lightning";
}

/** The words of one line of the card (DATA_MODEL.md 21). */
export function stepText(step: ShowStep): string {
  if (step.kind === "launch") return t("show.step_launch", { name: step.label });
  if (step.kind === "windows_layout") return t("show.step_windows", { n: step.label });
  if (step.kind === "media_play") return t("show.step_music");
  if (step.kind === "skipped") return t("show.step_skipped", { name: step.label });
  return step.label;
}

const clock = (seconds: number) => `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;

export interface ShowCardProps {
  /** Shown before the agent answers (tests render it without the agent). */
  initialState?: ShowState;
  initialCard?: { name: string; steps: ShowStep[] } | null;
  onSaved?: () => void;
}

/** M63, "show me once": the button, the running recording and the card of what was remembered. The look is temporary (T63.2b). */
export default function ShowCard({ initialState, initialCard = null, onSaved }: ShowCardProps) {
  const [state, setState] = useState<ShowState>(initialState ?? { recording: false, seconds: 0, steps: 0 });
  const [card, setCard] = useState<{ name: string; steps: ShowStep[] } | null>(initialCard);
  const [error, setError] = useState<string | null>(null);

  // The voice may have ended a recording: its card waits in the agent.
  const readCard = useCallback(() => {
    call("show_pending").then(setCard, () => {});
  }, []);

  useEffect(() => {
    let off: (() => void) | null = null;
    let disposed = false;
    call("show_state_get").then(setState, () => {});
    readCard();
    onShowState((next) => {
      setState(next);
      if (next.recording) setCard(null);
      else readCard();
    }).then(
      (unlisten) => {
        if (disposed) unlisten();
        else off = unlisten;
      },
      () => {},
    );
    return () => {
      disposed = true;
      off?.();
    };
  }, [readCard]);

  async function run(what: () => Promise<void>) {
    setError(null);
    try {
      await what();
    } catch (e) {
      setError(String(e));
    }
  }

  const start = () =>
    run(async () => {
      await call("show_start");
      setCard(null);
      setState({ recording: true, seconds: 0, steps: 0 });
    });
  const stop = () =>
    run(async () => {
      try {
        const { steps } = await call("show_stop", { name: "" });
        setCard({ name: "", steps });
      } finally {
        setState((s) => ({ ...s, recording: false }));
      }
    });
  const cancel = () =>
    run(async () => {
      await call("show_cancel");
      setCard(null);
      setState({ recording: false, seconds: 0, steps: 0 });
    });
  const save = () =>
    run(async () => {
      if (!card) return;
      await call("show_save", { name: card.name, steps: card.steps });
      setCard(null);
      onSaved?.();
    });

  return (
    <section
      className={`show-card${state.recording ? " is-recording" : card ? " is-review" : " is-idle"}`}
      id="show-once"
    >
      {error && <Banner kind="error">{error}</Banner>}
      {state.recording ? (
        <div className="show-bar">
          <div className="show-bar-lead">
            <span className="show-rec-dot" aria-hidden="true" />
            <span className="show-rec-text">{t("show.recording", { time: clock(state.seconds), count: state.steps })}</span>
          </div>
          <div className="show-bar-actions">
            <Button variant="primary" onClick={() => void stop()}>
              {t("show.done")}
            </Button>
            <Button variant="secondary" onClick={() => void cancel()}>
              {t("show.cancel")}
            </Button>
          </div>
        </div>
      ) : card ? (
        <div className="show-review">
          <header className="show-review-head">
            <h3 className="show-review-title">{t("show.card_title", { count: card.steps.length })}</h3>
          </header>
          <ol className="show-steps">
            {card.steps.map((step, i) => (
              <li key={`${step.kind}-${step.label}-${i}`} className="show-step-row">
                <span className="show-step-icon" aria-hidden="true">
                  <PhIcon name={stepIcon(step.kind)} size={16} color="var(--accent)" />
                </span>
                <span className="show-step-text">{stepText(step)}</span>
                <button
                  type="button"
                  className="show-step-remove"
                  aria-label={`${t("show.remove")}: ${stepText(step)}`}
                  onClick={() => setCard({ ...card, steps: card.steps.filter((_, n) => n !== i) })}
                >
                  {t("show.remove")}
                </button>
              </li>
            ))}
          </ol>
          <div className="show-footer">
            <input
              className="settings-input show-name-input"
              aria-label={t("show.name")}
              placeholder={t("show.name")}
              maxLength={MAX_NAME}
              value={card.name}
              onChange={(e) => setCard({ ...card, name: e.target.value })}
            />
            <div className="show-footer-actions">
              <Button variant="primary" disabled={card.name.trim() === "" || !card.steps.some((s) => s.kind !== "skipped")} onClick={() => void save()}>
                {t("show.save")}
              </Button>
              <Button variant="secondary" onClick={() => void cancel()}>
                {t("show.cancel")}
              </Button>
            </div>
          </div>
        </div>
      ) : (
        <div className="show-bar">
          <div className="show-bar-lead">
            <span className="show-idle-icon" aria-hidden="true">
              <PhIcon name="record" size={16} color="var(--accent)" />
            </span>
            <span className="show-hint-text">{t("show.hint")}</span>
          </div>
          <Button variant="secondary" onClick={() => void start()}>
            {t("show.button")}
          </Button>
        </div>
      )}
    </section>
  );
}
