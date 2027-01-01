import { useEffect, useMemo, useRef, useState } from "react";
import {
  CONFIRM_ACTIONS,
  confirmAction,
  getLanguage,
  locale,
  t,
  tVoice,
  type AgentStatus,
  type DeviceInfo,
  type FaceInfo,
  type Language,
  type SmartMode,
  type TaskCard,
  type VoiceStatus,
} from "@aisana/shared";
import { ChoiceOptions, RingFace, validChoices, type RingState } from "@aisana/ui";
import { call, listen, onAssistChanged, onFace, onTaskChanged, onVoiceStatus } from "../ipc";
import Button from "../ui/Button";
import { formatDateTime } from "../ui/formatDate";
import Modal from "../ui/Modal";
import PhIcon from "../ui/PhIcon";
import Switch from "../ui/Switch";
import VoiceComposer from "../ui/VoiceComposer";
import VoiceDownloadBar from "../ui/VoiceDownloadBar";
import CommandsTab from "./CommandsTab";
import ScreenHelpTab from "./ScreenHelpTab";
import { AgentAnswer } from "./AgentAnswer";
import { formatTaskCardTitle, formatTaskStepLabel } from "./agentCardText";
import SmartTaskCard from "./SmartTaskCard";
import type { SmartTaskCardData } from "./smartModeSample";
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
  initialShowOnly?: boolean;
  /** Optional override for tests verifying closed vs open steps panel. */
  initialStepsDismissedId?: string | null;
  /** T73.2 Stage A: optional sample smart task cards (hidden when omitted). */
  smartCards?: SmartTaskCardData[];
  /** T80.17: optional overrides for tests/screenshots. */
  initialSmartMode?: SmartMode | null;
  initialShowVoiceReady?: boolean;
}

export const SMART_NUDGE_KEY = "aisana.smart.nudge.dismissed.v1";

function safeStorage(): Storage | undefined {
  try {
    return window.localStorage;
  } catch {
    return undefined;
  }
}

export function smartNudgeDismissed(storage: Pick<Storage, "getItem"> | undefined = safeStorage()): boolean {
  try {
    return storage?.getItem(SMART_NUDGE_KEY) === "1";
  } catch {
    return false;
  }
}

export function dismissSmartNudge(storage: Pick<Storage, "setItem"> | undefined = safeStorage()): void {
  try {
    storage?.setItem(SMART_NUDGE_KEY, "1");
  } catch {
    // storage blocked
  }
}

/** T80.17: shown once after the first completed request, only while smart mode is off. */
export function shouldShowSmartNudge(
  cards: readonly Pick<TaskCard, "state">[],
  smartMode: Pick<SmartMode, "use"> | null | undefined,
  dismissed: boolean,
): boolean {
  if (dismissed || !smartMode || smartMode.use !== "off") return false;
  return cards.some((c) => c.state === "done");
}

/** T80.17: three phrases verified against shared/voice/*.json with needs_model() == false. */
export function noModelPhrases(): string[] {
  return [t("talk.no_model_time"), t("talk.no_model_calc"), t("talk.no_model_louder")];
}

const MAX_FEED_CARDS = 30;

function hasChoices(card: TaskCard): boolean {
  return validChoices(card.choices) !== null;
}

function isActiveCard(card: TaskCard): boolean {
  return card.state === "working" || card.state === "confirm" || card.state === "paused" || hasChoices(card);
}

