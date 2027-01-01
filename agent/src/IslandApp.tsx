import { useEffect, useRef, useState } from "react";
import { t, tVoice, type FaceInfo, type IslandEvent, type LanguageSetting, type ShowState, type VoiceTimer } from "@aisana/shared";
import { createLevels, DictationOrb, GuidePanel, Island, useApplyLanguage, type GuideStepEvent, type Levels } from "@aisana/ui";
import { applyAccent } from "./accent";
import { IslandSmartTask, IslandTextTool, smartStatus, useSmartTasks, useTextTool } from "./IslandPanels";
import { call, listen, onFace, onShowState } from "./ipc";
import { applyWindowStyle, normalizeWindowStyle, WINDOW_STYLE_STORAGE_KEY } from "./windowStyle";
import { WINDOW_THEME_STORAGE_KEY } from "./windowTheme";

const HIDDEN: IslandEvent = { mode: "hidden" };

/** A reply or a question of the agent as text: the i18n key of a fixed phrase when there is one, else the text itself. */
export function localized(event: IslandEvent): IslandEvent {
  const v = event.voice;
  if (!v) return event;
  const reply = v.phase === "confirm" ? tVoice(v.confirm?.key, v.confirm?.args, v.confirm?.text, v.lang) : tVoice(v.replyKey, v.replyArgs, v.reply, v.lang);
  // Hint chips carry an i18n key as their label.
  const chips = v.chips?.map((c) => ({ ...c, label: c.label.startsWith("voice.chip.") ? (tVoice(c.label, undefined, c.label) ?? c.label) : c.label }));
  const understood = v.understood && { ...v.understood, text: tVoice(v.understood.key, v.understood.args, v.understood.text, v.lang) ?? v.understood.text };
  return { ...event, voice: { ...v, reply: reply || v.reply, chips, understood } };
}

/** `?theme=light|dark` (snapshots only): the colour scheme of the island regardless of the system. */
function forcedTheme(): "light" | "dark" | undefined {
  const v = new URLSearchParams(window.location.search).get("theme");
  return v === "light" || v === "dark" ? v : undefined;
}

function forcedStyle() {
  const v = new URLSearchParams(window.location.search).get("style");
  return v === "moon" || v === "graphite" || v === "classic" ? v : undefined;
}


/** The panel with the language menu while it is open (the menu drops below the panel): the window grows to hold both (T26.F.9). */
export function unionRect(a: DOMRect | undefined, b: DOMRect | undefined): { x: number; y: number; width: number; height: number } | undefined {
  if (!a) return b;
  if (!b || b.width === 0 || b.height === 0) return a;
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  return { x, y, width: Math.max(a.right, b.right) - x, height: Math.max(a.bottom, b.bottom) - y };
}


/**
 * The root of the island window (`index.html?island=1`, T26.4/T26.R): draws the state the agent sends (`island_state`), reports the
 * rectangle of the visible panel (`island_rect`) so that the rest of the window lets clicks through, and names the action a button
 * stands for. What an action does is decided by the PC.
 */
