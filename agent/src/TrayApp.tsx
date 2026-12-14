import { useCallback, useEffect, useState } from "react";
import { t, tVoice, type FaceInfo, type IslandEvent, type IslandVoiceState, type LanguageSetting, type TrayState } from "@decka/shared";
import { DeckEnvContext, EMPTY_DATA, TrayMiniPanel, useApplyLanguage } from "@decka/ui";
import { applyAccent } from "./accent";
import { useBackdrop } from "./backdrop";
import { call, listen, onFace } from "./ipc";
import { applyWindowStyle, normalizeWindowStyle, WINDOW_STYLE_STORAGE_KEY } from "./windowStyle";
import { WINDOW_THEME_STORAGE_KEY } from "./windowTheme";

const LOOK_EVERY_MS = 1000;
/** A key that asks "sure?" waits this long for the second press. */
const ARMED_MS = 3000;

/** The props of the panel from the answer of `tray_state`. */
export function panelData(state: TrayState | null, armed: string | null) {
  const media = state?.media;
  return {
    track: media?.title ? { title: media.title, artist: media.artist, art: media.art, playing: media.playing } : null,
    volume: state?.volume ?? 0,
    muted: state?.muted ?? false,
    micMuted: state?.micMuted ?? false,
    favorites: (state?.favorites ?? []).map((f) => ({ id: f.id, icon: f.icon, label: f.id === armed ? t("m32.tray_again") : f.label, active: f.active || f.id === armed })),
    nextEvent: state?.nextEvent ? { title: state.nextEvent.title, startTime: state.nextEvent.allDay ? t("m32.cal_all_day") : state.nextEvent.startTime, joinActionId: state.nextEvent.joinActionId } : null,
  };
}

/** DESIGN §10.7: the answer stays this long in the field, then the hint comes back. */
const REPLY_STAYS_MS = 8000;

/** What the reply field says for a request that the island shows. */
export function replyOf(voice: IslandVoiceState | null | undefined) {
  if (!voice) return null;
  const { phase } = voice;
  // 0.81.0: the PC sends a finished answer and an error with `active: false`; going by `active` the field stayed empty.
  if (!voice.active && phase !== "done" && phase !== "error") return null;
  if (phase === "confirm") {
    return { mode: "confirm" as const, text: tVoice(voice.confirm?.key, voice.confirm?.args, voice.confirm?.text) ?? "", id: voice.confirmId ?? "" };
  }
  const heard = phase === "listening" || phase === "recognizing" || phase === "thinking";
  const text = heard ? voice.heard : (tVoice(voice.replyKey, voice.replyArgs, voice.reply) ?? voice.reply);
  if (!text) return null;
  const mode = phase === "error" ? ("error" as const) : phase === "listening" ? ("listen" as const) : heard ? ("think" as const) : ("reply" as const);
  // T53.6: while an answer is read the field shows the part that sounds; `text` stays the whole answer.
  const part = phase === "done" || phase === "error" ? voice.speakingPart : undefined;
  return { mode, text, id: "", ...(part ? { part } : {}) };
}

/** A request that the island no longer shows keeps its answer in the field, but nothing of it sounds any more. */
export function replyAfter(before: ReturnType<typeof replyOf>) {
  return before && "part" in before ? { mode: before.mode, text: before.text, id: before.id } : before;
}

/** DESIGN §10.7: only an answer or an error has something to show whole in the island. */
export function opensIsland(reply: ReturnType<typeof replyOf>) {
  return reply?.mode === "reply" || reply?.mode === "error";
}

/**
 * The window of the mini panel of the tray (T32.3, `index.html?tray=1`). It shows what the agent sends and names the key that
 * was pressed; the agent decides what that does. The window never becomes active; the agent hides and destroys it.
 */
