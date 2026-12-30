import { useEffect, useMemo, useState } from "react";
import { LANGUAGE_NAMES, locale, t, type AgentStatus, type DeviceInfo, type FaceInfo, type Language, type VoiceStatus, type VoiceTimer } from "@aisana/shared";
import { RingFace, formatTimerLeft, isTimerSoon, sortTimers, timerLabel, timerRemainingRatio, type RingState } from "@aisana/ui";
import { call, listen, onFace } from "../ipc";
import type { useUpdates } from "../updates";
import Button from "../ui/Button";
import Keycaps from "../ui/Keycaps";
import PhIcon from "../ui/PhIcon";
import { VOICE_COMMAND_GROUPS } from "./voiceCommandsData";

export interface HomeRecentItem {
  id: string;
  heard: string;
  outcome: "ok" | "fail" | "unknown";
  time: string;
}

export interface HomeTabProps {
  onNavigate?: (target: string) => void;
  updates?: ReturnType<typeof useUpdates>;
  theme?: "light" | "dark";
  initialStatus?: AgentStatus | null;
  initialVoice?: VoiceStatus | null;
  initialFace?: FaceInfo | null;
  initialRecent?: HomeRecentItem[];
  initialTimers?: VoiceTimer[];
  initialTimerNowMs?: number;
}

export function greetingKeyForHour(hour: number) {
  if (hour >= 5 && hour < 12) return "home.greeting.morning" as const;
  if (hour >= 12 && hour < 18) return "home.greeting.day" as const;
  if (hour >= 18 && hour < 23) return "home.greeting.evening" as const;
  return "home.greeting.night" as const;
}

export function toRecentItem(r: { heard: string; result: string; at: number }, index: number): HomeRecentItem {
  return {
    id: `${r.at}-${index}`,
    heard: r.heard,
    outcome: r.result === "done" ? "ok" : r.result === "failed" ? "fail" : "unknown",
    time: new Date(r.at).toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" }),
  };
}

export type HomeHeroMode ="ready" | "off" | "no_model" | "downloading" | "waking" | "no_mic";

function resolveHeroMode(voice: VoiceStatus | null, face: FaceInfo | null): HomeHeroMode {
  if (voice?.state === "downloading") return "downloading";
  if (voice?.state === "loading") return "waking";
  if (voice?.state === "off" && (voice.remainingBytes ?? 0) > 0) return "no_model";
  if (voice?.state === "off") return "off";
  if (face?.state === "error" || (voice?.state === "error" && /mic/i.test(voice.error ?? ""))) return "no_mic";
  if (face?.state === "muted") return "off";
  return "ready";
}

function ringStateForHero(mode: HomeHeroMode, face: FaceInfo | null): RingState {
  switch (mode) {
    case "off":
      return "muted";
    case "downloading":
      return "work";
    case "waking":
      return "think";
    case "no_mic":
      return "error";
    case "no_model":
      return "idle";
    case "ready":
      return face?.state ?? "idle";
  }
}

/**
 * What the hero button asks the PC, in order (DESIGN §10.4): "Talk" starts listening; with the voice off it is
 * turned on first; "Download" only starts the download. `no_mic` opens the sound settings instead (not here).
 */
export function heroActionCalls(mode: HomeHeroMode): ("voice_enable" | "voice_listen")[] {
  switch (mode) {
    case "ready":
      return ["voice_listen"];
    case "off":
      return ["voice_enable", "voice_listen"];
    case "no_model":
      return ["voice_enable"];
    default:
      return [];
  }
}

async function runHeroAction(mode: HomeHeroMode, setVoice: (v: VoiceStatus) => void) {
  try {
    for (const cmd of heroActionCalls(mode)) {
      if (cmd === "voice_enable") setVoice(await call("voice_enable"));
      else await call("voice_listen");
    }
  } catch {
    // The status line shows what went wrong.
  }
}

