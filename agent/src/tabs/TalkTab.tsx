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

function isActiveCard(card: TaskCard): boolean {
  return card.state === "working" || card.state === "confirm" || card.state === "paused";
}

function isWaitingOnUser(state: TalkCardState): boolean {
  return state === "confirm" || state === "paused";
}

function statusWord(state: TalkCardState, lang: string): string {
  switch (state) {
    case "working":
      return t("talk.status_working").toLocaleLowerCase(lang);
    case "paused":
      return t("talk.status_paused").toLocaleLowerCase(lang);
    case "confirm":
      return t("talk.waiting_reply");
    case "done":
      return t("talk.status_done").toLocaleLowerCase(lang);
    case "failed":
      return t("talk.status_failed").toLocaleLowerCase(lang);
    case "cancelled":
      return t("talk.status_cancelled").toLocaleLowerCase(lang);
    case "not_understood":
      return t("talk.status_unknown").toLocaleLowerCase(lang);
  }
}

function stepIcon(state: TalkStepState): string {
  switch (state) {
    case "done":
      return "check";
    case "running":
      return "circle-notch";
    case "failed":
      return "x";
    case "skipped":
      return "minus";
    default:
      return "circle";
  }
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
 * Extracts a verb + object label from a confirmation prompt (DESIGN §14.5:
 * primary button names the action, never "Yes").
 */
function confirmActionLabel(resolvedText?: string): string {
  const text = resolvedText ?? "";
  const quoted = text.match(/«([^»]{2,40})»|“([^”]{2,40})”|"([^"]{2,40})"/);
  const picked = (quoted?.[1] ?? quoted?.[2] ?? quoted?.[3] ?? "").trim();
  if (picked) return picked;
  return t("talk.btn_confirm_action");
}

function isDestructiveConfirm(label: string, text?: string): boolean {
  return /\b(delete|remove|erase|clear|wipe)\b|удалить|удали|очистить|сбросить|жою/i.test(`${label} ${text ?? ""}`);
}

function stepsProgressPercent(steps: TaskCard["steps"]): number {
  if (steps.length === 0) return 0;
  const done = steps.filter((s) => s.state === "done" || s.state === "skipped").length;
  const hasRunning = steps.some((s) => s.state === "running");
  const pct = (done / steps.length) * 100;
  return hasRunning ? Math.max(pct + 50 / steps.length, 10) : pct;
}

