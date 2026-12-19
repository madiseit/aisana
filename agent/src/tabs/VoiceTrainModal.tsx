import { useCallback, useEffect, useRef, useState } from "react";
import {
  t,
  type TrainEvent,
  type TrainPhrase,
  type VoiceTrainResult,
} from "@aisana/shared";
import { RingFace } from "@aisana/ui";
import { call, onVoiceTrain } from "../ipc";
import Banner from "../ui/Banner";
import Button from "../ui/Button";
import Modal from "../ui/Modal";
import Switch from "../ui/Switch";

export type VoiceTrainStage = "phrase" | "working" | "result";

export interface VoiceTrainPreview {
  stage: VoiceTrainStage;
  phrases?: TrainPhrase[];
  index?: number;
  level?: number;
  phraseState?: "listening" | "done" | "empty";
  result?: VoiceTrainResult;
  keepRecordings?: boolean;
  error?: string;
}

export interface VoiceTrainModalProps {
  onClose: () => void;
  /** Called once `voice_train_finish` returns so the parent can refresh `voice_train_status`. */
  onFinished?: (result: VoiceTrainResult) => void;
  /** Deterministic seed for tests and visual baselines; skips live IPC when set. */
  initialPreview?: VoiceTrainPreview;
}

const SAMPLE_PREVIEW_PHRASES: TrainPhrase[] = [
  { id: 1, text: "Aisana, сделай погромче", kind: "wake" },
  { id: 2, text: "Открой Spotify", kind: "command" },
  { id: 3, text: "Поставь таймер на пять минут", kind: "casual" },
];

const clamp01 = (v: number): number => (Number.isFinite(v) ? Math.max(0, Math.min(1, v)) : 0);

function phraseKindLabel(kind: TrainPhrase["kind"]): string {
  switch (kind) {
    case "wake":
      return t("train.kind_wake");
    case "casual":
      return t("train.kind_casual");
    case "command":
    default:
      return t("train.kind_command");
  }
}

/**
 * T47.2b Voice Training screen (`PROTOCOL.md §IPC M47`):
 * guides the user through 25 phrases with live mic meter, Retry/Skip controls,
 * RingFace `think` processing screen, and honest before/after summary.
 */