/** DESIGN §10.4: Home page — the first screen of Aisana on PC. */
export default function HomeTab({
  onNavigate,
  updates,
  theme,
  initialStatus,
  initialVoice,
  initialFace,
  initialRecent,
  initialTimers,
  initialTimerNowMs,
}: HomeTabProps) {
  const [status, setStatus] = useState<AgentStatus | null>(initialStatus ?? null);
  const [devices, setDevices] = useState<DeviceInfo[] | null>(null);
  const [voice, setVoice] = useState<VoiceStatus | null>(initialVoice ?? null);
  const [face, setFace] = useState<FaceInfo | null>(initialFace ?? null);
  const [recent, setRecent] = useState<HomeRecentItem[]>(initialRecent ?? []);
  const [timers, setTimers] = useState<VoiceTimer[]>(initialTimers ?? []);
  const [timerNow, setTimerNow] = useState<number>(() => initialTimerNowMs ?? Date.now());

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

  // DESIGN §10.4: the last requests of this run, from the memory of the agent.
  useEffect(() => {
    if (initialRecent !== undefined) return;
    let live = true;
    let off: (() => void) | undefined;
    const load = () =>
      void call("voice_recent").then((list) => {
        if (live) setRecent(list.map(toRecentItem));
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
  }, [initialRecent]);

  // T78.6b: voice timers in the Home "Now" column (PROTOCOL §11). Zero timers = zero rows.
  useEffect(() => {
    if (initialTimers !== undefined) return;
    let live = true;
    let off: (() => void) | undefined;
    call("voice_timers_get").then((list) => { if (live) setTimers(list); }, () => {});
    void listen<VoiceTimer[]>("aisana://voice_timers", (e) => {
      if (live) setTimers(e.payload);
    }).then((fn) => {
      if (live) off = fn;
      else fn();
    }, () => {});
    return () => {
      live = false;
      off?.();
    };
  }, [initialTimers]);

  const orderedTimers = useMemo(() => sortTimers(timers), [timers]);
  const hasRunningTimer = orderedTimers.some((x) => !x.done);
  useEffect(() => {
    if (initialTimerNowMs !== undefined) {
      setTimerNow(initialTimerNowMs);
      return;
    }
    if (!hasRunningTimer) return;
    setTimerNow(Date.now());
    const id = window.setInterval(() => setTimerNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [hasRunningTimer, initialTimerNowMs]);

  const resolvedTheme: "light" | "dark" =
    theme ?? (typeof document !== "undefined" && document.documentElement.dataset.windowTheme === "light" ? "light" : "dark");

  const mode = resolveHeroMode(voice, face);
  const ringState = ringStateForHero(mode, face);
  const downloadRatio =
    voice?.progress && voice.progress.total > 0 ? voice.progress.done / voice.progress.total : undefined;
  const progress = mode === "downloading" ? (downloadRatio ?? face?.progress) : face?.progress;
  const greetingKey = greetingKeyForHour(new Date().getHours());

  const activeLang = locale() as Language;
  const { sayRows, totalCommands } = useMemo(() => {
    const groups = VOICE_COMMAND_GROUPS.filter((g) => g.examples.length > 0);
    const total = groups.reduce((sum, g) => sum + g.examples.length, 0);
    const useKeyed = activeLang !== "ru" && activeLang !== "en";
    const candidates = useKeyed
      ? groups.filter((g) => g.examples.some((e) => e.key))
      : groups;
    const pool = (candidates.length >= 4 ? candidates : groups).map((g) => {
      const list = useKeyed ? g.examples.filter((e) => e.key) : g.examples;
      const pickFrom = list.length > 0 ? list : g.examples;
      const ex = pickFrom[Math.floor(Math.random() * pickFrom.length)]!;
      const phrase = ex.key ? t(ex.key) : (activeLang === "ru" ? ex.ru : ex.en);
      return { phrase, category: t(`home.cat.${g.id}` as Parameters<typeof t>[0]) };
    });
    for (let i = pool.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [pool[i], pool[j]] = [pool[j]!, pool[i]!];
    }
    return { sayRows: pool.slice(0, 4), totalCommands: total };
  }, [activeLang]);

  const dateLabel = useMemo(() => {
    try {
      return new Date().toLocaleDateString(activeLang, { weekday: "long", day: "numeric", month: "long" });
    } catch {
      return "";
    }
  }, [activeLang]);

  const hotkey = (voice?.hotkey?.length ? voice.hotkey : ["Ctrl", "Alt", "Space"]).map(
    (k) => k.charAt(0).toUpperCase() + k.slice(1),
  );

  const onHeroAction = () => {
    if (mode === "no_mic") {
      void call("open_sound_settings").catch(() => onNavigate?.("voice"));
      return;
    }
    void runHeroAction(mode, setVoice);
  };

  const firstClient = status?.clients?.[0];
  const needsFirstPhone = devices !== null ? devices.length === 0 : (status !== null && status.clients.length === 0);
  const phoneTileValue = firstClient
    ? t("home.tile.phone_online")
    : t("home.tile.phone_connect");

  const langName = LANGUAGE_NAMES[activeLang] ?? activeLang.toUpperCase();
  const modelName =
    voice?.model === "light"
      ? t("voice.model_light")
      : voice?.model === "9b"
        ? t("voice.model_9b")
        : t("voice.model_standard");

  // T54.4: the mode "commands" says what runs instead of the AI model.
  const commandsOnly = voice?.mode === "commands" || (voice?.mode === undefined && voice?.commandsOnly === true);
  const voiceTileValue = voice?.model && commandsOnly && voice.state !== "off"
    ? t(voice.accurateStt ? "home.tile.voice_commands_accurate" : "home.tile.voice_commands_light")
    : voice?.model
    ? `${langName} · ${modelName}`
    : mode === "off"
      ? t("tray.mic_off")
      : t(`home.state.${mode === "ready" ? "ready" : mode === "no_mic" ? "no_mic" : "no_model"}`);

  const userName = status?.userName?.trim() || "";

  return (
    <div id="home-page" className="home-page">
      {/* 1. Hero: 188 px RingFace with glow + date, greeting, hotkey, primary & outline CTAs */}
      <section className="home-hero">
        <div className="home-hero-ring">
          <RingFace
            state={ringState}
            variant="mini"
            theme={resolvedTheme}
            size={188}
            progress={progress}
            level={face?.level}
          />
        </div>
        <div className="home-hero-copy">
          {dateLabel && <div className="home-eyebrow">{dateLabel}</div>}
          <h1 className="home-greeting">
            {t(greetingKey)}
            {userName && (
              <>
                {", "}
                <em className="home-greeting-name">{userName}</em>
              </>
            )}
          </h1>
          <div className="home-state-row">
            {mode === "ready" && (
              <>
                <span>{t("home.state.ready")}</span>
                <Keycaps keys={hotkey} />
              </>
            )}
            {mode === "off" && <span>{t("home.state.off")}</span>}
            {(mode === "no_model" || mode === "downloading") && <span>{t("home.state.no_model")}</span>}
            {mode === "waking" && <span>{t("home.state.waking")}</span>}
            {mode === "no_mic" && <span>{t("home.state.no_mic")}</span>}
          </div>
          <div className="home-cta-row">
            {needsFirstPhone ? (
              <>
                <Button variant="primary" onClick={() => onNavigate?.("phone")}>
                  <PhIcon name="device-mobile" size={16} />
                  {t("home.cta.connect_phone")}
                </Button>
                {mode !== "waking" && mode !== "downloading" && (
                  <Button variant="secondary" onClick={onHeroAction} title={t("home.cta.voice_later")}>
                    {mode === "ready" && <PhIcon name="microphone" size={16} />}
                    {mode === "ready" && t("home.cta.talk")}
                    {mode === "off" && t("home.cta.enable")}
                    {mode === "no_model" && t("home.cta.download")}
                    {mode === "no_mic" && t("home.cta.sound")}
                  </Button>
                )}
                <span className="muted" style={{ fontSize: 12 }}>{t("home.cta.voice_later")}</span>
              </>
            ) : (
              <>
                {mode !== "waking" && mode !== "downloading" && (
                  <Button variant="primary" onClick={onHeroAction}>
                    {mode === "ready" && <PhIcon name="microphone" size={16} />}
                    {mode === "ready" && t("home.cta.talk")}
                    {mode === "off" && t("home.cta.enable")}
                    {mode === "no_model" && t("home.cta.download")}
                    {mode === "no_mic" && t("home.cta.sound")}
                  </Button>
                )}
                <Button variant="secondary" onClick={() => onNavigate?.("commands")}>
                  {t("home.try.all")}
                </Button>
              </>
            )}
          </div>
        </div>
      </section>

      {/* 2. Two columns 1.55 : 1 — "Try saying" & "Now" */}
      <div className="home-row">
        <section className="home-card">
          <div className="home-card-head">
            <h2 className="home-card-title">{t("home.try.title")}</h2>
            <button type="button" className="home-card-link" onClick={() => onNavigate?.("commands")}>
              {t("home.try.more", { n: totalCommands })} →
            </button>
          </div>
          <div className="home-say-list">
            {sayRows.map((row) => (
              <div key={row.phrase} className="home-say-row">
                <span className="home-say-quote" aria-hidden="true">“</span>
                <span className="home-say-phrase">{row.phrase}</span>
                <span className="home-say-cat">{row.category}</span>
              </div>
            ))}
          </div>
        </section>

        <section className="home-card">
          <div className="home-card-head">
            <h2 className="home-card-title">{t("home.now.title")}</h2>
          </div>
          <div className="home-now-list">
            <button type="button" className="home-now-row" onClick={() => onNavigate?.("phone")}>
              <span className={`home-now-dot ${firstClient ? "ok" : "muted"}`} aria-hidden="true" />
              <span className="home-now-label">{t("home.tile.phone")}</span>
              <strong className="home-now-val">{phoneTileValue}</strong>
            </button>
            <button type="button" className="home-now-row" onClick={() => onNavigate?.("voice")}>
              <span className="home-now-dot accent" aria-hidden="true" />
              <span className="home-now-label">{t("home.tile.voice")}</span>
              <strong className="home-now-val">{voiceTileValue}</strong>
            </button>
            <button type="button" className="home-now-row" onClick={() => onNavigate?.("about")}>
              <span className="home-now-dot violet" aria-hidden="true" />
              <span className="home-now-label">{t("home.now.version")}</span>
              <strong className="home-now-val">
                {status?.version ?? "—"}
                {updates?.status?.available ? ` · ${t("home.tile.update")}` : ""}
              </strong>
            </button>
            {orderedTimers.map((item) => {
              const nowMs = initialTimerNowMs ?? timerNow;
              const soon = isTimerSoon(item, nowMs);
              const pct = Math.round(timerRemainingRatio(item, nowMs) * 100);
              return (
                <div key={item.id} className="home-timer-item">
                  <div className="home-timer-row">
                    <span className="home-timer-label">{timerLabel(item)}</span>
                    <span className={`home-timer-time${soon ? " is-soon" : ""}`} dir="ltr">
                      {item.done ? "00:00" : formatTimerLeft(item.endsAt, nowMs)}
                    </span>
                    <div className="home-timer-actions">
                      <button
                        type="button"
                        className="home-timer-btn"
                        onClick={() => void call("voice_timer_change", { id: item.id, op: "add1" }).catch(() => {})}
                      >
                        {t("timer.add1")}
                      </button>
                      <button
                        type="button"
                        className="home-timer-btn is-icon"
                        aria-label={t(item.done ? "timer.dismiss" : "timer.cancel")}
                        onClick={() => void call("voice_timer_change", { id: item.id, op: item.done ? "dismiss" : "cancel" }).catch(() => {})}
                      >
                        <PhIcon name="x" size={14} />
                      </button>
                    </div>
                  </div>
                  <div className="home-timer-bar" aria-hidden="true">
                    <span style={{ width: `${pct}%` }} />
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      </div>

      {/* 3. Recent (up to 5 items from memory) */}
      <section className="home-card">
        <div className="home-card-head">
          <h2 className="home-card-title">{t("home.recent.title")}</h2>
        </div>
        {recent.length === 0 ? (
          <p className="home-recent-empty">{t("home.recent.empty")}</p>
        ) : (
          <ul className="home-recent-list">
            {recent.slice(0, 5).map((item) => (
              <li key={item.id} className="home-recent-item">
                <span className="home-recent-text">{item.heard}</span>
                <span className="home-recent-meta">
                  <span className={`home-recent-icon ${item.outcome}`} aria-hidden="true">
                    <PhIcon name={item.outcome === "ok" ? "check" : item.outcome === "fail" ? "x" : "question"} size={14} />
                  </span>
                  <span>{item.time}</span>
                </span>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
