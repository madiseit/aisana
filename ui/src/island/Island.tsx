import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import {
  Captions,
  Check,
  ChevronDown,
  ClipboardPaste,
  Code,
  Copy,
  HelpCircle,
  Languages,
  Music,
  Pause,
  Pin,
  PinOff,
  Play,
  RefreshCw,
  Reply,
  SkipBack,
  SkipForward,
  Square,
  Volume2,
} from "lucide-react";
import { CONFIRM_ACTIONS, DEFAULT_CONFIRM_ACTION, getLanguage, LANGUAGE_NAMES, LANGUAGES, locale, t, tVoice, type FaceInfo, type Language, type ShowState, type TranslationKey, type VoiceTimer } from "@aisana/shared";
import { formatTime } from "../widgets/mediaPos";
import { compactVoiceText, ringStateFromIsland, songView, type IslandContextChip, type IslandEvent, type IslandMediaKind, type IslandVoicePhase } from "./islandTypes";
import ChoiceOptions from "./ChoiceOptions";
import IslandTimers, { type TimerOp } from "./IslandTimers";
import { canShowInlineTimer } from "./timerModel";
import { fitsActionCapsule, isPartialRestKey, validChoices } from "./choiceModel";
import { compactWidth, currentWraps } from "./compactWidth";
import RingFace from "../ring/RingFace";
import { meterScale, type LevelSource } from "./levels";
import Icon from "../Icon";
import "./island.css";

export interface IslandRecordingState {
  active: boolean;
  elapsedSec: number;
}

export interface IslandMemoryProcess {
  pid: number;
  name: string;
  mb: number;
}

export interface IslandProps {
  event: IslandEvent;
  theme?: "light" | "dark";
  windowStyle?: "moon" | "graphite" | "classic";
  colorFrom?: string;
  colorTo?: string;
  /** Preview helper for hover state (normally handled via CSS :hover). */
  hovered?: boolean;
  /** Preview helper for hover/focus state on the song seek bar (`voice-shots`). */
  seekHovered?: boolean;
  /** Preview/override for `media.lyrics.pcOverlay` (`off` | `auto` | `always`). */
  lyricsMode?: "off" | "auto" | "always";
  pinHovered?: boolean;
  /** Preview progress 0..1 of the solo -> content transition for deterministic inspection/snapshots. */
  transitionPreview?: number;
  /** Preview helpers for deterministic answer-toolbar screenshots. */
  hoveredAction?: string;
  copiedPreview?: boolean;
  langMenuOpenPreview?: boolean;
  onAction?: (kind: string) => void;
  /** "Try again" of the "Didn't catch that" error: the PC starts listening again. */
  onRetry?: () => void;
  /** Called when the pointer hovers/leaves the island (lets host hold auto-dismiss on "Didn't catch that"). */
  onHoldChange?: (held: boolean) => void;
  onChipClick?: (command: string) => void;
  onMediaControl?: (action: IslandMediaKind) => void;
  onSeek?: (positionSec: number) => void;
  onLyricsMode?: (mode: "off" | "auto" | "always") => void;
  onStopSlow?: () => void;
  /** The "Yes" / "No" of a question (`voice.phase === "confirm"`). */
  onConfirm?: (confirmId: string, yes: boolean) => void;
  /** T76.7: 0-based button choice selection (never sends names). */
  onChoose?: (id: string, ask: string, index: number) => void;
  /** T78.6b: active or recently finished voice timers (PROTOCOL §11). */
  timers?: readonly VoiceTimer[];
  /** T78.6b: timer button callback (`voice_timer_change`). */
  onTimerChange?: (id: string, op: TimerOp) => void;
  /** T78.6b: optional frozen clock for tests/snapshots. */
  timerNowMs?: number;
  onTabHover?: () => void;
  /** T29.5 / T29.10b: top-bar height (6..16 px, default 10) and position. */
  barHeight?: number;
  barPosition?: "left" | "center" | "right";
  /** T30.1b: meeting note recording indicator (visible in all modes including tab bar). */
  recording?: IslandRecordingState | null;
  /** M63 (T63.2b): "show me once" recording state (`show_state` event). */
  showState?: ShowState | null;
  /** T30.1b: top memory-consuming processes with Close buttons. */
  memoryProcesses?: IslandMemoryProcess[];
  onCloseProcess?: (pid: number, name: string) => void;
  /** T30.1: the stop button next to the recording indicator. */
  onStopRecording?: () => void;
  /** T32.F: the live levels; without them the island shows the `level` and `musicLevel` of the event. */
  levels?: LevelSource;
  /** M48 (T48.4): real face state from `face_get` / `face` event (`PROTOCOL.md §M48`). */
  face?: FaceInfo | null;
}

/** T32.F: the meter of the bar: no canvas, only a `transform` that follows the level. */
function TabMeter({ levels, level, background }: { levels?: LevelSource; level?: number; background: string }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!levels) return;
    const draw = () => {
      if (ref.current) ref.current.style.transform = `scaleX(${meterScale(levels.get().music)})`;
    };
    draw();
    return levels.subscribe(draw);
  }, [levels]);
  return <div ref={ref} className="island-tab-meter" style={{ transform: `scaleX(${meterScale(levels ? levels.get().music : level)})`, background }} />;
}