export default function VoiceTrainModal({
  onClose,
  onFinished,
  initialPreview,
}: VoiceTrainModalProps) {
  const [stage, setStage] = useState<VoiceTrainStage>(initialPreview?.stage ?? "phrase");
  const [phrases, setPhrases] = useState<TrainPhrase[]>(
    initialPreview ? (initialPreview.phrases ?? SAMPLE_PREVIEW_PHRASES) : [],
  );
  const [idx, setIdx] = useState(initialPreview?.index ?? 0);
  const [phraseState, setPhraseState] = useState<"listening" | "done" | "empty">(
    initialPreview?.phraseState ?? "listening",
  );
  const [level, setLevel] = useState(clamp01(initialPreview?.level ?? 0));
  const [keepRecordings, setKeepRecordings] = useState(initialPreview?.keepRecordings ?? false);
  const [result, setResult] = useState<VoiceTrainResult | null>(initialPreview?.result ?? null);
  const [error, setError] = useState<string | null>(initialPreview?.error ?? null);

  const sessionRef = useRef<string | null>(null);
  const idxRef = useRef(idx);
  idxRef.current = idx;
  const phrasesRef = useRef(phrases);
  phrasesRef.current = phrases;
  const keepRef = useRef(keepRecordings);
  keepRef.current = keepRecordings;
  const advanceTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const mountedRef = useRef(true);
  const finishingRef = useRef(false);

  const clearAdvanceTimer = () => {
    if (advanceTimerRef.current !== null) {
      clearTimeout(advanceTimerRef.current);
      advanceTimerRef.current = null;
    }
  };

  const finishTraining = useCallback(async () => {
    if (finishingRef.current) return;
    finishingRef.current = true;
    clearAdvanceTimer();
    setStage("working");
    setError(null);
    if (initialPreview) return;
    try {
      const session = sessionRef.current;
      if (!session) throw new Error("no training session");
      const res = await call("voice_train_finish", { session, keepRecordings: keepRef.current });
      if (!mountedRef.current) return;
      sessionRef.current = null;
      setResult(res);
      setStage("result");
      onFinished?.(res);
    } catch (e) {
      finishingRef.current = false;
      if (mountedRef.current) setError(String(e));
    }
  }, [initialPreview, onFinished]);

  const recordPhrase = useCallback(async (session: string, phrase: TrainPhrase) => {
    clearAdvanceTimer();
    setError(null);
    setPhraseState("listening");
    setLevel(0);
    if (initialPreview) return;
    try {
      await call("voice_train_record", { session, id: phrase.id });
    } catch (e) {
      if (mountedRef.current) setError(String(e));
    }
  }, [initialPreview]);

  const advanceOrFinish = useCallback((fromIndex: number) => {
    const list = phrasesRef.current;
    const nextIdx = fromIndex + 1;
    if (nextIdx >= list.length) {
      void finishTraining();
      return;
    }
    setIdx(nextIdx);
    const session = sessionRef.current;
    const nextPhrase = list[nextIdx];
    if (session && nextPhrase) {
      void recordPhrase(session, nextPhrase);
    }
  }, [finishTraining, recordPhrase]);

  useEffect(() => {
    mountedRef.current = true;
    if (initialPreview) return () => { mountedRef.current = false; };

    let active = true;
    let off: (() => void) | null = null;

    const onEvent = (ev: TrainEvent) => {
      if (!active || !sessionRef.current || ev.session !== sessionRef.current) return;
      if (ev.state === "working") {
        setStage("working");
        return;
      }
      const curIdx = idxRef.current;
      const curPhrase = phrasesRef.current[curIdx];
      if (!curPhrase || (ev.id !== undefined && ev.id !== curPhrase.id)) return;
      if (ev.state === "listening") {
        setPhraseState("listening");
        setLevel(clamp01(ev.level ?? 0));
      } else if (ev.state === "empty") {
        setPhraseState("empty");
        setLevel(0);
      } else if (ev.state === "done") {
        setPhraseState("done");
        setLevel(0);
        clearAdvanceTimer();
        advanceTimerRef.current = setTimeout(() => {
          if (active) advanceOrFinish(curIdx);
        }, 420);
      }
    };

    onVoiceTrain(onEvent).then(
      (unlisten) => {
        if (active) off = unlisten;
        else unlisten();
      },
      (e) => {
        if (active) setError(String(e));
      },
    );

    call("voice_train_start").then(
      (res) => {
        if (!active) {
          void call("voice_train_cancel", { session: res.session }).catch(() => {});
          return;
        }
        sessionRef.current = res.session;
        setPhrases(res.phrases);
        setIdx(0);
        if (res.phrases.length > 0) {
          void recordPhrase(res.session, res.phrases[0]!);
        } else {
          void finishTraining();
        }
      },
      (e) => {
        if (active) setError(String(e));
      },
    );

    return () => {
      active = false;
      mountedRef.current = false;
      clearAdvanceTimer();
      off?.();
      const s = sessionRef.current;
      if (s && !finishingRef.current) {
        sessionRef.current = null;
        void call("voice_train_cancel", { session: s }).catch(() => {});
      }
    };
  }, [advanceOrFinish, finishTraining, initialPreview, recordPhrase]);

  function handleRetry() {
    clearAdvanceTimer();
    const cur = phrases[idx];
    const session = sessionRef.current;
    if (initialPreview) {
      setPhraseState("listening");
      setLevel(0.45);
      return;
    }
    if (cur && session) {
      void recordPhrase(session, cur);
    }
  }

  function handleSkip() {
    clearAdvanceTimer();
    if (initialPreview) {
      if (idx + 1 < phrases.length) setIdx(idx + 1);
      else setStage("working");
      return;
    }
    advanceOrFinish(idx);
  }

  function handleCancel() {
    clearAdvanceTimer();
    const s = sessionRef.current;
    sessionRef.current = null;
    if (s && !initialPreview) {
      void call("voice_train_cancel", { session: s }).catch(() => {});
    }
    onClose();
  }

  const total = phrases.length;
  const shownNum = Math.min(idx + 1, Math.max(total, 1));
  const currentPhrase = phrases[idx];
  const progressPct = total > 0 ? Math.min(100, Math.round((shownNum / total) * 100)) : 0;
  const levelPct = Math.round(clamp01(level) * 100);
  const freezeAt = initialPreview ? 1.2 : undefined;

  const footer =
    stage === "result" ? (
      <Button variant="primary" onClick={onClose}>
        {t("common.done")}
      </Button>
    ) : stage === "working" || error ? (
      <Button onClick={handleCancel}>{error ? t("common.close") : t("common.cancel")}</Button>
    ) : (
      <>
        <Button onClick={handleCancel}>{t("common.cancel")}</Button>
        <span style={{ flex: 1 }} />
        <Button onClick={handleRetry} disabled={!currentPhrase}>
          {t("train.retry")}
        </Button>
        <Button variant="primary" onClick={handleSkip} disabled={!currentPhrase}>
          {t("train.skip")}
        </Button>
      </>
    );

  return (
    <Modal
      title={t("train.title")}
      onClose={handleCancel}
      persistent={stage !== "result"}
      className="train-modal"
      footer={footer}
    >
      {error && <Banner kind="error">{error}</Banner>}

      {!error && stage === "phrase" && total === 0 && (
        <div className="train-center">
          <p className="muted">{t("common.loading")}</p>
        </div>
      )}

      {!error && stage === "phrase" && currentPhrase && (
        <div className="train-body">
          <div className="train-progress-head">
            <span className="train-progress-label">
              {t("train.progress", { n: shownNum, total })}
            </span>
            <span className="train-kind-badge">{phraseKindLabel(currentPhrase.kind)}</span>
          </div>
          <div className="progress-bar" aria-hidden="true">
            <div className="progress-fill" style={{ width: `${progressPct}%` }} />
          </div>

          <div className={`train-phrase-card is-${phraseState}`}>
            <div className="train-phrase-text">{currentPhrase.text}</div>
            <div className={`train-phrase-status is-${phraseState}`}>
              {phraseState === "listening" && (
                <>
                  <span className="train-live-dot" aria-hidden="true" />
                  <span>{t("train.listening")}</span>
                </>
              )}
              {phraseState === "empty" && <span>{t("train.empty")}</span>}
              {phraseState === "done" && <span>{t("train.recorded")}</span>}
            </div>
          </div>

          <div className="train-level-row">
            <span className="train-level-label">{t("train.mic_level")}</span>
            <div
              className="train-level-track"
              role="progressbar"
              aria-label={t("train.mic_level")}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={levelPct}
            >
              <div className="train-level-fill" style={{ width: `${levelPct}%` }} />
            </div>
          </div>

          <div className="train-keep-row">
            <div className="train-keep-copy">
              <span className="train-keep-title">{t("train.keep_recordings")}</span>
              <span className="train-keep-hint">{t("train.keep_hint")}</span>
            </div>
            <Switch
              checked={keepRecordings}
              aria-label={t("train.keep_recordings")}
              onChange={setKeepRecordings}
            />
          </div>
        </div>
      )}

      {!error && stage === "working" && (
        <div className="train-center train-working">
          <div className="train-ring-frame">
            <RingFace
              state="think"
              variant="mini"
              size={64}
              freezeAtSec={freezeAt}
              aria-label={t("train.learning")}
            />
          </div>
          <div className="train-status-title">{t("train.learning")}</div>
          <p className="muted train-status-note">{t("train.local_only")}</p>
        </div>
      )}

      {!error && stage === "result" && result && (
        <div className="train-center train-result">
          <div className="train-ring-frame">
            <RingFace
              state="happy"
              variant="mini"
              size={64}
              freezeAtSec={freezeAt}
              aria-label={t("ring.state.happy")}
            />
          </div>
          <div className="train-result-score">
            {`${result.after} / ${result.of}`}
          </div>
          <div className="train-status-title">
            {t("train.result", { after: result.after, of: result.of, before: result.before })}
          </div>
          <p className="muted train-status-note">{t("train.result_note")}</p>
          <p className="muted train-status-note">
            {t(keepRecordings ? "train.kept_summary" : "train.deleted_summary")}
          </p>
        </div>
      )}
    </Modal>
  );
}