export default function IslandApp() {
  const [event, setEvent] = useState<IslandEvent>(HIDDEN);
  const [language, setLanguage] = useState<LanguageSetting | undefined>(undefined);
  const [theme, setTheme] = useState<"light" | "dark">(forcedTheme() ?? (window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark"));
  const host = useRef<HTMLDivElement>(null);
  // T27.5: the guide in progress (goal, step, text); its buttons name the control, the PC decides what it means.
  const [guide, setGuide] = useState<GuideStepEvent | null>(null);
  // M48 (T48.4): authoritative face state for island & dictation orb (`face_get` + `face` event).
  const [face, setFace] = useState<FaceInfo | null>(null);
  const [showState, setShowState] = useState<ShowState | null>(null);
  // T78.6b: voice timers for inline reply note and timer island views (PROTOCOL §11).
  const [timers, setTimers] = useState<VoiceTimer[]>([]);
  useEffect(() => {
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
  }, []);
  useApplyLanguage(language, navigator.language);
  // T32.F: the levels come 20 times a second and move the meter and the orb without a new state.
  const [levels] = useState(createLevels);

  useEffect(() => {
    document.body.style.background = "transparent";
    document.documentElement.style.background = "transparent";
    // The window is sized to what it shows (the resting bar is 6..16 px high): never a scroll bar.
    document.body.style.overflow = "hidden";
    document.documentElement.style.overflow = "hidden";
    document.body.style.margin = "0";
    call("get_layout").then(
      (l) => {
        applyAccent(l.display.accent);
        setLanguage(l.display.language);
        applyWindowStyle(forcedStyle() ?? l.display.windowStyle);
      },
      () => {
        applyWindowStyle(forcedStyle());
      },
    );
    const onStorage = (e: StorageEvent) => {
      if (e.key === WINDOW_STYLE_STORAGE_KEY) applyWindowStyle(forcedStyle() ?? normalizeWindowStyle(e.newValue));
      if (e.key === WINDOW_THEME_STORAGE_KEY && !forcedTheme()) {
        const v = e.newValue;
        setTheme(v === "light" || v === "dark" ? v : (media.matches ? "light" : "dark"));
      }
    };
    window.addEventListener("storage", onStorage);
    const media = window.matchMedia("(prefers-color-scheme: light)");
    const onTheme = () => setTheme(forcedTheme() ?? (media.matches ? "light" : "dark"));
    media.addEventListener("change", onTheme);
    let off: (() => void) | undefined;
    let live = true;
    void listen<IslandEvent>("island_state", (e) => setEvent(e.payload)).then((fn) => {
      if (live) off = fn;
      else fn();
    });
    let offLevel: (() => void) | undefined;
    void listen<Levels>("island_level", (e) => levels.set(e.payload)).then((fn) => {
      if (live) offLevel = fn;
      else fn();
    });
    let offGuide: (() => void) | undefined;
    void listen<GuideStepEvent>("guide_step", (e) => setGuide(e.payload.active ? e.payload : null)).then((fn) => {
      if (live) offGuide = fn;
      else fn();
    });
    call("face_get").then(
      (f) => {
        if (live) setFace(f);
      },
      () => {},
    );
    let offFace: (() => void) | undefined;
    void onFace((f) => {
      if (live) setFace(f);
    }).then((fn) => {
      if (live) offFace = fn;
      else fn();
    });
    call("show_state_get").then(
      (s) => {
        if (live) setShowState(s);
      },
      () => {},
    );
    let offShow: (() => void) | undefined;
    void onShowState((s) => {
      if (live) setShowState(s);
    }).then((fn) => {
      if (live) offShow = fn;
      else fn();
    });
    return () => {
      live = false;
      off?.();
      offGuide?.();
      offLevel?.();
      offFace?.();
      offShow?.();
      media.removeEventListener("change", onTheme);
      window.removeEventListener("storage", onStorage);
    };
  }, []);

  // The window follows the panel (`island_rect`): the widest panel is bound to the screen, never to this window (100vw),
  // or each report would narrow the window and the panel with it.
  useEffect(() => {
    const root = document.documentElement;
    root.style.setProperty("--island-screen-w", `${window.screen.availWidth}px`);
    return () => {
      root.style.removeProperty("--island-screen-w");
    };
  }, []);

  // The visible panel is the first element of the host that has a size.
  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const report = () => {
      // T27.F.2: a hidden window has no panel to measure; no timers or IPC while it is hidden.
      if (document.visibilityState === "hidden") return;
      const panel = el.querySelector<HTMLElement>(".island100-panel, .island-panel, .island-tab-zone, .m27-guide-card");
      const r = unionRect(panel?.getBoundingClientRect(), el.querySelector<HTMLElement>(".island-lang-menu")?.getBoundingClientRect());
      void call("island_rect", { x: r?.x ?? 0, y: r?.y ?? 0, width: r?.width ?? 0, height: r?.height ?? 0 }).catch(() => {});
    };
    report();
    const ro = new ResizeObserver(report);
    ro.observe(el);
    const mo = new MutationObserver(report);
    mo.observe(el, { childList: true, subtree: true });
    // The panel changes size during its 180 ms morph (DESIGN §14.17): track it every frame so island_rect matches.
    const timer = window.setInterval(report, 250);
    let raf = 0;
    let trackUntil = 0;
    const tick = () => {
      report();
      if (performance.now() < trackUntil) {
        raf = window.requestAnimationFrame(tick);
      } else {
        raf = 0;
      }
    };
    const onTransition = () => {
      trackUntil = performance.now() + 240;
      if (!raf) raf = window.requestAnimationFrame(tick);
    };
    el.addEventListener("transitionrun", onTransition);
    document.addEventListener("visibilitychange", report);
    return () => {
      document.removeEventListener("visibilitychange", report);
      ro.disconnect();
      mo.disconnect();
      window.clearInterval(timer);
      if (raf) window.cancelAnimationFrame(raf);
      el.removeEventListener("transitionrun", onTransition);
    };
  }, []);

  // T80.5, T79.3: the card of the smart task and the "Text" window take the place of the panel of the island.
  const textTool = useTextTool();
  const smart = useSmartTasks();
  const [closedCard, setClosedCard] = useState("");

  const shown = localized(event);
  // A task that ended keeps its card while the island says its answer.
  const said = shown.voice?.phase === "done" || shown.voice?.phase === "error" ? shown.voice : null;
  const ended =
    smart.card && said && said.replyKey === smart.card.replyKey && JSON.stringify(said.replyArgs ?? {}) === JSON.stringify(smart.card.replyArgs ?? {}) && smart.card.state !== "working"
      ? smart.card
      : null;
  const taskCard = event.smartTask ?? ended;
  // A card that draws nothing (cancelled) leaves the panel to the island.
  const panel = event.textTool && textTool ? "text" : taskCard && taskCard.id !== closedCard && smartStatus(taskCard) ? "task" : null;
  // T29.8: an answer that appears is handed to the PC to be spoken; the PC decides whether it is.
  const answer = shown.voice?.phase === "done" || shown.voice?.phase === "error" ? (shown.voice.reply ?? "") : "";
  // T73.16: a question of a chat is said short; the example under it is only on the screen.
  const aloud = shown.voice?.replyKey?.startsWith("voice.reply.chat_") ? (answer.split("\n")[0] ?? "") : answer;
  useEffect(() => {
    if (aloud) void call("voice_speak_reply", { text: aloud }).catch(() => {});
  }, [aloud]);
  const orb = event.mode === "orb" ? event.orb : null;
  // T29.4: during a dictation the window is a small orb at the text cursor.
  return (
    <div
      ref={host}
      className={event.mode === "tab" ? "island-bar-host" : undefined}
      style={{
        width: "100%",
        boxSizing: "border-box",
        padding: orb ? 4 : event.mode === "tab" ? 0 : event.mode === "compact" ? "0 24px 24px 24px" : 24,
      }}
    >
      {orb && (
        <div className="island-orb-host">
          {/* T30.1: a recording stays visible while the island is the orb of a dictation. */}
          {event.recording?.active && <span className="island-rec-dot" aria-label={t("m30.rec_label")} role="img" />}
          <DictationOrb
            theme={theme}
            face={face}
            state={orb.phase === "listening" ? "listening" : orb.phase === "thinking" ? "thinking" : "idle"}
            level={orb.level}
            label={orb.label}
            error={orb.phase === "error" ? (tVoice(orb.key ?? undefined, undefined, orb.text ?? undefined) ?? orb.text) : null}
          />
        </div>
      )}
      {panel === "text" && textTool && <IslandTextTool tool={textTool} theme={theme} />}
      {panel === "task" && taskCard && (
        <IslandSmartTask
          card={taskCard}
          mode={smart.mode}
          theme={theme}
          onClose={() => {
            setClosedCard(taskCard.id);
            void call("voice_cancel").catch(() => {});
          }}
        />
      )}
      <Island
        event={panel ? { ...shown, mode: "hidden", voice: null } : shown}
        face={face}
        levels={levels}
        theme={theme}
        barHeight={event.barHeight}
        barPosition={event.barPosition}
        onMediaControl={(kind) => void call("media_control", { kind }).catch(() => {})}
        onSeek={(positionSec) => void call("island_media_seek", { positionSec }).catch(() => {})}
        onLyricsMode={(mode) => void call("island_lyrics_mode", { mode }).catch(() => {})}
        onAction={(kind) => void call("voice_action", { kind: kind as never }).catch(() => {})}
        onRetry={() => void call("voice_listen").catch(() => {})}
        onChipClick={(command) => void call("voice_chip", { command: command as never }).catch(() => {})}
        onStopSlow={() => void call("voice_cancel").catch(() => {})}
        onConfirm={(id, yes) => {
          if (id) void call("voice_confirm", { id, yes, ask: shown.voice?.confirm?.ask }).catch(() => {});
        }}
        onChoose={(id, ask, index) => {
          void call("voice_choose", { id, ask, index }).catch(() => {});
        }}
        timers={timers}
        onTimerChange={(id, op) => {
          void call("voice_timer_change", { id, op }).catch(() => {});
        }}
        recording={event.recording}
        showState={showState}
        onStopRecording={() => void call("notes_stop").catch(() => {})}
        memoryProcesses={event.memory ?? undefined}
        onCloseProcess={(pid) => void call("memory_close", { pid }).catch(() => {})}
      />
      <GuidePanel
        guide={guide}
        theme={theme}
        onBack={() => void call("guide_control", { kind: "back" }).catch(() => {})}
        onStop={() => void call("guide_control", { kind: "stop" }).catch(() => {})}
      />
    </div>
  );
}