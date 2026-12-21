import { useEffect, useMemo, useState } from "react";
import {
  locale,
  t,
  tVoice,
  type AgentStatus,
  type DeviceInfo,
  type FaceInfo,
  type Language,
  type TaskCard,
  type VoiceStatus,
} from "@aisana/shared";
import { RingFace, type RingState } from "@aisana/ui";
import { call, onFace, onTaskChanged } from "../ipc";
import Button from "../ui/Button";
import Modal from "../ui/Modal";
import PhIcon from "../ui/PhIcon";
import CommandsTab from "./CommandsTab";
import ScreenHelpTab from "./ScreenHelpTab";
import { greetingKeyForHour } from "./HomeTab";
import { VOICE_COMMAND_GROUPS } from "./voiceCommandsData";

export type TalkCardState = TaskCard["state"];
export type TalkStepState = TaskCard["steps"][number]["state"];

export interface TalkTabProps {
  onNavigate?: (target: string) => void;
  theme?: "light" | "dark";
  initialStatus?: AgentStatus | null;
  initialVoice?: VoiceStatus | null;
  initialFace?: FaceInfo | null;
  initialCards?: TaskCard[];
  initialModal?: "commands" | "screen_help" | null;
}

const MAX_FEED_CARDS = 30;

function statusPillMeta(state: TalkCardState) {
  switch (state) {
    case "working":
      return { key: "talk.status_working" as const, cls: "work", icon: "circle-notch" };
    case "paused":
      return { key: "talk.status_paused" as const, cls: "warn", icon: "pause-circle" };
    case "confirm":
      return { key: "talk.status_confirm" as const, cls: "warn", icon: "warning-circle" };
    case "done":
      return { key: "talk.status_done" as const, cls: "ok", icon: "check-circle" };
    case "failed":
      return { key: "talk.status_failed" as const, cls: "err", icon: "x-circle" };
    case "cancelled":
      return { key: "talk.status_cancelled" as const, cls: "muted", icon: "minus-circle" };
    case "not_understood":
      return { key: "talk.status_unknown" as const, cls: "muted", icon: "question" };
  }
}

function stepIcon(state: TalkStepState): string {
  switch (state) {
    case "done":
      return "check-circle";
    case "running":
      return "circle-notch";
    case "failed":
      return "x-circle";
    case "skipped":
      return "skip-forward";
    default:
      return "circle";
  }
}

function sourceIcon(source: TaskCard["source"]): string {
  if (source === "text") return "keyboard";
  if (source === "phone") return "device-mobile";
  return "microphone";
}

function isActiveCard(card: TaskCard): boolean {
  return card.state === "working" || card.state === "confirm" || card.state === "paused";
}

function upsertCard(list: TaskCard[], next: TaskCard): TaskCard[] {
  const without = list.filter((c) => c.id !== next.id);
  return [next, ...without].sort((a, b) => b.startedAt - a.startedAt).slice(0, MAX_FEED_CARDS);
}

function ringStateForTalk(face: FaceInfo | null, voice: VoiceStatus | null): RingState {
  if (voice?.state === "downloading") return "work";
  if (voice?.state === "loading") return "think";
  if (voice?.state === "off") return "muted";
  return face?.state ?? "idle";
}

function errorMessageForText(err: unknown): string {
  const raw = err instanceof Error ? err.message : String(err);
  if (raw.includes("busy")) return t("talk.error_busy");
  if (raw.includes("invalid_args")) return t("talk.error_invalid");
  return raw;
}

/**
 * T71.3 / T71.3b (D-61, PROTOCOL §9): Main "Talk" screen wired to `tasks_recent`, `task_changed`,
 * `voice_text`, `voice_confirm` (including `physicalOnly`), and `task_stop`.
 */
