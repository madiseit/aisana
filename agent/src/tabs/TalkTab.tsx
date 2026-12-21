import { useEffect, useMemo, useState } from "react";
import { locale, t, type AgentStatus, type DeviceInfo, type FaceInfo, type Language, type VoiceStatus } from "@aisana/shared";
import { RingFace, type RingState } from "@aisana/ui";
import { call, listen, onFace } from "../ipc";
import Button from "../ui/Button";
import Modal from "../ui/Modal";
import PhIcon from "../ui/PhIcon";
import CommandsTab from "./CommandsTab";
import ScreenHelpTab from "./ScreenHelpTab";
import { greetingKeyForHour } from "./HomeTab";
import { VOICE_COMMAND_GROUPS } from "./voiceCommandsData";

export type TalkCardStatus = "working" | "confirm" | "done" | "failed" | "unknown" | "cancelled";

export interface TalkStep {
  label: string;
  state: "done" | "running" | "pending";
}

export interface TalkCard {
  id: string;
  heard: string;
  status: TalkCardStatus;
  time: string;
  detail?: string;
  steps?: TalkStep[];
  confirmId?: string;
}

export interface TalkTabProps {
  onNavigate?: (target: string) => void;
  theme?: "light" | "dark";
  initialStatus?: AgentStatus | null;
  initialVoice?: VoiceStatus | null;
  initialFace?: FaceInfo | null;
  initialCards?: TalkCard[];
  initialModal?: "commands" | "screen_help" | null;
}

function recentToCard(r: { heard: string; result: string; at: number }, idx: number): TalkCard {
  const status: TalkCardStatus =
    r.result === "done"
      ? "done"
      : r.result === "failed"
        ? "failed"
        : r.result === "cancelled"
          ? "cancelled"
          : "unknown";
  return {
    id: `${r.at}-${idx}`,
    heard: r.heard,
    status,
    time: new Date(r.at).toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" }),
  };
}

function statusPillKey(status: TalkCardStatus) {
  switch (status) {
    case "working":
      return { key: "talk.status_working" as const, cls: "work", icon: "circle-notch" };
    case "confirm":
      return { key: "talk.status_confirm" as const, cls: "warn", icon: "warning-circle" };
    case "done":
      return { key: "talk.status_done" as const, cls: "ok", icon: "check-circle" };
    case "failed":
      return { key: "talk.status_failed" as const, cls: "err", icon: "x-circle" };
    case "cancelled":
      return { key: "talk.status_cancelled" as const, cls: "muted", icon: "minus-circle" };
    case "unknown":
      return { key: "talk.status_unknown" as const, cls: "muted", icon: "question" };
  }
}

function ringStateForTalk(face: FaceInfo | null, voice: VoiceStatus | null): RingState {
  if (voice?.state === "downloading") return "work";
  if (voice?.state === "loading") return "think";
  if (voice?.state === "off") return "muted";
  return face?.state ?? "idle";
}

/**
 * T71.3 (D-61): Main "Talk" screen — variant A (centered feed with RingFace orb, 3 suggestion chips
 * while quiet, cards "Working / Needs confirmation / Done", bottom composer that pauses mic on typing,
 * and slide-out right steps panel for multi-step tasks).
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
  const [cards, setCards] = useState<TalkCard[]>(initialCards ?? []);
  const [draft, setDraft] = useState("");
  const [notice, setNotice] = useState<string | null>(null);
  const [openModal, setOpenModal] = useState<"commands" | "screen_help" | null>(initialModal);
  const [activeStepsCardId, setActiveStepsCardId] = useState<string | null>(null);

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
    const load = () =>
      void call("voice_recent").then((list) => {
        if (live) setCards(list.map(recentToCard));
      }, () => {});
    load();
    void listen("voice_recent_changed", load).then((fn) => {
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

  // Keep right steps panel open automatically while a multi-step task is working.
  const autoStepsCard = cards.find((c) => c.status === "working" && c.steps && c.steps.length > 0) ?? null;
  const activeStepsCard = autoStepsCard ?? cards.find((c) => c.id === activeStepsCardId && c.steps && c.steps.length > 0) ?? null;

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

  const onComposerSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (typing) {
      setNotice(t("talk.text_ipc_pending"));
      return;
    }
    void triggerSpeak();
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
              const pill = statusPillKey(card.status);
              const hasSteps = Boolean(card.steps && card.steps.length > 0);
              return (
                <article
                  key={card.id}
                  role="listitem"
                  className={`talk-card ${card.status}${hasSteps ? " clickable" : ""}`}
                  onClick={() => hasSteps && setActiveStepsCardId(card.id)}
                >
                  <div className="talk-card-top">
                    <span className={`talk-pill ${pill.cls}`}>
                      <PhIcon name={pill.icon} size={13} />
                      {t(pill.key)}
                    </span>
                    <span className="muted">{card.time}</span>
                  </div>
                  <div className="talk-card-req">{card.heard}</div>
                  {card.detail && <div className="muted">{card.detail}</div>}
                  {card.status === "confirm" && card.confirmId && (
                    <div className="talk-card-actions">
                      <Button variant="primary" onClick={() => void call("voice_confirm", { id: card.confirmId!, yes: true })}>
                        {t("voice.yes")}
                      </Button>
                      <Button variant="secondary" onClick={() => void call("voice_confirm", { id: card.confirmId!, yes: false })}>
                        {t("common.cancel")}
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
        {notice && <p className="muted talk-composer-notice" role="status">{notice}</p>}
      </div>

      {activeStepsCard && activeStepsCard.steps && (
        <aside className="talk-steps-panel" aria-label={t("talk.steps_title")}>
          <div className="talk-steps-head">
            <h3>{t("talk.steps_title")}</h3>
            <button
              type="button"
              className="btn-icon"
              aria-label={t("common.close")}
              onClick={() => setActiveStepsCardId(null)}
            >
              <PhIcon name="x" size={16} />
            </button>
          </div>
          <div className="talk-steps-req">{activeStepsCard.heard}</div>
          <ul className="talk-steps-list">
            {activeStepsCard.steps.map((step, i) => (
              <li key={i} className={`talk-step-item ${step.state}`}>
                <PhIcon
                  name={step.state === "done" ? "check-circle" : step.state === "running" ? "circle-notch" : "circle"}
                  size={15}
                />
                <span>{step.label}</span>
              </li>
            ))}
          </ul>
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
