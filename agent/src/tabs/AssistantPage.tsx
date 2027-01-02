import { useEffect, useMemo, useRef, useState } from "react";
import { t, tVoice, type AssistInfo, type FaceInfo, type TaskCard } from "@aisana/shared";
import { call, onAssistChanged, onFace, onTaskChanged } from "../ipc";
import Button from "../ui/Button";
import Disclosure from "../ui/Disclosure";
import { formatDateTime } from "../ui/formatDate";
import Modal from "../ui/Modal";
import PhIcon from "../ui/PhIcon";
import Select from "../ui/Select";
import { Group, Row, SectionHeader } from "../ui/SettingsGroup";
import Switch from "../ui/Switch";
import { useScrolled } from "../ui/useScrolled";
import VoiceComposer from "../ui/VoiceComposer";
import { AgentAnswer } from "./AgentAnswer";
import { formatTaskCardTitle, formatTaskStepLabel } from "./agentCardText";
import ScreenHelpTab from "./ScreenHelpTab";
import SmartModeSection from "./SmartModeSection";
import SmartModeSetting from "./SmartModeSetting";
import type { SmartSettingsData } from "./smartModeSample";

interface NamedApp {
  exe: string;
  name: string;
}

const MAX_CARDS = 10;

function mergeCard(list: TaskCard[], next: TaskCard): TaskCard[] {
  const without = list.filter((c) => c.id !== next.id);
  return [next, ...without].sort((a, b) => b.startedAt - a.startedAt).slice(0, MAX_CARDS);
}

function isActiveCard(card: TaskCard): boolean {
  return card.state === "working" || card.state === "confirm" || card.state === "paused";
}

function statusWord(state: TaskCard["state"]): string {
  switch (state) {
    case "working":
      return t("talk.status_working").toLocaleLowerCase();
    case "confirm":
      return t("talk.waiting_reply");
    case "paused":
      return t("talk.status_paused").toLocaleLowerCase();
    case "done":
      return t("talk.status_done").toLocaleLowerCase();
    case "failed":
      return t("talk.status_failed").toLocaleLowerCase();
    case "cancelled":
      return t("talk.status_cancelled").toLocaleLowerCase();
    case "not_understood":
      return t("talk.status_unknown").toLocaleLowerCase();
  }
}