export default function TalkTab({
  onNavigate,
  theme,
  initialStatus,
  initialVoice,
  initialFace,
  initialCards,
  initialModal = null,
}: TalkTabProps) {
  const [status, setStatus] = useState<AgentStatus | null>(initialStatus ?? null);
  const [devices, setDevices] = useState<DeviceInfo[] | null>(null);
  const [voice, setVoice] = useState<VoiceStatus | null>(initialVoice ?? null);
  const [face, setFace] = useState<FaceInfo | null>(initialFace ?? null);
  const [cards, setCards] = useState<TaskCard[]>(initialCards ?? []);
  const [draft, setDraft] = useState("");
  const [sending, setSending] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [openModal, setOpenModal] = useState<"commands" | "screen_help" | null>(initialModal);
  const [activeStepsCardId, setActiveStepsCardId] = useState<string | null>(null);
  const [dismissedStepsId, setDismissedStepsId] = useState<string | null>(null);

  useEffect(() => {
    if (initialStatus === undefined) {
      call("get_status").then(setStatus, () => {});
      call("list_devices").then(setDevices, () => setDevices([]));
    }
    if (initialVoice === undefined) call("voice_status").then(setVoice, () => {});
    if (initialFace === undefined) call("face_get").then(setFace, () => {});
    let live = true;
    let off: (() => void) | undefined;
    void onFace((next) => {
      if (live) setFace(next);
    }).then((fn) => {
      if (live) off = fn;
      else fn();
    }, () => {});
    return () => {
      live = false;
      off?.();
    };
  }, [initialStatus, initialVoice, initialFace]);

  useEffect(() => {
    if (initialCards !== undefined) return;
    let live = true;
    let off: (() => void) | undefined;
    void call("tasks_recent").then((list) => {
      if (live) setCards(list);
    }, () => {});
    void onTaskChanged((card) => {
      if (!live) return;
      setCards((prev) => upsertCard(prev, card));
      if (card.steps.length > 0 && isActiveCard(card)) {
        setDismissedStepsId((d) => (d === card.id ? d : null));
      }
    }).then((fn) => {
      if (live) off = fn;
      else fn();
    }, () => {});
    return () => {
      live = false;
      off?.();
    };
  }, [initialCards]);

  useEffect(() => {
    const onOpenCommands = () => setOpenModal("commands");
    const onOpenScreenHelp = () => setOpenModal("screen_help");
    window.addEventListener("aisana:open-commands", onOpenCommands);
    window.addEventListener("aisana:open-screen-help", onOpenScreenHelp);
    return () => {
      window.removeEventListener("aisana:open-commands", onOpenCommands);
      window.removeEventListener("aisana:open-screen-help", onOpenScreenHelp);
    };
  }, []);

  const resolvedTheme: "light" | "dark" =
    theme ?? (typeof document !== "undefined" && document.documentElement.dataset.windowTheme === "light" ? "light" : "dark");

  const ringState = ringStateForTalk(face, voice);
  const greetingKey = greetingKeyForHour(new Date().getHours());
  const activeLang = locale() as Language;

  const dateLabel = useMemo(() => {
    try {
      return new Date().toLocaleDateString(activeLang, { weekday: "long", day: "numeric", month: "long" });
    } catch {
      return "";
    }
  }, [activeLang]);

  const suggestions = useMemo(() => {
    const groups = VOICE_COMMAND_GROUPS.filter((g) => g.examples.length > 0);
    return groups.slice(0, 3).map((g) => {
      const ex = g.examples[0]!;
      return ex.key ? t(ex.key) : activeLang === "ru" ? ex.ru : ex.en;
    });
  }, [activeLang]);

  // Auto-open the slide-out steps panel while a multi-step task is working/confirming/paused.
  const autoStepsCard = cards.find((c) => isActiveCard(c) && c.steps.length > 0 && c.id !== dismissedStepsId) ?? null;
  const manualStepsCard = activeStepsCardId ? cards.find((c) => c.id === activeStepsCardId && c.steps.length > 0) ?? null : null;
  const activeStepsCard = manualStepsCard ?? autoStepsCard;

  const typing = draft.trim().length > 0;
  const needsFirstPhone = devices !== null ? devices.length === 0 : status !== null && status.clients.length === 0;
  const quiet = cards.length === 0;

  const triggerSpeak = async () => {
    setDraft("");
    setNotice(null);
    try {
      if (voice?.state === "off") {
        setVoice(await call("voice_enable"));
      } else {
        await call("voice_listen");
      }
    } catch {
      // Status line reflects the error.
    }
  };

  const submitText = async () => {
    const text = draft.trim();
    if (!text || sending) return;
    setSending(true);
    setNotice(null);
    try {
      await call("voice_text", { text });
      setDraft("");
      // Refresh in case the initial task_changed event arrived before subscription settled.
      void call("tasks_recent").then((list) => setCards(list), () => {});
    } catch (err) {
      setNotice(errorMessageForText(err));
    } finally {
      setSending(false);
    }
  };

  const onComposerSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (typing) {
      void submitText();
      return;
    }
    void triggerSpeak();
  };

  const confirmTask = (id: string, yes: boolean) => {
    void call("voice_confirm", { id, yes }).catch(() => {});
  };

  const stopTask = (id: string) => {
    void call("task_stop", { id }).catch(() => {});
  };

  const renderConfirmBlock = (card: TaskCard, compact = false) => {
    const confirmText = card.confirm ? tVoice(card.confirm.key, card.confirm.args, card.confirm.text) : undefined;
    const physicalOnly = Boolean(card.confirm?.physicalOnly);
    return (
      <div className={compact ? "talk-steps-confirm" : "talk-confirm-box"}>
        {confirmText && <div className="talk-confirm-text">{confirmText}</div>}
        {physicalOnly && (
          <div className="talk-physical-only">
            <PhIcon name="hand-pointing" size={14} />
            <span>{t("talk.confirm_physical_only")}</span>
          </div>
        )}
        <div className={compact ? "talk-steps-actions" : "talk-card-actions"}>
          <Button variant="primary" onClick={() => confirmTask(card.id, true)}>
            {t("voice.yes")}
          </Button>
          <Button variant="secondary" onClick={() => confirmTask(card.id, false)}>
            {t("common.cancel")}
          </Button>
          <Button variant="secondary" onClick={() => stopTask(card.id)}>
            <PhIcon name="stop" size={13} />
            {t("island.stop")}
          </Button>
        </div>
      </div>
    );
  };

  return (
    <div className={`talk-layout${activeStepsCard ? " has-steps" : ""}`}>
      <div className="talk-main">
        {quiet ? (
          <section className="talk-hero-quiet">
            <div className="talk-orb-large">
              <RingFace
                state={ringState}
                variant="mini"
                theme={resolvedTheme}
                size={164}
                progress={face?.progress}
                level={face?.level}
              />
            </div>
            {dateLabel && <div className="home-eyebrow">{dateLabel}</div>}
            <h1 className="home-greeting">{t(greetingKey)}</h1>
            {needsFirstPhone && (
              <div className="talk-onboarding-cta">
                <Button variant="primary" onClick={() => onNavigate?.("phone")}>
                  <PhIcon name="device-mobile" size={16} />
                  {t("home.cta.connect_phone")}
                </Button>
              </div>
            )}
            <div className="talk-chips">
              {suggestions.map((phrase) => (
                <button
                  key={phrase}
                  type="button"
                  className="talk-chip"
                  onClick={() => void triggerSpeak()}
                >
                  {phrase}
                </button>
              ))}
            </div>
            <div className="talk-hero-links">
              <button type="button" className="home-card-link" onClick={() => setOpenModal("commands")}>
                {t("talk.what_i_can_do")} →
              </button>
              <button type="button" className="home-card-link" onClick={() => setOpenModal("screen_help")}>
                {t("talk.screen_help")}
              </button>
            </div>
          </section>
        ) : (
          <header className="talk-header">
            <div className="talk-header-left">
              <RingFace
                state={ringState}
                variant="mini"
                theme={resolvedTheme}
                size={48}
                progress={face?.progress}
                level={face?.level}
              />
              <div>
                <h1 className="talk-title">{t("nav.talk")}</h1>
                <div className="muted">{t("talk.subtitle")}</div>
              </div>
            </div>
            <div className="talk-header-actions">
              {needsFirstPhone && (
                <Button variant="primary" onClick={() => onNavigate?.("phone")}>
                  <PhIcon name="device-mobile" size={15} />
                  {t("home.cta.connect_phone")}
                </Button>
              )}
              <Button variant="secondary" onClick={() => setOpenModal("commands")}>
                <PhIcon name="chat-circle-text" size={15} />
                {t("talk.what_i_can_do")}
              </Button>
              <Button variant="secondary" onClick={() => setOpenModal("screen_help")}>
                <PhIcon name="monitor" size={15} />
                {t("talk.screen_help")}
              </Button>
            </div>
          </header>
        )}

        {cards.length > 0 && (
          <div className="talk-feed" role="list">
            {cards.map((card) => {
              const pill = statusPillMeta(card.state);
              const hasSteps = card.steps.length > 0;
              const replyText = tVoice(card.replyKey, card.replyArgs, card.reply);
              const time = new Date(card.startedAt).toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" });
              return (
                <article
                  key={card.id}
                  role="listitem"
                  className={`talk-card ${card.state}${hasSteps ? " clickable" : ""}`}
                  onClick={() => {
                    if (!hasSteps) return;
                    setDismissedStepsId(null);
                    setActiveStepsCardId(card.id);
                  }}
                >
                  <div className="talk-card-top">
                    <span className={`talk-pill ${pill.cls}`}>
                      <PhIcon name={pill.icon} size={13} />
                      {t(pill.key)}
                    </span>
                    <span className="talk-card-meta muted">
                      <PhIcon name={sourceIcon(card.source)} size={12} className="talk-source-icon" />
                      {time}
                    </span>
                  </div>
                  <div className="talk-card-req">{card.heard}</div>
                  {replyText && card.state !== "confirm" && <div className="muted">{replyText}</div>}
                  {card.state === "confirm" && (
                    <div onClick={(e) => e.stopPropagation()}>{renderConfirmBlock(card)}</div>
                  )}
                  {(card.state === "working" || card.state === "paused") && (
                    <div className="talk-card-actions" onClick={(e) => e.stopPropagation()}>
                      <Button variant="secondary" onClick={() => stopTask(card.id)}>
                        <PhIcon name="stop" size={13} />
                        {t("island.stop")}
                      </Button>
                    </div>
                  )}
                </article>
              );
            })}
          </div>
        )}

        <form className="talk-composer" onSubmit={onComposerSubmit}>
          <RingFace
            state={typing ? "muted" : ringState}
            variant="mini"
            theme={resolvedTheme}
            size={34}
            progress={face?.progress}
            level={typing ? 0 : face?.level}
          />
          <input
            type="text"
            className="talk-composer-input"
            value={draft}
            disabled={sending}
            onChange={(e) => {
              setDraft(e.target.value);
              if (notice) setNotice(null);
            }}
            placeholder={t("talk.input_placeholder")}
            aria-label={t("talk.input_placeholder")}
          />
          {typing && (
            <span className="talk-mic-paused" title={t("talk.mic_paused_typing")} aria-label={t("talk.mic_paused_typing")}>
              <PhIcon name="microphone-slash" size={16} />
            </span>
          )}
          {typing && (
            <Button variant="secondary" type="submit" disabled={sending}>
              <PhIcon name="paper-plane-right" size={15} />
              {t("talk.btn_send")}
            </Button>
          )}
          <Button
            variant="primary"
            type="button"
            onClick={() => void triggerSpeak()}
            title={typing ? t("talk.mic_paused_typing") : t("talk.btn_say")}
          >
            <PhIcon name="microphone" size={15} />
            {t("talk.btn_say")}
          </Button>
        </form>
        {notice && (
          <p className="talk-composer-notice" role="status">
            {notice}
          </p>
        )}
      </div>

      {activeStepsCard && activeStepsCard.steps.length > 0 && (
        <aside className="talk-steps-panel" aria-label={t("talk.steps_title")}>
          <div className="talk-steps-head">
            <h3>{t("talk.steps_title")}</h3>
            <button
              type="button"
              className="btn-icon"
              aria-label={t("common.close")}
              onClick={() => {
                setActiveStepsCardId(null);
                setDismissedStepsId(activeStepsCard.id);
              }}
            >
              <PhIcon name="x" size={16} />
            </button>
          </div>
          <div className="talk-steps-req">{activeStepsCard.heard}</div>
          <ul className="talk-steps-list">
            {activeStepsCard.steps.map((step, i) => (
              <li key={i} className={`talk-step-item ${step.state}`}>
                <PhIcon name={stepIcon(step.state)} size={15} />
                <span>{tVoice(step.key, step.args, step.label) ?? ""}</span>
              </li>
            ))}
          </ul>
          {activeStepsCard.state === "confirm" && renderConfirmBlock(activeStepsCard, true)}
          {(activeStepsCard.state === "working" || activeStepsCard.state === "paused") && (
            <div className="talk-steps-actions">
              <Button variant="secondary" onClick={() => stopTask(activeStepsCard.id)}>
                <PhIcon name="stop" size={13} />
                {t("island.stop")}
              </Button>
            </div>
          )}
        </aside>
      )}

      {openModal === "commands" && (
        <Modal title={t("talk.what_i_can_do")} onClose={() => setOpenModal(null)}>
          <CommandsTab />
        </Modal>
      )}
      {openModal === "screen_help" && (
        <Modal title={t("talk.screen_help")} onClose={() => setOpenModal(null)}>
          <ScreenHelpTab />
        </Modal>
      )}
    </div>
  );
}