export default function TrayApp() {
  const [state, setState] = useState<TrayState | null>(null);
  const [face, setFace] = useState<FaceInfo | null>(null);
  const [language, setLanguage] = useState<LanguageSetting | undefined>(undefined);
  const [theme, setTheme] = useState<"light" | "dark">(window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark");
  const [armed, setArmed] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [voiceEnabled, setVoiceEnabled] = useState(true);
  const [wakeEnabled, setWakeEnabled] = useState(true);
  const [reply, setReply] = useState<ReturnType<typeof replyOf>>(null);
  useApplyLanguage(language, navigator.language);
  // T60.F: the system acrylic under a tint, or an opaque panel (the agent decides); the acrylic is cut to the panel.
  useBackdrop();

  useEffect(() => {
    const report = () => {
      if (document.visibilityState === "hidden") return;
      const r = document.querySelector<HTMLElement>(".tray-mini")?.getBoundingClientRect();
      if (r) void call("tray_rect", { x: r.x, y: r.y, width: r.width, height: r.height }).catch(() => {});
    };
    const ro = new ResizeObserver(report);
    const mo = new MutationObserver(() => {
      const el = document.querySelector<HTMLElement>(".tray-mini");
      if (el) ro.observe(el);
      report();
    });
    mo.observe(document.body, { childList: true, subtree: true });
    document.addEventListener("visibilitychange", report);
    report();
    return () => {
      ro.disconnect();
      mo.disconnect();
      document.removeEventListener("visibilitychange", report);
    };
  }, []);

  useEffect(() => {
    let live = true;
    let off: (() => void) | undefined;
    let timer: number | undefined;
    void listen<IslandEvent>("island_state", (e) => {
      const next = replyOf(e.payload.voice);
      // The end of a request keeps the answer on show for a while.
      if (next) {
        window.clearTimeout(timer);
        timer = undefined;
        setReply(next);
        return;
      }
      setReply(replyAfter);
      if (timer === undefined) {
        timer = window.setTimeout(() => setReply(null), REPLY_STAYS_MS);
      }
    }).then((fn) => {
      if (live) off = fn;
      else fn();
    }, () => {});
    return () => {
      live = false;
      off?.();
      window.clearTimeout(timer);
    };
  }, []);
  const failed = useCallback((e: unknown) => setError(String(e)), []);

  const look = useCallback(() => {
    // A hidden panel waits for its end: it reads nothing.
    if (document.visibilityState === "hidden") return;
    call("tray_state").then(setState, failed);
    call("face_get").then(setFace, failed);
    call("voice_status").then((v) => setVoiceEnabled(v.state !== "off"), () => {});
    call("wake_get").then((w) => setWakeEnabled(w.enabled), () => {});
  }, [failed]);

  useEffect(() => {
    for (const el of [document.documentElement, document.body]) {
      el.style.background = "transparent";
      el.style.overflow = "hidden";
    }
    document.body.style.margin = "0";
    call("get_layout").then((l) => {
      applyAccent(l.display.accent);
      setLanguage(l.display.language);
      applyWindowStyle(l.display.windowStyle);
    }, failed);
    const onStorage = (e: StorageEvent) => {
      if (e.key === WINDOW_STYLE_STORAGE_KEY) applyWindowStyle(normalizeWindowStyle(e.newValue));
      if (e.key === WINDOW_THEME_STORAGE_KEY) {
        const v = e.newValue;
        setTheme(v === "light" || v === "dark" ? v : (media.matches ? "light" : "dark"));
      }
    };
    window.addEventListener("storage", onStorage);
    const media = window.matchMedia("(prefers-color-scheme: light)");
    const onTheme = () => setTheme(media.matches ? "light" : "dark");
    media.addEventListener("change", onTheme);
    look();
    let live = true;
    let offFace: (() => void) | undefined;
    void onFace((next) => {
      if (live) setFace(next);
    }).then(
      (fn) => {
        if (live) offFace = fn;
        else fn();
      },
      failed,
    );
    const id = window.setInterval(look, LOOK_EVERY_MS);
    document.addEventListener("visibilitychange", look);
    return () => {
      live = false;
      offFace?.();
      media.removeEventListener("change", onTheme);
      window.removeEventListener("storage", onStorage);
      document.removeEventListener("visibilitychange", look);
      window.clearInterval(id);
    };
  }, [look, failed]);

  useEffect(() => {
    if (armed === null) return;
    const id = window.setTimeout(() => setArmed(null), ARMED_MS);
    return () => window.clearTimeout(id);
  }, [armed]);

  /** Does it and looks again at once, so that the button shows the new state. */
  const run = (work: Promise<unknown>) => {
    setError(null);
    work.then(look, failed);
  };

  function press(actionId: string) {
    const key = state?.favorites.find((f) => f.id === actionId);
    if (key?.confirm && armed !== actionId) return setArmed(actionId);
    setArmed(null);
    run(call("tray_press", { actionId }));
  }

  return (
    <DeckEnvContext.Provider value={{ ...EMPTY_DATA, online: true, icons: state?.icons ?? {}, onPress: (id) => call("tray_press", { actionId: id }), onPressError: (e) => failed(e.message ?? e.code), onNavigate: () => {}, onDismiss: () => {} }}>
      <TrayMiniPanel
        theme={theme}
        {...panelData(state, armed)}
        faceState={face?.state}
        faceProgress={face?.progress}
        faceLevel={face?.level}
        voiceEnabled={voiceEnabled}
        wakeEnabled={wakeEnabled}
        error={error ?? undefined}
        replyMode={voiceEnabled ? reply?.mode : undefined}
        replyText={reply?.text}
        replyPart={reply && "part" in reply ? reply.part : undefined}
        // DESIGN §10.7: a click on the ring is the voice, as Ctrl+Alt+Space.
        onVoiceClick={() => run(call("voice_listen"))}
        onEnableVoice={() => run(call("voice_enable"))}
        onOpenIsland={() => {
          if (opensIsland(reply)) run(call("island_open_answer"));
        }}
        onToggleWake={() => {
          call("wake_get").then(
            (w) => {
              if (!w.installed) {
                void call("tray_open_settings");
                return;
              }
              void call("wake_set", { enabled: !w.enabled, sensitivity: w.sensitivity }).then(
                (next) => setWakeEnabled(next.enabled),
                failed,
              );
            },
            failed,
          );
        }}
        onConfirm={(yes) => run(call("voice_confirm", { id: reply?.id ?? "", yes }))}
        onMedia={(kind) => run(call("media_control", { kind }))}
        onVolumeChange={(percent) => {
          setState((s) => (s ? { ...s, volume: percent } : s));
          run(call("tray_volume", { percent }));
        }}
        onToggleMute={() => run(call("tray_mute", { mic: false }))}
        onToggleMic={() => run(call("tray_mute", { mic: true }))}
        onFavorite={press}
        onJoinEvent={(actionId) => run(call("tray_press", { actionId }))}
        onOpenSettings={() => run(call("tray_open_settings"))}
      />
    </DeckEnvContext.Provider>
  );
}