function stepIcon(state: TaskCard["steps"][number]["state"]): string {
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

function displayNameFor(exe: string, namedMap: Map<string, string>): string {
  const known = namedMap.get(exe.toLowerCase());
  if (known) return known;
  const stem = exe.replace(/\.exe$/i, "");
  return stem ? stem[0]!.toUpperCase() + stem.slice(1) : exe;
}

/**
 * T71.5 (D-62): Fifth top-level section "Assistant" — examples, multi-step task cards,
 * "Don't click on my behalf", collapsible "Don't touch", "Explain screen", and shared capsule composer.
 */
export default function AssistantPage({
  theme,
  smart,
  scrollTo,
}: {
  theme: "light" | "dark";
  smart?: SmartSettingsData;
  scrollTo?: "smart";
}) {
  const [cards, setCards] = useState<TaskCard[]>([]);
  const [info, setInfo] = useState<AssistInfo | null>(null);
  const [running, setRunning] = useState<NamedApp[]>([]);
  const [selected, setSelected] = useState("");
  const [face, setFace] = useState<FaceInfo | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [screenHelpOpen, setScreenHelpOpen] = useState(false);
  const barRef = useRef<HTMLDivElement>(null);
  const smartRef = useRef<HTMLDivElement>(null);
  const scrolled = useScrolled(barRef, 48);

  useEffect(() => {
    if (scrollTo !== "smart") return;
    const timer = window.setTimeout(() => {
      smartRef.current?.scrollIntoView({ behavior: "smooth", block: "center" });
      smartRef.current?.querySelector<HTMLElement>("[role='switch']")?.focus();
    }, 80);
    return () => window.clearTimeout(timer);
  }, [scrollTo]);

  useEffect(() => {
    let live = true;
    let offTask: (() => void) | undefined;
    let offAssist: (() => void) | undefined;
    let offFace: (() => void) | undefined;

    void call("tasks_recent").then(
      (list) => {
        if (live) setCards(list.filter((c) => c.steps.length > 0));
      },
      () => {},
    );
    void onTaskChanged((card) => {
      if (!live) return;
      if (card.steps.length === 0) return;
      setCards((prev) => mergeCard(prev, card));
    }).then((fn) => (live ? (offTask = fn) : fn()), () => {});

    void call("assist_get").then(
      (data) => {
        if (live) setInfo(data);
      },
      (err) => {
        if (live) setError(String(err));
      },
    );
    void onAssistChanged((data) => {
      if (live) setInfo(data);
    }).then((fn) => (live ? (offAssist = fn) : fn()), () => {});

    void call("list_window_apps_named").then(
      (apps) => {
        if (live) setRunning(apps);
      },
      () => {},
    );

    void call("face_get").then(
      (f) => {
        if (live) setFace(f);
      },
      () => {},
    );
    void onFace((f) => {
      if (live) setFace(f);
    }).then((fn) => (live ? (offFace = fn) : fn()), () => {});

    return () => {
      live = false;
      offTask?.();
      offAssist?.();
      offFace?.();
    };
  }, []);

  const [prefill, setPrefill] = useState<{ text: string; nonce: number } | null>(null);

  const examples = [
    t("assistant.try_1"),
    t("assistant.try_2"),
    t("assistant.try_3"),
    t("assistant.try_4"),
    t("assistant.try_5"),
  ];

  // An example only fills the input and focuses it; nothing is sent.
  const pickExample = (text: string) => {
    setError(null);
    setPrefill((prev) => ({ text, nonce: (prev?.nonce ?? 0) + 1 }));
  };

  const toggleShowOnly = async (next: boolean) => {
    if (!info) return;
    setSaving(true);
    setError(null);
    setInfo({ ...info, showOnly: next });
    try {
      await call("assist_set", { showOnly: next });
    } catch (err) {
      setInfo({ ...info, showOnly: !next });
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const saveBlocked = async (next: string[]) => {
    if (!info) return;
    setSaving(true);
    setError(null);
    try {
      await call("assist_set", { blockedApps: next });
      setInfo({ ...info, blockedApps: next });
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const protectedApps = info?.protectedApps ?? [];
  const blockedApps = info?.blockedApps ?? [];
  const protectedSet = useMemo(() => new Set(protectedApps.map((a) => a.exe.toLowerCase())), [protectedApps]);
  const blockedSet = useMemo(() => new Set(blockedApps.map((a) => a.toLowerCase())), [blockedApps]);
  const namedMap = useMemo(() => new Map(running.map((a) => [a.exe.toLowerCase(), a.name])), [running]);
  const candidates = useMemo(
    () => running.filter((a) => {
      const low = a.exe.toLowerCase();
      return !protectedSet.has(low) && !blockedSet.has(low);
    }),
    [running, protectedSet, blockedSet],
  );

  const addApp = () => {
    // An app of Store is listed by its id, which keeps its case.
    const exe = (selected || candidates[0]?.exe || "").trim();
    if (!exe || !info || blockedSet.has(exe.toLowerCase()) || protectedSet.has(exe.toLowerCase())) return;
    setSelected("");
    void saveBlocked([...blockedApps, exe]);
  };

  const removeApp = (exe: string) => {
    if (!info) return;
    void saveBlocked(blockedApps.filter((item) => item !== exe));
  };

  const confirmTask = (id: string, yes: boolean, ask?: string) => {
    void call("voice_confirm", { id, yes, ask }).catch(() => {});
  };

  const stopTask = (id: string) => {
    void call("task_stop", { id }).catch(() => {});
  };

  const protectedSummary = protectedApps.map((a) => a.name).join(", ");

  return (
    <div className="hub-container assistant-shell">
      <div className="hub-title-wrap assistant-head-wrap">
        <div className="assistant-title-row">
          <h1 className="hub-title">{t("nav.assistant")}</h1>
          <button type="button" className="talk-btn-text" onClick={() => setScreenHelpOpen(true)}>
            {t("talk.screen_help")}
          </button>
        </div>
      </div>

      <div ref={barRef} className={scrolled ? "assistant-sticky-bar is-scrolled" : "assistant-sticky-bar"} aria-hidden={!scrolled}>
        <div className="assistant-sticky-inner">
          <span className="assistant-mini-title">{t("nav.assistant")}</span>
          <button type="button" className="talk-btn-text" tabIndex={scrolled ? 0 : -1} onClick={() => setScreenHelpOpen(true)}>
            {t("talk.screen_help")}
          </button>
        </div>
      </div>

      <div className="hub-body">
        <div className="page-container assistant-body">
          <p className="assistant-subtitle">{t("assistant.subtitle")}</p>

          <SectionHeader title={t("assistant.try_title")} />
          <div className="assistant-examples" role="list">
            {examples.map((phrase) => (
              <button
                key={phrase}
                type="button"
                className="assistant-example-btn"
                onClick={() => pickExample(phrase)}
              >
                {phrase}
              </button>
            ))}
          </div>

          <SectionHeader title={t("assistant.tasks_title")} />
          {cards.length === 0 ? (
            <p className="assistant-empty">{t("assistant.tasks_empty")}</p>
          ) : (
            <div className="talk-feed assistant-tasks-feed" role="list">
              {cards.map((card) => {
                const active = isActiveCard(card);
                const waiting = card.state === "confirm" || card.state === "paused";
                const time = card.state === "working" ? t("talk.status_now") : formatDateTime(card.startedAt);
                return (
                  <article key={card.id} role="listitem" className={`talk-card${active ? " is-active" : ""}`}>
                    <div className="talk-card-top">
                      <div className="talk-card-meta">
                        {waiting && <span className="talk-status-dot" aria-hidden="true" />}
                        <span>{time}</span>
                        <span aria-hidden="true">·</span>
                        <span>{statusWord(card.state)}</span>
                      </div>
                      {active && (
                        <button type="button" className="talk-btn-stop" onClick={() => stopTask(card.id)}>
                          {t("talk.btn_stop")}
                        </button>
                      )}
                    </div>
                    <div className="talk-card-req">{formatTaskCardTitle(card)}</div>
                    {card.state === "paused" && (
                      <div className="talk-paused-note">{t("talk.status_paused")}</div>
                    )}
                    <ul className="talk-steps-list assistant-steps-list">
                      {card.steps.map((step, i) => (
                        <li key={i} className={`talk-step-item is-${step.state}`}>
                          <PhIcon
                            name={stepIcon(step.state)}
                            size={15}
                            className={step.state === "running" ? "talk-spin" : undefined}
                          />
                          <span>{formatTaskStepLabel(step)}</span>
                        </li>
                      ))}
                    </ul>
                    {card.state === "confirm" && card.confirm?.answer && (
                      <div className="talk-confirm-block">
                        <div className="smart-confirm-prompt">{tVoice(card.confirm.key, card.confirm.args, card.confirm.text)}</div>
                        <AgentAnswer id={card.id} ask={card.confirm.ask} />
                      </div>
                    )}
                    {card.state === "confirm" && card.confirm && !card.confirm.answer && (
                      <div className="talk-confirm-block">
                        {card.confirm.key === "voice.confirm.agent_screen" && (
                          <div className="smart-confirm-prompt">
                            {tVoice(card.confirm.key, card.confirm.args, card.confirm.text)}
                          </div>
                        )}
                        {card.confirm.physicalOnly && (
                          <div className="talk-meta-text">{t("talk.confirm_physical_only")}</div>
                        )}
                        <div className="talk-confirm-actions">
                          <button type="button" className="talk-btn-primary" onClick={() => confirmTask(card.id, true, card.confirm?.ask)}>
                            {card.confirm.key === "voice.confirm.agent_screen"
                              ? t("perm.allow")
                              : tVoice(card.confirm.key, card.confirm.args, card.confirm.text) ?? t("talk.btn_send")}
                          </button>
                          <button type="button" className="talk-btn-text" onClick={() => confirmTask(card.id, false, card.confirm?.ask)}>
                            {t("common.cancel")}
                          </button>
                        </div>
                      </div>
                    )}
                    {card.state === "paused" && (
                      <div className="talk-confirm-actions">
                        <button type="button" className="talk-btn-text" onClick={() => confirmTask(card.id, true, card.confirm?.ask)}>
                          {t("talk.btn_resume")}
                        </button>
                      </div>
                    )}
                    {card.state === "working" && <div className="talk-card-progress" aria-hidden="true" />}
                  </article>
                );
              })}
            </div>
          )}

          <SectionHeader title={t("assistant.how_to_work")} />
          <div id="smart-mode-section" ref={smartRef}>
            {!smart && <SmartModeSetting />}
          </div>
          <Group>
            <Row title={t("talk.dont_press")}>
              <Switch
                checked={info?.showOnly ?? false}
                disabled={saving || info === null}
                onChange={(val) => void toggleShowOnly(val)}
                label={t("talk.dont_press")}
              />
            </Row>
            {smart && <SmartModeSection data={smart} />}
            <div className="assistant-dont-touch-wrap">
              <Disclosure
                title={t("assistant.dont_touch_summary", { count: blockedApps.length })}
                className="assistant-dont-touch"
              >
                <div className="assistant-dont-touch-body">
                  <div className="assistant-dt-label">{t("assist.added_by_you")}</div>
                  {blockedApps.length === 0 ? (
                    <p className="muted assistant-dt-empty">{t("assist.dont_touch_empty")}</p>
                  ) : (
                    <div className="assistant-dt-list">
                      {blockedApps.map((exe) => (
                        <div key={exe} className="assistant-dt-row">
                          <span title={exe}>{displayNameFor(exe, namedMap)}</span>
                          <button
                            type="button"
                            className="talk-btn-text"
                            disabled={saving}
                            onClick={() => removeApp(exe)}
                          >
                            {t("common.delete")}
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                  <div className="assist-blocked-add assistant-dt-add">
                    <Select
                      aria-label={t("assist.dont_touch_add_label")}
                      value={selected || candidates[0]?.exe || ""}
                      options={
                        candidates.length > 0
                          ? candidates.map((app) => ({ value: app.exe, label: app.name }))
                          : [{ value: "", label: t("assist.dont_touch_no_apps") }]
                      }
                      onChange={(val) => setSelected(val)}
                    />
                    <Button
                      variant="secondary"
                      disabled={saving || info === null || candidates.length === 0 || blockedApps.length >= 50}
                      onClick={addApp}
                    >
                      {t("assist.dont_touch_add")}
                    </Button>
                  </div>
                  {protectedSummary && (
                    <p className="assistant-protected-line">
                      {t("assistant.always_protected_line", { list: protectedSummary })}
                    </p>
                  )}
                </div>
              </Disclosure>
            </div>
          </Group>

          {error && (
            <p className="assist-blocked-error" role="alert">
              {error}
            </p>
          )}
        </div>
      </div>

      <div className="assistant-composer-dock">
        <VoiceComposer theme={theme} face={face} prefill={prefill} />
      </div>

      {screenHelpOpen && (
        <Modal title={t("talk.screen_help")} onClose={() => setScreenHelpOpen(false)}>
          <ScreenHelpTab />
        </Modal>
      )}
    </div>
  );
}