function isWaitingOnUser(state: TalkCardState, waitingChoices = false): boolean {
  return state === "confirm" || state === "paused" || waitingChoices;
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
function confirmActionLabel(card: TaskCard, resolvedText?: string): string {
  // T75.7: a card of the PC has the button of the island, and the same words answer it.
  if (card.confirm?.key && card.confirm.key in CONFIRM_ACTIONS) {
    return t(confirmAction(card.confirm.key));
  }
  const text = resolvedText ?? "";
  const buttonMatch = text.match(/(?:кнопку|button|нажать|press|click)\s+[«“"]([^»”"]{2,40})[»”"]/i);
  if (buttonMatch?.[1]) return buttonMatch[1].trim();
  if (/:\s*[«“"]/.test(text)) return t("talk.btn_send");
  const quoted = text.match(/«([^»]{2,40})»|“([^”]{2,40})”|"([^"]{2,40})"/);
  const picked = (quoted?.[1] ?? quoted?.[2] ?? quoted?.[3] ?? "").trim();
  if (picked) return picked;
  return t("talk.btn_confirm_action");
}

/** «Say "send" or "cancel"»: the words of the two buttons; German nouns keep their capital. */
function sayHint(yes: string): string {
  const word = (label: string) => (getLanguage() === "de" ? label : label.toLocaleLowerCase(getLanguage()));
  return t("island.say_hint", { yes: word(yes), no: word(t("common.cancel")) });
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
 * T71.3 / T71.3b / T71.4 / T71.4b (D-61, DESIGN §14.1–§14.14): Quiet "Talk" screen.
 * One Aisana orb on screen (32 px voice button in the 52 px capsule composer);
 * monochrome + single accent; hairline cards; 3 type sizes (22/15/13);
 * status dot + word; 2 px running line on working cards; "Continue" + "Stop" on paused cards;
 * confirmation returns to the card when the steps panel is closed; quiet "Show only" toggle.
 */
export default function TalkTab({
  onNavigate,
  theme,
  initialStatus,
  initialVoice,
  initialFace,
  initialCards,
  initialModal = null,
  initialShowOnly,
  initialStepsDismissedId = null,
  smartCards,
  initialSmartMode,
  initialShowVoiceReady = false,
}: TalkTabProps) {
  const [status, setStatus] = useState<AgentStatus | null>(initialStatus ?? null);
  const [devices, setDevices] = useState<DeviceInfo[] | null>(null);
  const [voice, setVoice] = useState<VoiceStatus | null>(initialVoice ?? null);
  const [voiceBusy, setVoiceBusy] = useState(false);
  const [showVoiceReady, setShowVoiceReady] = useState(initialShowVoiceReady);
  const prevVoiceState = useRef<VoiceStatus["state"] | undefined>(initialVoice?.state);
  const [smartMode, setSmartMode] = useState<SmartMode | null>(initialSmartMode ?? null);
  const [nudgeDismissed, setNudgeDismissed] = useState<boolean>(() => smartNudgeDismissed());
  const [face, setFace] = useState<FaceInfo | null>(initialFace ?? null);
  const [cards, setCards] = useState<TaskCard[]>(initialCards ?? []);
  const [showOnly, setShowOnly] = useState<boolean>(initialShowOnly ?? false);
  const [draft, setDraft] = useState("");
  const [sending, setSending] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [openModal, setOpenModal] = useState<"commands" | "screen_help" | null>(initialModal);
  const [activeStepsCardId, setActiveStepsCardId] = useState<string | null>(null);
  const [dismissedStepsId, setDismissedStepsId] = useState<string | null>(initialStepsDismissedId);
  const [expandedHistoryId, setExpandedHistoryId] = useState<string | null>(null);

  useEffect(() => {
    if (initialStatus === undefined) {
      call("get_status").then(setStatus, () => {});
      call("list_devices").then(setDevices, () => setDevices([]));
    }
    if (initialVoice === undefined) call("voice_status").then(setVoice, () => {});
    if (initialFace === undefined) call("face_get").then(setFace, () => {});
    let live = true;
    let offFace: (() => void) | undefined;
    let offVoice: (() => void) | undefined;
    void onFace((next) => {
      if (live) setFace(next);
    }).then((fn) => {
      if (live) offFace = fn;
      else fn();
    }, () => {});
    if (initialVoice === undefined) {
      void onVoiceStatus((next) => {
        if (!live) return;
        const prev = prevVoiceState.current;
        if ((prev === "downloading" || prev === "loading") && next.state === "ready") {
          setShowVoiceReady(true);
        }
        prevVoiceState.current = next.state;
        setVoice(next);
      }).then((fn) => {
        if (live) offVoice = fn;
        else fn();
      }, () => {});
    }
    return () => {
      live = false;
      offFace?.();
      offVoice?.();
    };
  }, [initialStatus, initialVoice, initialFace]);

  useEffect(() => {
    if (initialSmartMode !== undefined) return;
    let live = true;
    let off: (() => void) | undefined;
    void call("smart_get").then((m) => {
      if (live) setSmartMode(m);
    }, () => {});
    void listen<SmartMode>("aisana://smart", (e) => {
      if (live) setSmartMode(e.payload);
    }).then((fn) => {
      if (live) off = fn;
      else fn();
    }, () => {});
    return () => {
      live = false;
      off?.();
    };
  }, [initialSmartMode]);

  useEffect(() => {
    if (initialShowOnly !== undefined) return;
    let live = true;
    let off: (() => void) | undefined;
    void call("assist_get").then((info) => {
      if (live) setShowOnly(info.showOnly);
    }, () => {});
    void onAssistChanged((info) => {
      if (live) setShowOnly(info.showOnly);
    }).then((fn) => {
      if (live) off = fn;
      else fn();
    }, () => {});
    return () => {
      live = false;
      off?.();
    };
  }, [initialShowOnly]);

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

  const voiceReady = voice?.state === "ready";
  const suggestions = useMemo(() => {
    if (!voiceReady) return noModelPhrases();
    const groups = VOICE_COMMAND_GROUPS.filter((g) => g.examples.length > 0);
    return groups.slice(0, 3).map((g) => {
      const ex = g.examples[0]!;
      return ex.key ? t(ex.key) : activeLang === "ru" ? ex.ru : ex.en;
    });
  }, [activeLang, voiceReady]);

  const showSmartNudge = shouldShowSmartNudge(cards, smartMode, nudgeDismissed);

  // Auto-open the slide-out steps panel while a multi-step task is active (unless dismissed).
  const autoStepsCard = cards.find((c) => isActiveCard(c) && c.steps.length > 0 && c.id !== dismissedStepsId) ?? null;
  const manualStepsCard = activeStepsCardId ? cards.find((c) => c.id === activeStepsCardId && c.steps.length > 0) ?? null : null;
  const activeStepsCard = manualStepsCard ?? autoStepsCard;

  const activeCards = cards.filter((c) => isActiveCard(c) || (c.source === "agent" && c.state === "failed"));
  const historyCards = cards.filter((c) => !isActiveCard(c) && !(c.source === "agent" && c.state === "failed"));

  const typing = draft.trim().length > 0;
  const needsFirstPhone = devices !== null ? devices.length === 0 : status !== null && status.clients.length === 0;
  const hasSmartCards = Boolean(smartCards && smartCards.length > 0);
  const quiet = cards.length === 0 && !hasSmartCards;

  const toggleShowOnly = () => {
    const next = !showOnly;
    setShowOnly(next);
    void call("assist_set", { showOnly: next }).catch(() => {
      setShowOnly(!next);
    });
  };

  const runPhrase = async (phrase: string) => {
    if (sending) return;
    setSending(true);
    setNotice(null);
    try {
      await call("voice_text", { text: phrase });
      void call("tasks_recent").then((list) => setCards(list), () => {});
    } catch (err) {
      setNotice(errorMessageForText(err));
    } finally {
      setSending(false);
    }
  };

  const runVoiceAction = async (cmd: "voice_enable" | "voice_cancel") => {
    setVoiceBusy(true);
    setNotice(null);
    try {
      const next = await call(cmd);
      const prev = prevVoiceState.current;
      if ((prev === "downloading" || prev === "loading") && next.state === "ready") {
        setShowVoiceReady(true);
      }
      prevVoiceState.current = next.state;
      setVoice(next);
    } catch (err) {
      setNotice(errorMessageForText(err));
    } finally {
      setVoiceBusy(false);
    }
  };

  const handleCloseSmartNudge = () => {
    dismissSmartNudge();
    setNudgeDismissed(true);
  };

  const handleOpenSmartNudge = () => {
    dismissSmartNudge();
    setNudgeDismissed(true);
    onNavigate?.("assistant:smart");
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
    }
  };

  const confirmTask = (id: string, yes: boolean, ask?: string) => {
    void call("voice_confirm", { id, yes, ask }).catch(() => {});
  };

  const stopTask = (id: string) => {
    void call("task_stop", { id }).catch(() => {});
  };

  const openSteps = (card: TaskCard) => {
    if (card.steps.length === 0) return;
    setDismissedStepsId(null);
    setActiveStepsCardId(card.id);
  };

  const renderConfirmBlock = (card: TaskCard, inPanel = false) => {
    const confirmText = card.confirm ? tVoice(card.confirm.key, card.confirm.args, card.confirm.text) : undefined;
    const actionLabel = confirmActionLabel(card, confirmText);
    const destructive = isDestructiveConfirm(actionLabel, confirmText);
    const physicalOnly = Boolean(card.confirm?.physicalOnly);
    // T73.6: a question of an agent takes words, not a "yes".
    if (card.confirm?.answer) {
      return (
        <div className="talk-confirm-block">
          {confirmText && <div className="smart-confirm-prompt">{confirmText}</div>}
          <AgentAnswer id={card.id} ask={card.confirm.ask} />
        </div>
      );
    }
    return (
      <div className="talk-confirm-block">
        {!inPanel && confirmText && (
          <div className={card.source === "agent" ? "smart-confirm-prompt" : "talk-meta-text"}>{confirmText}</div>
        )}
        {physicalOnly && <div className="talk-meta-text">{t("talk.confirm_physical_only")}</div>}
        <div className="talk-confirm-actions">
          <button
            type="button"
            className={`talk-btn-primary${destructive ? " is-destructive" : ""}`}
            onClick={() => confirmTask(card.id, true, card.confirm?.ask)}
          >
            {actionLabel}
          </button>
          <button type="button" className="talk-btn-text" onClick={() => confirmTask(card.id, false, card.confirm?.ask)}>
            {t("common.cancel")}
          </button>
        </div>
        {card.confirm?.voice && <div className="talk-meta-text">{sayHint(actionLabel)}</div>}
      </div>
    );
  };

  const renderMetaLine = (card: TaskCard) => {
    const time =
      card.state === "working"
        ? t("talk.status_now")
        : formatDateTime(card.startedAt);
    const waiting = isWaitingOnUser(card.state, hasChoices(card));
    const agentLabel = card.source === "agent" ? (card.agent?.trim() || t("smart.agent_default_name")) : null;
    const status = hasChoices(card) && card.state !== "confirm" ? t("talk.waiting_reply") : statusWord(card.state, activeLang);
    return (
      <div className="talk-card-meta">
        {waiting && <span className="talk-status-dot" aria-hidden="true" />}
        <span>{time}</span>
        <span aria-hidden="true">·</span>
        <span>{status}</span>
        {agentLabel && (
          <>
            <span aria-hidden="true">·</span>
            <span className="smart-via-text talk-agent-name">{t("smart.via_agent", { agent: agentLabel })}</span>
          </>
        )}
      </div>
    );
  };

  const showOnlyButton = (
    <label className="talk-show-only-switch">
      <span>{t("talk.dont_press")}</span>
      <Switch checked={showOnly} label={t("talk.dont_press")} onChange={toggleShowOnly} />
    </label>
  );

  return (
    <div className={`talk-layout${activeStepsCard ? " has-steps" : ""}`}>
      <div className="talk-main">
        {quiet ? (
          <section className="talk-hero-quiet">
            {dateLabel && <div className="talk-meta-text">{dateLabel}</div>}
            <h1 className="talk-title">{t(greetingKey)}</h1>
            {voice && (
              <VoiceDownloadBar
                voice={voice}
                busy={voiceBusy}
                showReady={showVoiceReady}
                onDownload={() => void runVoiceAction("voice_enable")}
                onPause={() => void runVoiceAction("voice_cancel")}
                onDismissReady={() => setShowVoiceReady(false)}
              />
            )}
            <div className="talk-chips">
              {suggestions.map((phrase) => (
                <button
                  key={phrase}
                  type="button"
                  className="talk-chip"
                  disabled={sending}
                  onClick={() => void runPhrase(phrase)}
                >
                  {phrase}
                </button>
              ))}
            </div>
            <div className="talk-hero-links">
              {needsFirstPhone && (
                <Button variant="secondary" onClick={() => onNavigate?.("phone")}>
                  {t("home.cta.connect_phone")}
                </Button>
              )}
              <button type="button" className="talk-btn-text" onClick={() => setOpenModal("commands")}>
                {t("talk.what_i_can_do")} →
              </button>
            </div>
          </section>
        ) : (
          <header className="talk-header">
            <h1 className="talk-title">{t("nav.talk")}</h1>
            <div className="talk-header-actions">
              {needsFirstPhone && (
                <Button variant="secondary" onClick={() => onNavigate?.("phone")}>
                  {t("home.cta.connect_phone")}
                </Button>
              )}
              <button type="button" className="talk-btn-text" onClick={() => setOpenModal("commands")}>
                {t("talk.what_i_can_do")}
              </button>
            </div>
          </header>
        )}

        {!quiet && voice && (
          <VoiceDownloadBar
            voice={voice}
            busy={voiceBusy}
            showReady={showVoiceReady}
            onDownload={() => void runVoiceAction("voice_enable")}
            onPause={() => void runVoiceAction("voice_cancel")}
            onDismissReady={() => setShowVoiceReady(false)}
          />
        )}

        {notice && (
          <p className="talk-notice" role="alert">
            {notice}
          </p>
        )}

        {(cards.length > 0 || hasSmartCards) && (
          <div className="talk-feed" role="list">
            {smartCards && smartCards.map((card) => <SmartTaskCard key={card.id} card={card} />)}
            {activeCards.map((card) => {
              const hasSteps = card.steps.length > 0;
              const panelOpenForThis = activeStepsCard?.id === card.id;
              const replyText = tVoice(card.replyKey, card.replyArgs, card.reply);
              return (
                <article
                  key={card.id}
                  role="listitem"
                  className={`talk-card${card.state === "working" ? " is-working" : ""}${hasSteps ? " is-clickable" : ""}`}
                  onClick={() => openSteps(card)}
                >
                  <div className="talk-card-top">
                    {renderMetaLine(card)}
                    {!panelOpenForThis && (card.state === "working" || card.state === "paused") && (
                      <div className="talk-card-top-actions" onClick={(e) => e.stopPropagation()}>
                        {card.state === "paused" && (
                          <button
                            type="button"
                            className="talk-btn-stop"
                            onClick={() => confirmTask(card.id, true, card.confirm?.ask)}
                          >
                            {t("talk.btn_resume")}
                          </button>
                        )}
                        <button
                          type="button"
                          className="talk-btn-stop"
                          onClick={() => stopTask(card.id)}
                        >
                          {t("talk.btn_stop")}
                        </button>
                      </div>
                    )}
                  </div>
                  <div className="talk-card-req">{formatTaskCardTitle(card)}</div>
                  {hasChoices(card) ? (
                    <div className="talk-choices-wrap" onClick={(e) => e.stopPropagation()}>
                      {replyText && <div className="talk-choice-question">{replyText.split("\n")[0]}</div>}
                      <ChoiceOptions
                        choices={card.choices}
                        onChoose={(ask, index) => {
                          void call("voice_choose", { id: card.id, ask, index }).catch(() => {});
                        }}
                        onCancel={() => confirmTask(card.id, false, card.choices?.ask)}
                      />
                    </div>
                  ) : (
                    <>
                      {replyText && card.state !== "confirm" && <div className="talk-meta-text">{replyText}</div>}
                      {card.state === "confirm" && !panelOpenForThis && (
                        <div onClick={(e) => e.stopPropagation()}>{renderConfirmBlock(card, false)}</div>
                      )}
                    </>
                  )}
                </article>
              );
            })}

            {historyCards.length > 0 && (
              <div className="talk-history" role="list">
                {historyCards.map((card) => {
                  const time = formatDateTime(card.startedAt);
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
                        <span className="talk-history-heard">{formatTaskCardTitle(card)}</span>
                        {card.source === "agent" && (
                          <>
                            <span aria-hidden="true">·</span>
                            <span className="smart-via-text talk-agent-name">
                              {t("smart.via_agent", { agent: card.agent?.trim() || t("smart.agent_default_name") })}
                            </span>
                          </>
                        )}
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

        {!quiet && activeCards.length === 0 && historyCards.length <= 3 && !hasSmartCards && (
          <div className="talk-chips" style={{ justifyContent: "flex-start", maxWidth: "100%", marginTop: 0 }}>
            {suggestions.map((phrase) => (
              <button
                key={phrase}
                type="button"
                className="talk-chip"
                disabled={sending}
                onClick={() => void runPhrase(phrase)}
              >
                {phrase}
              </button>
            ))}
          </div>
        )}

        {showSmartNudge && (
          <div className="talk-smart-nudge" role="status">
            <span className="talk-smart-nudge-text">{t("talk.smart_nudge")}</span>
            <div className="talk-smart-nudge-actions">
              <button type="button" className="talk-btn-text" onClick={handleOpenSmartNudge}>
                {t("talk.smart_nudge_cta")}
              </button>
              <button
                type="button"
                className="talk-icon-btn"
                aria-label={t("common.close")}
                title={t("common.close")}
                onClick={handleCloseSmartNudge}
              >
                <PhIcon name="x" size={16} />
              </button>
            </div>
          </div>
        )}

        <VoiceComposer theme={resolvedTheme} face={face} />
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
                  className="talk-btn-stop"
                  onClick={() => stopTask(activeStepsCard.id)}
                >
                  {t("talk.btn_stop")}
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
          <div className="talk-meta-text">{formatTaskCardTitle(activeStepsCard)}</div>
          <ul className="talk-steps-list">
            {activeStepsCard.steps.map((step, i) => (
              <li key={i} className={`talk-step-item is-${step.state}`}>
                <PhIcon
                  name={stepIcon(step.state)}
                  size={16}
                  className={step.state === "running" ? "talk-spin" : undefined}
                />
                <span>{formatTaskStepLabel(step)}</span>
              </li>
            ))}
          </ul>
          {activeStepsCard.state === "confirm" && renderConfirmBlock(activeStepsCard, true)}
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