/** T35.1c: mini-player progress/seek row (1s timer while playing, paused = static, no requestAnimationFrame). */
function IslandSeekRow({
  durationSec,
  positionSec,
  positionAt,
  playing,
  canSeek,
  seekHovered,
  onSeek,
}: {
  durationSec: number;
  positionSec?: number | null;
  positionAt?: number;
  playing: boolean;
  canSeek: boolean;
  seekHovered?: boolean;
  onSeek?: (positionSec: number) => void;
}) {
  const trackRef = useRef<HTMLDivElement>(null);
  const [nowMs, setNowMs] = useState(() => Date.now());
  const [dragSec, setDragSec] = useState<number | null>(null);
  const [holdPos, setHoldPos] = useState<{ sec: number; until: number; baseAt: number | undefined } | null>(null);

  useEffect(() => {
    if (!playing || dragSec !== null) return;
    setNowMs(Date.now());
    const id = window.setInterval(() => setNowMs(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [playing, dragSec, positionSec, positionAt]);

  useEffect(() => {
    if (!holdPos) return;
    if (holdPos.baseAt !== positionAt) {
      setHoldPos(null);
      return;
    }
    const left = holdPos.until - Date.now();
    if (left <= 0) {
      setHoldPos(null);
      return;
    }
    const id = window.setTimeout(() => setHoldPos(null), left);
    return () => window.clearTimeout(id);
  }, [holdPos, positionAt]);

  const computePos = (): number => {
    if (dragSec !== null) return dragSec;
    if (holdPos && Date.now() < holdPos.until && holdPos.baseAt === positionAt) return holdPos.sec;
    const base = Math.max(0, positionSec ?? 0);
    if (playing && typeof positionAt === "number") {
      return Math.min(durationSec, Math.floor((base * 1000 + Math.max(0, nowMs - positionAt)) / 1000));
    }
    return Math.min(durationSec, base);
  };

  const shownSec = Math.max(0, Math.min(durationSec, computePos()));
  const ratio = durationSec > 0 ? Math.max(0, Math.min(1, shownSec / durationSec)) : 0;

  const secFromClientX = (clientX: number): number => {
    const el = trackRef.current;
    if (!el) return shownSec;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0) return shownSec;
    const frac = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
    return Math.round(frac * durationSec);
  };

  const commitSeek = (nextSec: number) => {
    const clamped = Math.max(0, Math.min(Math.round(durationSec), Math.round(nextSec)));
    setHoldPos({ sec: clamped, until: Date.now() + 2000, baseAt: positionAt });
    onSeek?.(clamped);
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!canSeek) return;
    e.preventDefault();
    const startSec = secFromClientX(e.clientX);
    setDragSec(startSec);
    let latestSec = startSec;

    const onMove = (ev: PointerEvent) => {
      latestSec = secFromClientX(ev.clientX);
      setDragSec(latestSec);
    };
    const end = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", end);
      setDragSec(null);
    };
    // Only a release moves the player: a cancelled pointer ends the drag (its coordinates mean nothing).
    const onUp = (ev: PointerEvent) => {
      latestSec = secFromClientX(ev.clientX);
      end();
      commitSeek(latestSec);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", end);
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (!canSeek) return;
    let target: number | null = null;
    if (e.key === "ArrowLeft") target = shownSec - 5;
    else if (e.key === "ArrowRight") target = shownSec + 5;
    else if (e.key === "Home") target = 0;
    else if (e.key === "End") target = durationSec;
    if (target === null) return;
    e.preventDefault();
    commitSeek(target);
  };

  const posLabel = formatTime(shownSec);
  const totalLabel = formatTime(durationSec);
  const valueText = t("media.progress", { pos: posLabel, total: totalLabel });

  return (
    <div className="island-seek-row">
      <span className="island-seek-time">{posLabel}</span>
      <div
        ref={trackRef}
        className={`island-seek-wrap${canSeek ? " is-seekable" : ""}${seekHovered && canSeek ? " is-hovered" : ""}${dragSec !== null ? " is-dragging" : ""}`}
        role={canSeek ? "slider" : "progressbar"}
        tabIndex={canSeek ? 0 : undefined}
        aria-label={t("island.media_seek")}
        aria-valuemin={0}
        aria-valuemax={Math.round(durationSec)}
        aria-valuenow={Math.round(shownSec)}
        aria-valuetext={valueText}
        onPointerDown={handlePointerDown}
        onKeyDown={handleKeyDown}
      >
        <div className="island-seek-track">
          <div className="island-seek-fill" style={{ transform: `scaleX(${ratio.toFixed(4)})` }} />
        </div>
        {canSeek && <span className="island-seek-thumb" style={{ left: `${(ratio * 100).toFixed(2)}%` }} aria-hidden="true" />}
      </div>
      <span className="island-seek-time">{totalLabel}</span>
    </div>
  );
}

function formatRecTimer(sec: number): string {
  const s = Math.max(0, Math.floor(sec));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const rem = s % 60;
  const mm = h > 0 ? String(m).padStart(2, "0") : String(m);
  const ss = String(rem).padStart(2, "0");
  return h > 0 ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
}

/** T32.F: the orb of the island draws this often - every frame of a transparent window costs the whole window. */
const ORB_FPS = 15;
/** T34.4: the small orb of the compact island, which is on show for as long as a song plays. */
export const COMPACT_ORB_FPS = 5;
const FLIP_MS = 180;
const COPY_FEEDBACK_MS = 1200;
/**
 * The button of the error card: "Another variant" only when there is an answer to redo (the PC offers `again`);
 * otherwise ("Didn't catch that", "Could not recognise" and the like) "Try again" listens again.
 */
export function errorButtonKind(voice: { actions?: string[] | null } | null | undefined): "again" | "retry" {
  return voice?.actions?.includes("again") ? "again" : "retry";
}
// DESIGN §14.17: the ring is 40 px in both the short capsule and the expanded island (64 px glow buffer canvas).
const ORB_CONTENT_SIZE = 40;
const ORB_GLOW_CANVAS_SIZE = 64;
const SHORT_REPLY_MAX_CHARS = 48;
const SHORT_ERROR_MAX_CHARS = 64;

export interface ConfirmSpec {
  /** Translation key for the primary action button (never derived from message content). */
  actionKey: TranslationKey;
  /** True only for irreversible actions (empty recycle bin, delete list, force close). */
  destructive: boolean;
  /** How header/meta/body are built strictly from `confirm.key` and `args`. */
  layout: "send" | "send_unread" | "enter_form" | "press" | "type" | "open" | "run" | "template";
}

/**
 * Single authoritative table for every `voice.confirm.*` key (T73.17, DESIGN §14.5 & §14.17).
 * Content (`what`, `text`, `name`) NEVER influences the button label or destructive color.
 */
export const CONFIRM_SPECS: Record<string, ConfirmSpec> = {
  "voice.confirm.chat_send": { actionKey: CONFIRM_ACTIONS["voice.confirm.chat_send"], destructive: false, layout: "send" },
  "voice.confirm.chat_send_unread": { actionKey: CONFIRM_ACTIONS["voice.confirm.chat_send_unread"], destructive: false, layout: "send_unread" },
  "voice.confirm.screen_enter": { actionKey: CONFIRM_ACTIONS["voice.confirm.screen_enter"], destructive: false, layout: "send" },
  "voice.confirm.screen_enter_form": { actionKey: CONFIRM_ACTIONS["voice.confirm.screen_enter_form"], destructive: false, layout: "enter_form" },
  "voice.confirm.screen_press": { actionKey: CONFIRM_ACTIONS["voice.confirm.screen_press"], destructive: false, layout: "press" },
  "voice.confirm.screen_type": { actionKey: CONFIRM_ACTIONS["voice.confirm.screen_type"], destructive: false, layout: "type" },
  "voice.confirm.screen_open": { actionKey: CONFIRM_ACTIONS["voice.confirm.screen_open"], destructive: false, layout: "open" },
  "voice.confirm.screen_run": { actionKey: CONFIRM_ACTIONS["voice.confirm.screen_run"], destructive: false, layout: "run" },
  "voice.confirm.agent_screen": { actionKey: CONFIRM_ACTIONS["voice.confirm.agent_screen"], destructive: false, layout: "template" },
  "voice.confirm.agent_question": { actionKey: CONFIRM_ACTIONS["voice.confirm.agent_question"], destructive: false, layout: "template" },
  "voice.confirm.shutdown": { actionKey: CONFIRM_ACTIONS["voice.confirm.shutdown"], destructive: false, layout: "template" },
  "voice.confirm.shutdown_in": { actionKey: CONFIRM_ACTIONS["voice.confirm.shutdown_in"], destructive: false, layout: "template" },
  "voice.confirm.restart": { actionKey: CONFIRM_ACTIONS["voice.confirm.restart"], destructive: false, layout: "template" },
  "voice.confirm.sign_out": { actionKey: CONFIRM_ACTIONS["voice.confirm.sign_out"], destructive: false, layout: "template" },
  "voice.confirm.empty_bin": { actionKey: CONFIRM_ACTIONS["voice.confirm.empty_bin"], destructive: true, layout: "template" },
  "voice.confirm.list_delete": { actionKey: CONFIRM_ACTIONS["voice.confirm.list_delete"], destructive: true, layout: "template" },
  "voice.confirm.close_force": { actionKey: CONFIRM_ACTIONS["voice.confirm.close_force"], destructive: true, layout: "template" },
  "voice.confirm.close_heavy": { actionKey: CONFIRM_ACTIONS["voice.confirm.close_heavy"], destructive: false, layout: "template" },
  "voice.confirm.close_window": { actionKey: CONFIRM_ACTIONS["voice.confirm.close_window"], destructive: false, layout: "template" },
  "voice.confirm.lock": { actionKey: CONFIRM_ACTIONS["voice.confirm.lock"], destructive: false, layout: "template" },
  "voice.confirm.sleep": { actionKey: CONFIRM_ACTIONS["voice.confirm.sleep"], destructive: false, layout: "template" },
  "voice.confirm.screen_pack": { actionKey: CONFIRM_ACTIONS["voice.confirm.screen_pack"], destructive: false, layout: "template" },
  "voice.confirm.screen_on": { actionKey: CONFIRM_ACTIONS["voice.confirm.screen_on"], destructive: false, layout: "template" },
  "voice.confirm.ask_web": { actionKey: CONFIRM_ACTIONS["voice.confirm.ask_web"], destructive: false, layout: "template" },
  "voice.confirm.add_button": { actionKey: CONFIRM_ACTIONS["voice.confirm.add_button"], destructive: false, layout: "template" },
  "voice.confirm.save_button": { actionKey: CONFIRM_ACTIONS["voice.confirm.save_button"], destructive: false, layout: "template" },
  "voice.confirm.run": { actionKey: CONFIRM_ACTIONS["voice.confirm.run"], destructive: false, layout: "template" },
  "voice.confirm.forget": { actionKey: CONFIRM_ACTIONS["voice.confirm.forget"], destructive: false, layout: "template" },
  "voice.confirm.ha": { actionKey: CONFIRM_ACTIONS["voice.confirm.ha"], destructive: false, layout: "template" },
  "voice.confirm.guess": { actionKey: CONFIRM_ACTIONS["voice.confirm.guess"], destructive: false, layout: "template" },
  "voice.confirm.schedule": { actionKey: CONFIRM_ACTIONS["voice.confirm.schedule"], destructive: false, layout: "template" },
};

const DEFAULT_CONFIRM_SPEC: ConfirmSpec = {
  actionKey: DEFAULT_CONFIRM_ACTION,
  destructive: false,
  layout: "template",
};

export interface ConfirmView {
  title: string;
  meta: string;
  body: string;
  actionLabel: string;
  destructive: boolean;
}

/** Resolves confirmation display strictly from `voice.confirm.key` and its structured `args`. */
export function resolveConfirmView(voice: IslandEvent["voice"]): ConfirmView {
  const key = voice?.confirm?.key;
  const args = voice?.confirm?.args ?? {};
  const spec = (key && Object.prototype.hasOwnProperty.call(CONFIRM_SPECS, key) ? CONFIRM_SPECS[key] : undefined) ?? DEFAULT_CONFIRM_SPEC;
  const actionLabel = t(spec.actionKey);
  const place = args.place ?? "";
  const what = args.what ?? "";
  switch (spec.layout) {
    case "send":
      return { title: t("island.ask_send"), meta: place, body: what, actionLabel, destructive: spec.destructive };
    case "send_unread":
      return { title: t("island.ask_send"), meta: place, body: t("island.send_unread"), actionLabel, destructive: spec.destructive };
    case "enter_form":
      return { title: t("island.ask_enter"), meta: place, body: what, actionLabel, destructive: spec.destructive };
    case "press":
      return { title: t("island.ask_press", { what }), meta: place, body: "", actionLabel, destructive: spec.destructive };
    case "type":
      return { title: t("island.ask_type"), meta: place, body: what, actionLabel, destructive: spec.destructive };
    case "open":
      return { title: t("island.ask_open", { what }), meta: place, body: "", actionLabel, destructive: spec.destructive };
    case "run":
      return { title: t("island.ask_run", { what }), meta: place, body: "", actionLabel, destructive: spec.destructive };
    case "template":
    default: {
      const title = key ? (tVoice(key, args, voice?.confirm?.text, voice?.lang) ?? voice?.confirm?.text ?? voice?.reply ?? "") : (voice?.confirm?.text ?? voice?.reply ?? "");
      const body = !key && voice?.reply && voice.reply !== title ? voice.reply : "";
      return { title, meta: "", body, actionLabel, destructive: spec.destructive };
    }
  }
}

/** «Say "send" or "cancel"»: the words of the two buttons; German nouns keep their capital. */
function sayHint(yes: string): string {
  const word = (label: string) => (getLanguage() === "de" ? label : label.toLocaleLowerCase(getLanguage()));
  return t("island.say_hint", { yes: word(yes), no: word(t("common.cancel")) });
}

function isChatQuestionKey(key: string | undefined): boolean {
  return key === "voice.reply.chat_who" || key === "voice.reply.chat_which" || key === "voice.reply.chat_what";
}

function isShortLine(text: string | undefined, maxChars: number): boolean {
  return Boolean(text && !text.includes("\n") && text.length <= maxChars);
}

/** True when `event` renders as the 64 px single-line capsule per DESIGN §14.17. */
export function isShortCapsuleEvent(event: IslandEvent, memoryCount = 0): boolean {
  const v = event.voice;
  if (!v || memoryCount > 0) return false;
  if (validChoices(v.choices)) return false;
  // T76.7 (DESIGN §14.17 Variant A): "You have the mouse, waiting" and "Opened …. Didn't understand the rest"
  // render as a single-line capsule when the text fits in 560 px; otherwise they fall back to expanded.
  if (v.replyKey === "voice.reply.task_paused" && !v.heard && fitsActionCapsule(v.reply, 42)) return true;
  if (isPartialRestKey(v.replyKey) && !v.heard && fitsActionCapsule(v.reply, 46)) return true;
  if (v.slow || v.download || v.confirm || v.phase === "confirm" || v.executing) return false;
  if (v.replyKey === "voice.reply.task_paused" || isChatQuestionKey(v.replyKey)) return false;
  if (v.chips && v.chips.length > 0) return false;
  if (v.actions && v.actions.length > 0 && v.phase !== "error") return false;
  if (v.pasteHint || v.followMs !== undefined || v.heard || v.speakingPart) return false;
  if (v.phase === "error") {
    return !v.reply || isShortLine(v.speakingPart ?? v.reply, SHORT_ERROR_MAX_CHARS);
  }
  if (v.phase === "done") {
    return !v.reply || isShortLine(v.speakingPart ?? v.reply, SHORT_REPLY_MAX_CHARS);
  }
  return !v.reply && !v.understood;
}

export function hasVoiceContent(event: IslandEvent): boolean {
  const v = event.voice;
  if (!v) return false;
  return Boolean(
    v.heard ||
      v.reply ||
      validChoices(v.choices) ||
      v.slow ||
      v.download ||
      v.confirm ||
      v.phase === "confirm" ||
      v.executing ||
      v.understood ||
      v.replyKey === "voice.reply.task_paused" ||
      isChatQuestionKey(v.replyKey),
  );
}

export function expandedStatusText(phase?: IslandVoicePhase, loading?: { etaSec: number } | null): string {
  if (phase === "loading" && loading) return t("m29.model_loading", { sec: loading.etaSec });
  switch (phase) {
    case "listening":
      return t("voice.listening");
    case "recognizing":
      return t("voice.recognizing");
    case "thinking":
      return t("voice.thinking");
    case "speaking":
      return t("island.speaking");
    case "done":
      return t("voice.done");
    case "error":
      return t("voice.error");
    case "loading":
      return t("voice.model_loading");
    case "idle":
    default:
      return t("island.connected");
  }
}

export function chipIconKind(chip: IslandContextChip): "code" | "translate" | "reply" | "help" {
  const hay = `${chip.command} ${chip.label}`.toLowerCase();
  if (hay.includes("translate") || hay.includes("перевед")) return "translate";
  if (hay.includes("reply") || hay.includes("ответ")) return "reply";
  if (hay.includes("copy") || hay.includes("code") || hay.includes("код")) return "code";
  return "help";
}

/** Whether an answer holds a fenced code block (a pair of ``` fences). */
export function hasCodeBlock(text: string | undefined): boolean {
  return Boolean(text && /```[\s\S]*?```/.test(text));
}

/** The chips to show: a "copy code" chip only when the answer has a code block (T26.F.9). */
export function visibleChips(chips: IslandContextChip[] | undefined, reply: string | undefined): IslandContextChip[] {
  return (chips ?? []).filter((c) => chipIconKind(c) !== "code" || hasCodeBlock(reply));
}

/** Splits the first sentence from the rest for §11.3 reply typography. */
function splitFirstSentence(text: string): [string, string] {
  const m = /^([\s\S]*?[.!?])(\s+[\s\S]+)$/.exec(text);
  return m ? [m[1]!, m[2]!] : [text, ""];
}

/** The answer; while it is read aloud (T53.6) the part that sounds, and a click shows the whole of it. */
function AnswerText({ text, part, paste }: { text: string; part?: string; paste: boolean }) {
  const [opened, setOpened] = useState<string | null>(null);
  const spoken = opened === text ? undefined : part;
  const [first, rest] = spoken || paste ? [text, ""] : splitFirstSentence(text);
  return (
    <div className={paste ? "island-reply is-paste" : "island-reply"} onClick={spoken ? () => setOpened(text) : undefined}>
      {spoken ? (
        <div key={spoken} className="island-spoken">
          {spoken}
        </div>
      ) : rest ? (
        <>
          {first}
          <span className="island-reply-rest">{rest}</span>
        </>
      ) : (
        text
      )}
    </div>
  );
}

function renderChipIcon(kind: "code" | "translate" | "reply" | "help") {
  switch (kind) {
    case "code":
      return <Code size={14} strokeWidth={1.75} aria-hidden="true" />;
    case "translate":
      return <Languages size={14} strokeWidth={1.75} aria-hidden="true" />;
    case "reply":
      return <Reply size={14} strokeWidth={1.75} aria-hidden="true" />;
    case "help":
      return <HelpCircle size={14} strokeWidth={1.75} aria-hidden="true" />;
  }
}

function prefersReducedMotion(): boolean {
  return typeof window !== "undefined" && typeof window.matchMedia === "function"
    ? window.matchMedia("(prefers-reduced-motion: reduce)").matches
    : false;
}

/**
 * Floating Island surface for PC (TASKS.md §T26.5b / §T26.F.9):
 * - `hidden`, `tab` (96x6 bar in 160x24 hit zone)
 * - `compact` (360x56 / 72, 32px orb)
 * - `expanded` solo (260x230, 140px orb + centered status line) and with content (520 x <=360, 72px orb left + right content column),
 *   with icon-first answer bar (lucide-react 18px, 1.75 stroke) and context chips.
 */
export default function Island({
  event,
  theme = "dark",
  windowStyle,
  colorFrom = "#22d3ee",
  colorTo = "#d946ef",
  hovered = false,
  seekHovered = false,
  lyricsMode: lyricsModeProp,
  pinHovered = false,
  transitionPreview,
  hoveredAction,
  copiedPreview = false,
  langMenuOpenPreview = false,
  onAction,
  onRetry,
  onHoldChange,
  onChipClick,
  onMediaControl,
  onSeek,
  onLyricsMode,
  onStopSlow,
  onConfirm,
  onChoose,
  timers,
  onTimerChange,
  timerNowMs,
  onTabHover,
  barHeight = 10,
  barPosition = "center",
  recording,
  memoryProcesses,
  onCloseProcess,
  onStopRecording,
  levels,
  face = null,
  showState = null,
}: IslandProps) {
  const { mode, lyrics, voice } = event;
  const externalLyricsMode = lyricsModeProp ?? event.lyricsMode;
  const [localLyricsMode, setLocalLyricsMode] = useState<"off" | "auto" | "always">(externalLyricsMode ?? "auto");
  const lastActiveLyricsModeRef = useRef<"auto" | "always">(localLyricsMode === "always" ? "always" : "auto");
  useEffect(() => {
    if (externalLyricsMode !== undefined) {
      setLocalLyricsMode(externalLyricsMode);
      if (externalLyricsMode !== "off") lastActiveLyricsModeRef.current = externalLyricsMode;
    }
  }, [externalLyricsMode]);
  const changeLyricsMode = (next: "off" | "auto" | "always") => {
    setLocalLyricsMode(next);
    if (next !== "off") lastActiveLyricsModeRef.current = next;
    onLyricsMode?.(next);
  };
  const [langMenuOpen, setLangMenuOpen] = useState(false);
  const [copied, setCopied] = useState(false);
  const copyTimerRef = useRef<number | null>(null);
  const langRef = useRef<HTMLDivElement>(null);

  const [timerExpanded, setTimerExpanded] = useState(false);
  const confirmId = voice?.phase === "confirm" ? voice.confirmId : undefined;
  // T29.6: the button that is about to be made: its icon, caption and page.
  const draft = voice?.confirm?.args;
  const memCount = memoryProcesses?.length ?? 0;
  const hasActiveVoice = Boolean(voice?.active || (voice && hasVoiceContent(event)));
  const isTimerMode = Boolean(
    mode === "expanded" && memCount === 0 && event.timer && timers && timers.length > 0 && !hasActiveVoice,
  );
  const hasDoneTimer = Boolean(timers?.some((x) => x.done));
  const isTimerDone = isTimerMode && event.timer === "done" && hasDoneTimer;
  const showTimerExpanded = isTimerMode && !isTimerDone && timerExpanded;
  const isTimerCapsule = isTimerMode && !isTimerDone && !timerExpanded;
  useEffect(() => {
    if (!isTimerMode || isTimerDone) setTimerExpanded(false);
  }, [isTimerMode, isTimerDone]);
  const isCapsule = mode === "expanded" && (isTimerCapsule || isShortCapsuleEvent(event, memCount));
  const rawHasContent = mode === "expanded" && !isCapsule && (hasVoiceContent(event) || memCount > 0 || isTimerDone || showTimerExpanded);
  const [stickyContent, setStickyContent] = useState(rawHasContent);
  const prevModeRef = useRef(mode);
  const prevPhaseRef = useRef<IslandVoicePhase | undefined>(voice?.phase);

  // Stay in expanded content layout until leaving expanded OR switching back to a clean capsule state.
  if (mode !== "expanded") {
    if (stickyContent) setStickyContent(false);
  } else if (rawHasContent) {
    if (!stickyContent) setStickyContent(true);
  } else if (isCapsule && stickyContent) {
    setStickyContent(false);
  }

  const previewRatio = typeof transitionPreview === "number" ? transitionPreview : -1;
  const gtZero = previewRatio > 0;
  const ltOne = previewRatio < 1;
  const isPreviewMid = mode === "expanded" && gtZero && ltOne;
  const isContent = mode === "expanded" && (rawHasContent || (stickyContent && !isCapsule) || isPreviewMid);

  const panelRef = useRef<HTMLDivElement>(null);
  const prevSizeRef = useRef<{ w: number; h: number; r: number } | null>(null);
  const prevIsContentRef = useRef(isContent);
  const flipTimerRef = useRef<number | null>(null);
  const [flipping, setFlipping] = useState(false);
  const [animateContent, setAnimateContent] = useState(false);

  useEffect(() => {
    prevModeRef.current = mode;
    prevPhaseRef.current = voice?.phase;
  }, [mode, voice?.phase]);

  useEffect(() => {
    setCopied(false);
    if (copyTimerRef.current !== null) {
      window.clearTimeout(copyTimerRef.current);
      copyTimerRef.current = null;
    }
  }, [voice?.reply]);

  useEffect(
    () => () => {
      if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
    },
    [],
  );

  useEffect(() => {
    if (!langMenuOpen) return;
    const onDown = (e: PointerEvent) => {
      if (langRef.current && !langRef.current.contains(e.target as Node)) setLangMenuOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setLangMenuOpen(false);
    };
    window.addEventListener("pointerdown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("pointerdown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [langMenuOpen]);

  // DESIGN §14.17: single surface smoothly resizes in 180 ms when switching capsule <-> expanded.
  useLayoutEffect(() => {
    if (mode !== "expanded" || isPreviewMid) {
      prevIsContentRef.current = isContent;
      if (flipping) setFlipping(false);
      if (animateContent) setAnimateContent(false);
      return;
    }

    const panelEl = panelRef.current;
    if (!panelEl) return;

    const changed = prevIsContentRef.current !== isContent;
    const prevSize = prevSizeRef.current;
    prevIsContentRef.current = isContent;

    const targetW = panelEl.offsetWidth;
    const targetH = panelEl.offsetHeight;
    const targetR = isContent ? 24 : 32;
    prevSizeRef.current = { w: targetW, h: targetH, r: targetR };

    if (!changed || !prevSize || prefersReducedMotion()) {
      if (flipping) setFlipping(false);
      if (animateContent) setAnimateContent(false);
      return;
    }

    if (prevSize.w === targetW && prevSize.h === targetH && prevSize.r === targetR) return;

    if (flipTimerRef.current !== null) {
      window.clearTimeout(flipTimerRef.current);
      flipTimerRef.current = null;
    }

    setFlipping(true);
    setAnimateContent(isContent);

    panelEl.style.transition = "none";
    panelEl.style.width = `${prevSize.w}px`;
    panelEl.style.height = `${prevSize.h}px`;
    panelEl.style.borderRadius = `${prevSize.r}px`;

    void panelEl.offsetWidth;

    const easing = "cubic-bezier(0.2, 0.8, 0.2, 1)";
    panelEl.style.transition = `width ${FLIP_MS}ms ${easing}, height ${FLIP_MS}ms ${easing}, border-radius ${FLIP_MS}ms ${easing}`;
    panelEl.style.width = `${targetW}px`;
    panelEl.style.height = `${targetH}px`;
    panelEl.style.borderRadius = `${targetR}px`;

    flipTimerRef.current = window.setTimeout(() => {
      flipTimerRef.current = null;
      if (panelRef.current) {
        panelRef.current.style.transition = "";
        panelRef.current.style.width = "";
        panelRef.current.style.height = "";
        panelRef.current.style.borderRadius = "";
      }
      setFlipping(false);
      setAnimateContent(false);
    }, FLIP_MS);
  }, [mode, isContent, isPreviewMid, voice?.phase, voice?.reply]);

  useEffect(
    () => () => {
      if (flipTimerRef.current !== null) window.clearTimeout(flipTimerRef.current);
    },
    [],
  );

  // The orb of a dictation is drawn by `DictationOrb`, not by the island.
  if (mode === "hidden" || mode === "orb") return null;

  const derived = ringStateFromIsland(event);
  const ringState = face ? face.state : derived.ringState;
  const ringProgress = face ? face.progress : derived.progress;
  const isError = face ? face.state === "error" : derived.isError;
  const isMusic = derived.isMusic;
  const ringLevel = face
    ? face.state === "listen" || face.state === "speak"
      ? (face.level ?? (isMusic ? (event.musicLevel ?? 0) : (voice?.level ?? 0)))
      : 0
    : isMusic
      ? (event.musicLevel ?? 0)
      : (voice?.level ?? 0);
  const ringLevelSource =
    face && face.state !== "listen" && face.state !== "speak"
      ? undefined
      : levels
        ? () => (face ? Math.max(face.level ?? 0, levels.get().voice) : isMusic ? levels.get().music : levels.get().voice)
        : undefined;
  const voiceActive = Boolean(voice?.active);

  if (mode === "tab") {
    const clampedHeight = Math.max(6, Math.min(16, barHeight));
    const hasMeter = Boolean(event.playing || event.musicLevel !== undefined);
    return (
      <div className="island-host" data-island-theme={theme} data-style={windowStyle}>
        <div
          className={`island-tab-zone pos-${barPosition}`}
          style={{ height: clampedHeight + 8 }}
          onPointerEnter={onTabHover}
          role="region"
          aria-label={t("orb.aria")}
        >
          <div className={`island-tab-bar${recording?.active ? " is-recording" : ""}`} style={{ height: recording?.active ? Math.max(clampedHeight, 18) : clampedHeight }}>
            {hasMeter && (
              <TabMeter levels={levels} level={event.musicLevel} background={`linear-gradient(90deg, ${colorFrom ?? "#22d3ee"}, ${colorTo ?? "#d946ef"})`} />
            )}
            {recording?.active && (
              <span className="island-tab-rec" aria-label={t("m30.rec_label")}>
                <span className="island-rec-dot" aria-hidden="true" />
                <span>{formatRecTimer(recording.elapsedSec)}</span>
              </span>
            )}
            {showState?.recording && (
              <span className="island-tab-rec" aria-label={t("show.recording", { time: formatRecTimer(showState.seconds), count: showState.steps })}>
                <span className="island-rec-dot" aria-hidden="true" />
                <span>{t("show.recording", { time: formatRecTimer(showState.seconds), count: showState.steps })}</span>
              </span>
            )}
          </div>
        </div>
      </div>
    );
  }

  if (mode === "compact") {
    const lyrics = songView(event);
    // The previous line comes from the PC, which knows the song: nothing is remembered here, so a new track, a jump or
    // a voice request in between never leaves an old line on show.
    const prevLyric = lyrics?.prev;
    const hasActiveLyric = Boolean(lyrics?.current);
    const hasSong = Boolean(lyrics);
    const countdownKnown = !hasActiveLyric && typeof lyrics?.nextInSec === "number" && lyrics.nextInSec >= 0;
    const countdownUnknown = !hasActiveLyric && Boolean(lyrics?.lyricsPending || lyrics?.nextInSec === null);
    const hasLyricsContent = hasActiveLyric || countdownKnown || countdownUnknown;
    const hasSyncedLyrics = Boolean(lyrics && (event.lyrics?.status === "ready" || hasActiveLyric || countdownKnown));
    const showLyricsRow = !voiceActive && localLyricsMode !== "off" && hasLyricsContent;
    const pausedPinned = hasSong && showLyricsRow && localLyricsMode === "always" && !lyrics?.playing;
    const showThirdRow = !hasSong
      || Boolean(recording?.active)
      || voiceActive
      || showLyricsRow;
    const trackSummary =
      lyrics?.title && lyrics?.artist
        ? `${lyrics.title} — ${lyrics.artist}`
        : (lyrics?.title ?? lyrics?.artist ?? "");
    const hasTwoLines = hasSong
      ? hasActiveLyric
        ? Boolean(lyrics?.next)
        : countdownKnown || countdownUnknown
      : false;
    // T35.1c: fixed 440px mini-player when song is present; 3-row with lyrics, 2-row without.
    const lyricLines = hasSong && hasActiveLyric ? { current: lyrics?.current, next: lyrics?.next } : { current: trackSummary || lyrics?.title, next: lyrics?.artist };
    const wraps = hasSong && hasActiveLyric && currentWraps(lyricLines.current);
    const panelWidth = hasSong ? 440 : undefined;
    const slow = voice?.slow;
    const slowOverdue = slow && (slow.elapsedSec ?? 0) > slow.etaSec * 2;
    const slowPct = slow ? Math.min(95, Math.round(((slow.elapsedSec ?? 0) / Math.max(1, slow.etaSec)) * 100)) : 0;
    const playPauseLabel = lyrics?.playing ? t("island.media_pause") : t("island.media_play");

    return (
      <div className="island-host" data-island-theme={theme} data-style={windowStyle}>
        <div
          className={`island-panel island-compact island-notch${hasTwoLines ? " two-lines" : ""}${wraps ? " wraps" : ""}${hasSong ? " is-lyrics is-song" : ""}${hovered ? " is-hovered" : ""}`}
          style={panelWidth ? ({ "--cw": `${panelWidth}px` } as CSSProperties) : undefined}
          role="status"
        >
          {hasSong ? (
            <>
              {typeof lyrics?.durationSec === "number" && lyrics.durationSec > 0 && (
                <IslandSeekRow
                  durationSec={lyrics.durationSec}
                  positionSec={lyrics.positionSec}
                  positionAt={lyrics.positionAt}
                  playing={lyrics.playing}
                  canSeek={lyrics.canSeek === true}
                  seekHovered={seekHovered}
                  onSeek={onSeek}
                />
              )}
              <div className="island-player-row">
                <div className="island-player-media">
                  {voiceActive ? (
                    <div className={`island-player-orb${isError ? " is-error" : ""}`}>
                      <RingFace
                        state={ringState}
                        variant="mini"
                        theme={theme}
                        size={44}
                        progress={ringProgress}
                        level={ringLevel}
                        levelSource={ringLevelSource}
                        maxFps={COMPACT_ORB_FPS}
                        staticFrame={false}
                      />
                    </div>
                  ) : lyrics?.art ? (
                    <img className="island-song-cover" src={lyrics.art} alt="" width={40} height={40} />
                  ) : (
                    <div className="island-song-cover is-placeholder" aria-hidden="true">
                      <Music size={16} strokeWidth={1.75} />
                    </div>
                  )}
                </div>
                <div className="island-player-meta">
                  <div className="island-player-title">{lyrics?.title ?? ""}</div>
                  {lyrics?.artist && <div className="island-player-artist">{lyrics.artist}</div>}
                </div>
                <div className="island-player-controls">
                  {hasSyncedLyrics && (
                    <button
                      type="button"
                      className={`island-player-btn is-lyrics-toggle${localLyricsMode !== "off" ? " is-active" : ""}`}
                      title={localLyricsMode === "off" ? t("island.lyrics_show") : t("island.lyrics_hide")}
                      aria-label={localLyricsMode === "off" ? t("island.lyrics_show") : t("island.lyrics_hide")}
                      aria-pressed={localLyricsMode !== "off"}
                      onClick={() => changeLyricsMode(localLyricsMode === "off" ? lastActiveLyricsModeRef.current : "off")}
                    >
                      <Captions size={16} strokeWidth={1.75} aria-hidden="true" />
                    </button>
                  )}
                  <button
                    type="button"
                    className="island-player-btn"
                    title={t("island.media_prev")}
                    aria-label={t("island.media_prev")}
                    onClick={() => onMediaControl?.("prev")}
                  >
                    <SkipBack size={16} strokeWidth={1.75} aria-hidden="true" />
                  </button>
                  <button
                    type="button"
                    className="island-player-btn is-play"
                    title={playPauseLabel}
                    aria-label={playPauseLabel}
                    onClick={() => onMediaControl?.("play_pause")}
                  >
                    {lyrics?.playing ? (
                      <Pause size={16} strokeWidth={1.75} aria-hidden="true" />
                    ) : (
                      <Play size={16} strokeWidth={1.75} aria-hidden="true" />
                    )}
                  </button>
                  <button
                    type="button"
                    className="island-player-btn"
                    title={t("island.media_next")}
                    aria-label={t("island.media_next")}
                    onClick={() => onMediaControl?.("next")}
                  >
                    <SkipForward size={16} strokeWidth={1.75} aria-hidden="true" />
                  </button>
                </div>
              </div>
            </>
          ) : (
            <div className="island-compact-left">
              <div className={`island-orb-wrap compact${isError ? " is-error" : ""}`}>
                <RingFace
                  state={ringState}
                  variant="mini"
                  theme={theme}
                  size={44}
                  progress={ringProgress}
                  level={ringLevel}
                  levelSource={ringLevelSource}
                  maxFps={COMPACT_ORB_FPS}
                  staticFrame={face ? face.state === "muted" : !voiceActive && !isMusic}
                />
              </div>
            </div>
          )}
          {showThirdRow && (
            <div className={`island-compact-text${pausedPinned ? " is-paused-pinned" : ""}${pinHovered ? " is-pin-hovered" : ""}`}>
              {hasSong && showLyricsRow && (
                <button
                  type="button"
                  className={`island-lyrics-pin${localLyricsMode === "always" ? " is-pinned" : ""}`}
                  title={localLyricsMode === "always" ? t("island.lyrics_unpin") : t("island.lyrics_pin")}
                  aria-label={localLyricsMode === "always" ? t("island.lyrics_unpin") : t("island.lyrics_pin")}
                  aria-pressed={localLyricsMode === "always"}
                  onClick={() => changeLyricsMode(localLyricsMode === "always" ? "auto" : "always")}
                >
                  {localLyricsMode === "always" ? (
                    <PinOff size={14} strokeWidth={1.75} aria-hidden="true" />
                  ) : (
                    <Pin size={14} strokeWidth={1.75} aria-hidden="true" />
                  )}
                </button>
              )}
              {recording?.active && (
                <span className="island-rec-pill" aria-label={t("m30.rec_label")}>
                  <span className="island-rec-dot" aria-hidden="true" />
                  <span>{formatRecTimer(recording.elapsedSec)}</span>
                  {onStopRecording && (
                    <button type="button" className="island-rec-stop" title={t("voice.chip.note_stop")} aria-label={t("voice.chip.note_stop")} onClick={onStopRecording}>
                      <Square size={9} strokeWidth={2.5} fill="currentColor" aria-hidden="true" />
                    </button>
                  )}
                </span>
              )}
              {showState?.recording && (
                <span className="island-rec-pill" aria-label={t("show.recording", { time: formatRecTimer(showState.seconds), count: showState.steps })}>
                  <span className="island-rec-dot" aria-hidden="true" />
                  <span>{t("show.recording", { time: formatRecTimer(showState.seconds), count: showState.steps })}</span>
                </span>
              )}
              {voiceActive && slow ? (
                <div className="island-slow">
                  <div className="island-slow-row">
                    <span>{slowOverdue ? t("island.slow_almost") : t("island.slow_eta", { s: Math.max(1, Math.round(slow.etaSec)) })}</span>
                    {onStopSlow && (
                      <button type="button" className="island-stop-btn" onClick={onStopSlow}>
                        {t("island.stop")}
                      </button>
                    )}
                  </div>
                  <div className="island-slow-track">
                    <div className="island-slow-fill" style={{ width: `${Math.max(12, slowPct)}%` }} />
                  </div>
                </div>
              ) : voiceActive ? (
                <div className="island-lyric-current">{compactVoiceText(voice, t("voice.listening"))}</div>
              ) : hasActiveLyric ? (
                <div className="island-lyrics-track" key={lyrics?.current}>
                  <div className="island-lyric-dim island-lyric-prev">{prevLyric ?? ""}</div>
                  {wraps ? (
                    <div className="island-lyric-current is-two-line">{lyrics?.current}</div>
                  ) : (
                    <>
                      <div className="island-lyric-current">{lyrics?.current}</div>
                      <div className="island-lyric-dim island-lyric-next">{lyrics?.next ?? ""}</div>
                    </>
                  )}
                </div>
              ) : countdownKnown ? (
                <div className="island-lyric-next">
                  {t("island.lyrics_in", { time: formatTime(Math.max(0, Math.round(lyrics?.nextInSec ?? 0))) })}
                </div>
              ) : countdownUnknown ? (
                <div className="island-lyric-next island-lyrics-dots" aria-label={t("island.lyrics_waiting")}>
                  <span className="island-lyrics-dot" />
                  <span className="island-lyrics-dot" />
                  <span className="island-lyrics-dot" />
                </div>
              ) : null}
            </div>
          )}
        </div>
      </div>
    );
  }

  // mode === "expanded": Single opaque surface (DESIGN §14.17).
  // Short capsule (64 px, 240–560 px) for listening/thinking/heard-nothing/1-line done/1-line error.
  // Expanded (560 px, r=24, p=20) for reply, working, confirm, choice, hint, paused, memory.
  const slow = voice?.slow;
  const slowOverdue = slow && (slow.elapsedSec ?? 0) > slow.etaSec * 2;
  const slowPct = slow ? Math.min(95, Math.round(((slow.elapsedSec ?? 0) / Math.max(1, slow.etaSec)) * 100)) : 0;
  const actions = voice?.actions ?? [];
  const hasCopy = actions.includes("copy");
  const hasInsert = actions.includes("insert");
  const hasSpeak = actions.includes("speak");
  const hasAgain = actions.includes("again");
  const showLang = actions.some((a) => a === "lang" || a.startsWith("lang:"));
  const hasGroup1 = hasCopy || hasInsert || hasSpeak;
  const hasMemoryButton = actions.includes("memory");
  const hasActions = hasGroup1 || hasAgain || showLang || hasMemoryButton;
  const stopRecording = onStopRecording && (
    <button type="button" className="island-rec-stop" title={t("voice.chip.note_stop")} aria-label={t("voice.chip.note_stop")} onClick={onStopRecording}>
      <Square size={9} strokeWidth={2.5} fill="currentColor" aria-hidden="true" />
    </button>
  );
  const statusLabel = voice?.stopHint ? t(voice.stopHint === "voice" ? "m34.stop_voice" : "m34.stop_esc") : expandedStatusText(voice?.phase, voice?.loading);
  const currentLang = locale();
  const isCopied = copied || copiedPreview;
  const isSpeaking = voice?.phase === "speaking";
  const isAgainSpinning = Boolean(voiceActive && (voice?.phase === "thinking" || voice?.phase === "recognizing" || voice?.phase === "loading"));
  const menuOpen = langMenuOpen || langMenuOpenPreview;

  const hasChoices = Boolean(validChoices(voice?.choices));
  const isPaused = voice?.replyKey === "voice.reply.task_paused";
  const isPartialRest = isPartialRestKey(voice?.replyKey);
  const isChatWhich = voice?.replyKey === "voice.reply.chat_which";
  const isChatHint = voice?.replyKey === "voice.reply.chat_who" || voice?.replyKey === "voice.reply.chat_what";
  const isConfirmMode = Boolean((voice?.phase === "confirm" || voice?.confirm) && !isPaused && !isChatWhich && !isChatHint && !hasChoices);
  const isWorkingMode = Boolean(
    !isConfirmMode && !isPaused && !isPartialRest && !isChatWhich && !isChatHint && !hasChoices && voice?.phase !== "error" && (voice?.slow || voice?.download || voice?.executing),
  );
  const isReplyMode = Boolean(!isConfirmMode && !isPaused && !isPartialRest && !isChatWhich && !isChatHint && !hasChoices && !isWorkingMode && voice?.phase !== "error" && voice?.reply);

  const easeOutCurve = (p: number) => 1 - Math.pow(1 - Math.max(0, Math.min(1, p)), 3);
  const previewT = isPreviewMid ? previewRatio : 0;
  const previewEase = easeOutCurve(previewT);
  const contentT = Math.max(0, Math.min(1, (previewT * FLIP_MS - 60) / 120));
  const previewPanelStyle = isPreviewMid
    ? {
        width: `${Math.round(240 + (560 - 240) * previewEase)}px`,
        height: `${Math.round(64 + (140 - 64) * previewEase)}px`,
        borderRadius: `${Math.round(32 + (24 - 32) * previewEase)}px`,
      }
    : undefined;
  const previewContentStyle = isPreviewMid
    ? {
        opacity: contentT,
      }
    : undefined;

  const handleCopy = () => {
    setCopied(true);
    if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
    copyTimerRef.current = window.setTimeout(() => {
      copyTimerRef.current = null;
      setCopied(false);
    }, COPY_FEEDBACK_MS);
    onAction?.("copy");
  };

  // Working state: single step title, single 2 px bar (never two), icon-only Stop on inline-end.
  const workingTitle =
    voice?.understood?.text ??
    (voice?.download
      ? t("m29.screen_pack_downloading", { pct: Math.round(voice.download.pct) })
      : slow
        ? slowOverdue
          ? t("island.slow_almost")
          : t("island.slow_eta", { s: Math.max(1, Math.round(slow.etaSec)) })
        : statusLabel);
  const workingPct = voice?.download
    ? Math.max(4, Math.min(100, voice.download.pct))
    : slow && typeof slow.elapsedSec === "number"
      ? Math.max(8, slowPct)
      : null;

  // Confirm view derived strictly from confirm.key table (never from message content).
  const confirmView = resolveConfirmView(voice);
  // Real chat questions (`voice.reply.chat_who`, `chat_which`, `chat_what`): line 1 is header, rest is hint or names.
  const chatRaw = voice?.reply ?? (voice?.replyKey ? (tVoice(voice.replyKey, voice.replyArgs, undefined, voice.lang) ?? "") : "");
  const [chatTitle = "", ...chatRestLines] = chatRaw.split("\n");
  const chatRest = chatRestLines.join("\n").trim();
  const chatNames = isChatWhich
    ? chatRest
        .split(/,\s*/)
        .map((n) => n.trim())
        .filter(Boolean)
        .slice(0, 4)
    : [];
  const pausedTitle = voice?.reply || t("voice.reply.task_paused");

  // Capsule text (15/600).
  const capsuleText =
    voice?.phase === "error"
      ? (voice.speakingPart ?? voice.reply ?? statusLabel)
      : voice?.phase === "done"
        ? (voice.speakingPart ?? voice.reply ?? statusLabel)
        : statusLabel;

  return (
    <div
      className="island-host"
      data-island-theme={theme}
      data-style={windowStyle}
      onPointerEnter={() => onHoldChange?.(true)}
      onPointerLeave={() => onHoldChange?.(false)}
    >
      <div
        ref={panelRef}
        className={`island-panel island-expanded ${isContent ? "is-content is-w-560" : "is-capsule"}${isTimerCapsule ? " is-timer-capsule" : ""}${flipping || isPreviewMid ? " is-transitioning" : ""}${hovered ? " is-hovered" : ""}`}
        style={previewPanelStyle}
        role="dialog"
        aria-label={t("orb.aria")}
        onMouseEnter={isTimerMode && !isTimerDone ? () => setTimerExpanded(true) : undefined}
        onMouseLeave={isTimerMode && !isTimerDone ? () => setTimerExpanded(false) : undefined}
        onBlurCapture={
          isTimerMode && !isTimerDone
            ? (e) => {
                if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setTimerExpanded(false);
              }
            : undefined
        }
      >
        <div className={`island-orb-slot ${isContent ? "is-content" : "is-capsule"}`}>
          <div className={`island-orb-wrap expanded${isError ? " is-error" : ""}`}>
            <RingFace
              state={ringState}
              variant="widget"
              theme={theme}
              size={ORB_GLOW_CANVAS_SIZE}
              ringDiameterPx={ORB_CONTENT_SIZE}
              progress={ringProgress}
              level={ringLevel}
              levelSource={ringLevelSource}
              maxFps={ORB_FPS}
            />
          </div>
        </div>

        {!isContent ? (
          isTimerCapsule ? (
            <div className="island-capsule-copy">
              <IslandTimers
                mode="capsule"
                timers={timers!}
                onTimerChange={onTimerChange}
                nowMs={timerNowMs}
              />
            </div>
          ) : (
          <>
            <div className="island-capsule-copy">
              {showState?.recording ? (
                (() => {
                  const showTime = formatRecTimer(showState.seconds);
                  const full = t("show.recording", { time: showTime, count: showState.steps });
                  const label = full.length > 23 ? `${showTime} · ${showState.steps}` : full;
                  return (
                    <div className="island-capsule-title" style={{ display: "flex", alignItems: "center", gap: 7 }}>
                      <span className="island-rec-dot" aria-hidden="true" />
                      <span>{label}</span>
                    </div>
                  );
                })()
              ) : (
                <div className="island-capsule-title">{capsuleText}</div>
              )}
              {recording?.active && (
                <span className="island-rec-pill" aria-label={t("m30.rec_label")}>
                  <span className="island-rec-dot" aria-hidden="true" />
                  <span>{formatRecTimer(recording.elapsedSec)}</span>
                  {stopRecording}
                </span>
              )}
            </div>
            {isPaused ? (
              <div className="island-capsule-actions">
                <button
                  type="button"
                  className="island-capsule-btn"
                  onClick={() => onConfirm?.(voice?.confirmId ?? "", true)}
                >
                  {t("talk.btn_resume")}
                </button>
                <button
                  type="button"
                  className="island-capsule-action"
                  onClick={() => (voice?.confirmId ? onConfirm?.(voice.confirmId, false) : onStopSlow?.())}
                >
                  {t("island.stop")}
                </button>
              </div>
            ) : isPartialRest ? (
              <button type="button" className="island-capsule-action" onClick={() => onRetry?.()}>
                {t("island.retry")}
              </button>
            ) : voice?.phase === "error" && (
              errorButtonKind(voice) === "retry" ? (
                <button type="button" className="island-capsule-action" onClick={() => onRetry?.()}>
                  {t("island.retry")}
                </button>
              ) : (
                <button type="button" className="island-capsule-action" onClick={() => onAction?.("again")}>
                  {t("island.again")}
                </button>
              )
            )}
          </>
          )
        ) : (
          <div
            className={`island-content-col${animateContent ? " is-entering" : ""}`}
            style={previewContentStyle}
          >
            {isTimerDone ? (
              <IslandTimers mode="done" timers={timers!} onTimerChange={onTimerChange} nowMs={timerNowMs} />
            ) : showTimerExpanded ? (
              <IslandTimers mode="expanded" timers={timers!} onTimerChange={onTimerChange} nowMs={timerNowMs} />
            ) : isWorkingMode ? (
              <div className="island-work">
                <div className="island-work-row">
                  <div className="island-work-title">{workingTitle}</div>
                  {onStopSlow && (
                    <button
                      type="button"
                      className="island-work-stop"
                      aria-label={t("island.stop")}
                      title={t("island.stop")}
                      onClick={onStopSlow}
                    >
                      <Square size={12} strokeWidth={2} fill="currentColor" aria-hidden="true" />
                    </button>
                  )}
                </div>
                <div className="island-progress-track" role="progressbar" aria-valuenow={workingPct ?? undefined} aria-valuemin={0} aria-valuemax={100}>
                  <div
                    className={`island-progress-fill${workingPct === null ? " is-indeterminate" : ""}`}
                    style={workingPct !== null ? { width: `${workingPct}%` } : undefined}
                  />
                </div>
              </div>
            ) : hasChoices ? (
              <div className="island-choices-block">
                <div className="island-confirm-title">{chatTitle || pausedTitle}</div>
                <ChoiceOptions
                  choices={voice?.choices}
                  lang={voice?.lang}
                  onChoose={(ask, index) => onChoose?.(voice?.confirmId ?? "", ask, index)}
                  onCancel={() => (voice?.confirmId ? onConfirm?.(voice.confirmId, false) : onStopSlow?.())}
                />
              </div>
            ) : isPartialRest ? (
              <>
                {voice?.heard && <div className="island-heard">{voice.heard}</div>}
                <div className="island-confirm-title">{voice?.reply ?? chatTitle}</div>
                <div className="island-confirm-row">
                  <button type="button" className="island-capsule-action" onClick={() => onRetry?.()}>
                    {t("island.retry")}
                  </button>
                </div>
              </>
            ) : isPaused ? (
              <>
                {voice?.heard && <div className="island-heard">{voice.heard}</div>}
                <div className="island-confirm-title">{pausedTitle}</div>
                <div className="island-confirm-row">
                  <button
                    type="button"
                    className="island-confirm-btn is-yes"
                    onClick={() => onConfirm?.(voice?.confirmId ?? "", true)}
                  >
                    {t("talk.btn_resume")}
                  </button>
                  <button
                    type="button"
                    className="island-confirm-btn is-no"
                    onClick={() => (voice?.confirmId ? onConfirm?.(voice.confirmId, false) : onStopSlow?.())}
                  >
                    {t("island.stop")}
                  </button>
                </div>
              </>
            ) : isChatWhich ? (
              <>
                <div className="island-choice-head">
                  <div className="island-confirm-title">{chatTitle}</div>
                </div>
                {chatNames.length > 0 && (
                  <div className="island-choice-list">
                    {chatNames.map((name, idx) => (
                      <div key={idx} className="island-choice-text">
                        {name}
                      </div>
                    ))}
                  </div>
                )}
              </>
            ) : isChatHint ? (
              <>
                <div className="island-confirm-title">{chatTitle}</div>
                {chatRest && <div className="island-hint-text">{chatRest}</div>}
              </>
            ) : isConfirmMode ? (
              <>
                <div className="island-confirm-head">
                  <div className="island-confirm-title">{confirmView.title}</div>
                  {confirmView.meta && <div className="island-confirm-app">{confirmView.meta}</div>}
                </div>
                {confirmView.body && <div className="island-confirm-body">{confirmView.body}</div>}
                {confirmId && draft?.icon && (
                  <div className="island-draft">
                    <span className="island-draft-key">
                      <Icon icon={draft.icon} size={20} />
                      <span className="island-draft-label">{draft.label}</span>
                    </span>
                    <span className="island-draft-page">{draft.page}</span>
                  </div>
                )}
                <div className="island-confirm-row">
                  <button
                    type="button"
                    className={`island-confirm-btn is-yes${confirmView.destructive ? " is-destructive" : ""}`}
                    onClick={() => onConfirm?.(voice?.confirmId ?? "", true)}
                  >
                    {confirmView.actionLabel}
                  </button>
                  <button
                    type="button"
                    className="island-confirm-btn is-no"
                    onClick={() => onConfirm?.(voice?.confirmId ?? "", false)}
                  >
                    {t("common.cancel")}
                  </button>
                </div>
                {/* T75.7: the words that answer this card; nothing where only a press does. */}
                {voice?.confirm?.voice && <div className="island-hint-text">{sayHint(confirmView.actionLabel)}</div>}
              </>
            ) : voice?.phase === "error" ? (
              <>
                {voice?.heard && <div className="island-heard">{voice.heard}</div>}
                <div className="island-error-text" role="alert">{voice.speakingPart ?? voice.reply ?? statusLabel}</div>
                <div>
                  {errorButtonKind(voice) === "retry" ? (
                    <button type="button" className="island-text-action" onClick={() => onRetry?.()}>
                      {t("island.retry")}
                    </button>
                  ) : (
                    <button type="button" className="island-text-action" onClick={() => onAction?.("again")}>
                      {t("island.again")}
                    </button>
                  )}
                </div>
              </>
            ) : (
              <>
                {voice?.heard && <div className="island-heard">{voice.heard}</div>}
                {isReplyMode && voice?.reply && (
                  <AnswerText text={voice.reply} part={voice.speakingPart} paste={Boolean(voice.pasteHint)} />
                )}
                {!isReplyMode && voice?.understood && (
                  <div className="island-confirm-title">{voice.understood.text}</div>
                )}
                {!isReplyMode && !voice?.understood && voiceActive && voice?.phase !== "done" && voice?.phase !== "idle" && (
                  <div className="island-content-status">{statusLabel}</div>
                )}
                {voice?.pasteHint && (
                  <div className="island-paste-hint">{t(voice.pasteHint === "copied" ? "m34.paste_copied" : "m34.paste_check")}</div>
                )}
                {voice?.phase === "listening" && voice.followMs !== undefined && (
                  <div className="island-follow" role="timer" aria-label={t("m43.follow_wait")}>
                    <div key={`${voice.followMs}:${voice.reply ?? ""}`} className="island-follow-fill" style={{ animationDuration: `${voice.followMs}ms` }} />
                  </div>
                )}
              </>
            )}

            {recording?.active && !isWorkingMode && (
              <div className="island-rec-pill" aria-label={t("m30.rec_label")}>
                <span className="island-rec-dot" aria-hidden="true" />
                <span>{t("m30.rec_label")} {formatRecTimer(recording.elapsedSec)}</span>
                {stopRecording}
              </div>
            )}
            {showState?.recording && !isWorkingMode && (
              <div className="island-rec-pill" aria-label={t("show.recording", { time: formatRecTimer(showState.seconds), count: showState.steps })}>
                <span className="island-rec-dot" aria-hidden="true" />
                <span>{t("show.recording", { time: formatRecTimer(showState.seconds), count: showState.steps })}</span>
              </div>
            )}

            {!isWorkingMode && !isChatWhich && !isPaused && !isPartialRest && !isConfirmMode && !isChatHint && !hasChoices && visibleChips(voice?.chips, voice?.reply).length > 0 && (
              <div className="island-chips">
                {visibleChips(voice?.chips, voice?.reply).map((chip, idx) => (
                  <button
                    key={idx}
                    type="button"
                    className="island-chip"
                    onClick={() => onChipClick?.(chip.command)}
                  >
                    {renderChipIcon(chipIconKind(chip))}
                    <span>{chip.label}</span>
                  </button>
                ))}
              </div>
            )}

            {memoryProcesses && memoryProcesses.length > 0 && (
              <div className="island-mem-list">
                <div className="island-mem-title">{t("m30.mem_title")}</div>
                {memoryProcesses.map((proc) => (
                  <div key={proc.pid} className="island-mem-row">
                    <span className="island-mem-name">{proc.name}</span>
                    <span className="island-mem-mb">{t("m30.mem_mb", { mb: proc.mb })}</span>
                    <button
                      type="button"
                      className="island-mem-close"
                      onClick={() => onCloseProcess?.(proc.pid, proc.name)}
                    >
                      {t("m30.mem_close")}
                    </button>
                  </div>
                ))}
              </div>
            )}

            {hasActions && !isWorkingMode && !isConfirmMode && !isPaused && !isPartialRest && !isChatWhich && !isChatHint && !hasChoices && voice?.phase !== "error" && (
              <div className="island-actions">
                {hasMemoryButton && (
                  <button type="button" className="island-text-action" onClick={() => onAction?.("memory")}>
                    {t("m30.mem_show")}
                  </button>
                )}
                {hasCopy && (
                  <button
                    type="button"
                    className={`island-action-btn${isCopied ? " is-copied" : ""}${hoveredAction === "copy" ? " is-hovered" : ""}`}
                    data-tooltip={isCopied ? t("island.copied") : t("island.copy")}
                    aria-label={isCopied ? t("island.copied") : t("island.copy")}
                    onClick={handleCopy}
                  >
                    {isCopied ? <Check size={16} strokeWidth={1.75} aria-hidden="true" /> : <Copy size={16} strokeWidth={1.75} aria-hidden="true" />}
                  </button>
                )}
                {hasInsert && (
                  <button
                    type="button"
                    className={`island-action-btn${hoveredAction === "insert" ? " is-hovered" : ""}`}
                    data-tooltip={t("island.insert")}
                    aria-label={t("island.insert")}
                    onClick={() => onAction?.("insert")}
                  >
                    <ClipboardPaste size={16} strokeWidth={1.75} aria-hidden="true" />
                  </button>
                )}
                {hasSpeak && (
                  <button
                    type="button"
                    className={`island-action-btn${hoveredAction === "speak" ? " is-hovered" : ""}`}
                    data-tooltip={isSpeaking ? t("island.stop_speaking") : t("island.speak")}
                    aria-label={isSpeaking ? t("island.stop_speaking") : t("island.speak")}
                    onClick={() => onAction?.("speak")}
                  >
                    {isSpeaking ? <Square size={16} strokeWidth={1.75} aria-hidden="true" /> : <Volume2 size={16} strokeWidth={1.75} aria-hidden="true" />}
                  </button>
                )}

                {hasGroup1 && hasAgain && <span className="island-actions-sep" aria-hidden="true" />}

                {hasAgain && (
                  <button
                    type="button"
                    className={`island-action-btn${hoveredAction === "again" ? " is-hovered" : ""}`}
                    data-tooltip={t("island.again")}
                    aria-label={t("island.again")}
                    onClick={() => onAction?.("again")}
                  >
                    <RefreshCw
                      size={16}
                      strokeWidth={1.75}
                      className={isAgainSpinning ? "island-icon-spin" : undefined}
                      aria-hidden="true"
                    />
                  </button>
                )}

                {showLang && (
                  <div className="island-lang-wrap" ref={langRef}>
                    <button
                      type="button"
                      className={`island-action-btn island-lang-btn${hoveredAction === "lang" ? " is-hovered" : ""}`}
                      title={t("island.language")}
                      aria-label={t("island.language")}
                      aria-expanded={menuOpen}
                      onClick={() => setLangMenuOpen((v) => !v)}
                    >
                      <Languages size={16} strokeWidth={1.75} aria-hidden="true" />
                      <span className="island-lang-code">{currentLang.toUpperCase()}</span>
                      <ChevronDown size={14} strokeWidth={1.75} aria-hidden="true" />
                    </button>
                    {menuOpen && (
                      <div className="island-lang-menu" role="menu">
                        {LANGUAGES.map((code: Language) => (
                          <button
                            key={code}
                            type="button"
                            role="menuitem"
                            className={`island-lang-item${code === currentLang ? " is-current" : ""}`}
                            onClick={() => {
                              setLangMenuOpen(false);
                              onAction?.(`lang:${code}`);
                            }}
                          >
                            <span className="island-lang-item-check">
                              {code === currentLang ? <Check size={14} strokeWidth={1.75} aria-hidden="true" /> : null}
                            </span>
                            <span>{LANGUAGE_NAMES[code]}</span>
                          </button>
                        ))}
                      </div>
                    )}
                  </div>
                )}
              </div>
            )}
            {timers && timers.length > 0 && canShowInlineTimer(voice) && (
              <IslandTimers mode="inline" timers={timers} onTimerChange={onTimerChange} nowMs={timerNowMs} />
            )}
          </div>
        )}
      </div>
    </div>
  );
}
