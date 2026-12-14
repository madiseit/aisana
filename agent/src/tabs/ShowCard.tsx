import { useCallback, useEffect, useState } from "react";
import { t, type ShowState, type ShowStep } from "@decka/shared";
import { call, onShowState } from "../ipc";
import Banner from "../ui/Banner";
import Button from "../ui/Button";

const MAX_NAME = 40;

/** The words of one line of the card (DATA_MODEL.md 21). */
export function stepText(step: ShowStep): string {
  if (step.kind === "launch") return t("show.step_launch", { name: step.label });
  if (step.kind === "windows_layout") return t("show.step_windows", { n: step.label });
  if (step.kind === "media_play") return t("show.step_music");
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
    <div className="card" id="show-once" style={{ marginBottom: 16 }}>
      {error && <Banner kind="error">{error}</Banner>}
      {state.recording ? (
        <div className="row">
          <span style={{ flex: 1 }}>{t("show.recording", { time: clock(state.seconds), n: state.steps })}</span>
          <Button variant="primary" onClick={() => void stop()}>
            {t("show.done")}
          </Button>
          <Button onClick={() => void cancel()}>{t("show.cancel")}</Button>
        </div>
      ) : card ? (
        <>
          <p>
            <strong>{t("show.card_title", { n: card.steps.length })}</strong>
          </p>
          <ol>
            {card.steps.map((step, i) => (
              <li key={`${step.kind}-${step.label}-${i}`}>
                <span>{stepText(step)}</span>{" "}
                <Button aria-label={`${t("show.remove")}: ${stepText(step)}`} onClick={() => setCard({ ...card, steps: card.steps.filter((_, n) => n !== i) })}>
                  {t("show.remove")}
                </Button>
              </li>
            ))}
          </ol>
          <div className="row">
            <input aria-label={t("show.name")} placeholder={t("show.name")} maxLength={MAX_NAME} value={card.name} onChange={(e) => setCard({ ...card, name: e.target.value })} />
            <Button variant="primary" disabled={card.name.trim() === "" || card.steps.length === 0} onClick={() => void save()}>
              {t("show.save")}
            </Button>
            <Button onClick={() => void cancel()}>{t("show.cancel")}</Button>
          </div>
        </>
      ) : (
        <div className="row">
          <span className="muted" style={{ flex: 1 }}>
            {t("show.hint")}
          </span>
          <Button variant="primary" onClick={() => void start()}>
            {t("show.button")}
          </Button>
        </div>
      )}
    </div>
  );
}