/**
 * T71.3 / T71.3b / T71.4 (D-61, DESIGN §14): Quiet "Talk" screen.
 * Monochrome + single accent, hairline cards, 3 type sizes (22/15/13),
 * status dot + word (no pills, no orange/green), single-line completed history,
 * verb+object confirmation only inside the steps panel when open.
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
  const [expandedHistoryId, setExpandedHistoryId] = useState<string | null>(null);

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

  // Auto-open the slide-out steps panel while a multi-step task is active.
  const autoStepsCard = cards.find((c) => isActiveCard(c) && c.steps.length > 0 && c.id !== dismissedStepsId) ?? null;
  const manualStepsCard = activeStepsCardId ? cards.find((c) => c.id === activeStepsCardId && c.steps.length > 0) ?? null : null;
  const activeStepsCard = manualStepsCard ?? autoStepsCard;

  const activeCards = cards.filter(isActiveCard);
  const historyCards = cards.filter((c) => !isActiveCard(c));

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

  const openSteps = (card: TaskCard) => {
    if (card.steps.length === 0) return;
    setDismissedStepsId(null);
    setActiveStepsCardId(card.id);
  };

  const renderConfirmBlock = (card: TaskCard) => {
    const confirmText = card.confirm ? tVoice(card.confirm.key, card.confirm.args, card.confirm.text) : undefined;
    const actionLabel = confirmActionLabel(confirmText);
    const destructive = isDestructiveConfirm(actionLabel, confirmText);
    const physicalOnly = Boolean(card.confirm?.physicalOnly);
    return (
      <div className="talk-confirm-block">
        {confirmText && <div className="talk-meta-text">{confirmText}</div>}
        {physicalOnly && <div className="talk-meta-text">{t("talk.confirm_physical_only")}</div>}
        <div className="talk-confirm-actions">
          <button
            type="button"
            className={`talk-btn-primary${destructive ? " is-destructive" : ""}`}
            onClick={() => confirmTask(card.id, true)}
          >
            {actionLabel}
          </button>
          <button type="button" className="talk-btn-text" onClick={() => confirmTask(card.id, false)}>
            {t("common.cancel")}
          </button>
        </div>
      </div>
    );
  };

  const renderMetaLine = (card: TaskCard) => {
    const time =
      card.state === "working"
        ? t("talk.status_now")
        : new Date(card.startedAt).toLocaleTimeString(activeLang, { hour: "2-digit", minute: "2-digit" });
    const waiting = isWaitingOnUser(card.state);
    return (
      <div className="talk-card-meta">
        {waiting && <span className="talk-status-dot" aria-hidden="true" />}
        <span>{time}</span>
        <span aria-hidden="true">·</span>
        <span>{statusWord(card.state, activeLang)}</span>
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
            {dateLabel && <div className="talk-meta-text">{dateLabel}</div>}
            <h1 className="talk-title">{t(greetingKey)}</h1>
            {needsFirstPhone && (
              <div className="talk-onboarding-cta">
                <button type="button" className="talk-btn-primary" onClick={() => onNavigate?.("phone")}>
                  {t("home.cta.connect_phone")}
                </button>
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
              <button type="button" className="talk-btn-text" onClick={() => setOpenModal("commands")}>
                {t("talk.what_i_can_do")} →
              </button>
              <button type="button" className="talk-btn-text" onClick={() => setOpenModal("screen_help")}>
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
                size={36}
                progress={face?.progress}
                level={face?.level}
              />
              <h1 className="talk-title">{t("nav.talk")}</h1>
            </div>
            <div className="talk-header-actions">
              {needsFirstPhone && (
                <button type="button" className="talk-btn-primary" onClick={() => onNavigate?.("phone")}>
                  {t("home.cta.connect_phone")}
                </button>
              )}
              <button type="button" className="talk-btn-text" onClick={() => setOpenModal("commands")}>
                {t("talk.what_i_can_do")}
              </button>
              <button type="button" className="talk-btn-text" onClick={() => setOpenModal("screen_help")}>
                {t("talk.screen_help")}
              </button>
            </div>
          </header>
        )}

        {cards.length > 0 && (
          <div className="talk-feed" role="list">
            {activeCards.map((card) => {
              const hasSteps = card.steps.length > 0;
              const panelOpenForThis = activeStepsCard?.id === card.id;
              const replyText = tVoice(card.replyKey, card.replyArgs, card.reply);
              return (
                <article
                  key={card.id}
                  role="listitem"
                  className={`talk-card${hasSteps ? " is-clickable" : ""}`}
                  onClick={() => openSteps(card)}
                >
                  <div className="talk-card-top">
                    {renderMetaLine(card)}
                    {!panelOpenForThis && (card.state === "working" || card.state === "paused") && (
                      <button
                        type="button"
                        className="talk-icon-btn"
                        aria-label={t("island.stop")}
                        title={t("island.stop")}
                        onClick={(e) => {
                          e.stopPropagation();
                          stopTask(card.id);
                        }}
                      >
                        <PhIcon name="stop" size={16} />
                      </button>
                    )}
                  </div>
                  <div className="talk-card-req">{card.heard}</div>
                  {replyText && card.state !== "confirm" && <div className="talk-meta-text">{replyText}</div>}
                  {card.state === "confirm" &&
                    (panelOpenForThis ? (
                      <button
                        type="button"
                        className="talk-inline-link"
                        onClick={(e) => {
                          e.stopPropagation();
                          openSteps(card);
                        }}
                      >
                        {t("talk.waiting_reply")} →
                      </button>
                    ) : (
                      <div onClick={(e) => e.stopPropagation()}>{renderConfirmBlock(card)}</div>
                    ))}
                </article>
              );
            })}

            {historyCards.length > 0 && (
              <div className="talk-history" role="list">
                {historyCards.map((card) => {
                  const time = new Date(card.startedAt).toLocaleTimeString(activeLang, {
                    hour: "2-digit",
                    minute: "2-digit",
                  });
                  const replyText = tVoice(card.replyKey, card.replyArgs, card.reply);
                  const expanded = expandedHistoryId === card.id;
                  const canExpand = Boolean(replyText) || card.steps.length > 0;
                  return (
                    <div key={card.id} role="listitem" className="talk-history-item">
                      <button
                        type="button"
                        className="talk-history-row"
                        aria-expanded={canExpand ? expanded : undefined}
                        onClick={() => {
                          if (card.steps.length > 0) {
                            openSteps(card);
                          }
                          if (replyText) {
                            setExpandedHistoryId((cur) => (cur === card.id ? null : card.id));
                          }
                        }}
                      >
                        <span className="talk-history-time">{time}</span>
                        <span aria-hidden="true">·</span>
                        <span className="talk-history-heard">{card.heard}</span>
                        <span aria-hidden="true">·</span>
                        <span className="talk-history-outcome">{statusWord(card.state, activeLang)}</span>
                      </button>
                      {expanded && replyText && <div className="talk-history-detail">{replyText}</div>}
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        )}

        <form className="talk-composer" onSubmit={onComposerSubmit}>
          <RingFace
            state={typing ? "muted" : ringState}
            variant="mini"
            theme={resolvedTheme}
            size={30}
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
            <button type="submit" className="talk-btn-text" disabled={sending}>
              {t("talk.btn_send")}
            </button>
          )}
          <button
            type="button"
            className="talk-composer-say"
            onClick={() => void triggerSpeak()}
            title={typing ? t("talk.mic_paused_typing") : t("talk.btn_say")}
          >
            {t("talk.btn_say")}
          </button>
        </form>
        {notice && (
          <p className="talk-composer-notice" role="status">
            {notice}
          </p>
        )}
      </div>

      {activeStepsCard && activeStepsCard.steps.length > 0 && (
        <aside className="talk-steps-panel" aria-label={t("talk.steps_title")}>
          <div className="talk-steps-progress" aria-hidden="true">
            <div
              className="talk-steps-progress-fill"
              style={{ width: `${stepsProgressPercent(activeStepsCard.steps)}%` }}
            />
          </div>
          <div className="talk-steps-head">
            <h2 className="talk-steps-title">{t("talk.steps_title")}</h2>
            <div className="talk-steps-head-actions">
              {isActiveCard(activeStepsCard) && (
                <button
                  type="button"
                  className="talk-icon-btn"
                  aria-label={t("island.stop")}
                  title={t("island.stop")}
                  onClick={() => stopTask(activeStepsCard.id)}
                >
                  <PhIcon name="stop" size={16} />
                </button>
              )}
              <button
                type="button"
                className="talk-icon-btn"
                aria-label={t("common.close")}
                title={t("common.close")}
                onClick={() => {
                  setActiveStepsCardId(null);
                  setDismissedStepsId(activeStepsCard.id);
                }}
              >
                <PhIcon name="x" size={16} />
              </button>
            </div>
          </div>
          <div className="talk-meta-text">{activeStepsCard.heard}</div>
          <ul className="talk-steps-list">
            {activeStepsCard.steps.map((step, i) => (
              <li key={i} className={`talk-step-item is-${step.state}`}>
                <PhIcon
                  name={stepIcon(step.state)}
                  size={16}
                  className={step.state === "running" ? "talk-spin" : undefined}
                />
                <span>{tVoice(step.key, step.args, step.label) ?? ""}</span>
              </li>
            ))}
          </ul>
          {activeStepsCard.state === "confirm" && renderConfirmBlock(activeStepsCard)}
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
