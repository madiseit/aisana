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
  Mic,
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
  X,
} from "lucide-react";
import { LANGUAGE_NAMES, LANGUAGES, locale, t, type FaceInfo, type Language, type ShowState } from "@decka/shared";
import { formatTime } from "../widgets/mediaPos";
import { compactVoiceText, ringStateFromIsland, songView, type IslandContextChip, type IslandEvent, type IslandMediaKind, type IslandVoicePhase } from "./islandTypes";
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
  /** "Retry" of the "Heard nothing" error: the PC starts listening again. */
  onRetry?: () => void;
  onChipClick?: (command: string) => void;
  onMediaControl?: (action: IslandMediaKind) => void;
  onSeek?: (positionSec: number) => void;
  onLyricsMode?: (mode: "off" | "auto" | "always") => void;
  onStopSlow?: () => void;
  /** The "Yes" / "No" of a question (`voice.phase === "confirm"`). */
  onConfirm?: (confirmId: string, yes: boolean) => void;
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
const FLIP_MS = 320;
const COPY_FEEDBACK_MS = 1200;
const ORB_SOLO_SIZE = 140;
/**
 * The button of the error card: "Another variant" only when there is an answer to redo (the PC offers `again`);
 * otherwise ("Heard nothing", "Could not recognise" and the like) "Retry" listens again.
 */
export function errorButtonKind(voice: { actions?: string[] | null } | null | undefined): "again" | "retry" {
  return voice?.actions?.includes("again") ? "again" : "retry";
}
// DESIGN §10.7: the ring next to the island's cards is 44 px.
const ORB_CONTENT_SIZE = 44;
// Fallback distance from the solo orb centre to the content orb centre (panel padding 17, solo 260 wide, top 22).
const FLIP_DX = 130 - 17 - ORB_CONTENT_SIZE / 2;
const FLIP_DY = 22 + ORB_SOLO_SIZE / 2 - 17 - ORB_CONTENT_SIZE / 2;

export function hasVoiceContent(event: IslandEvent): boolean {
  const v = event.voice;
  if (!v) return false;
  return Boolean(v.heard || v.reply || v.slow || v.download || v.confirm || v.phase === "confirm");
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
  onChipClick,
  onMediaControl,
  onSeek,
  onLyricsMode,
  onStopSlow,
  onConfirm,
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

  const confirmId = voice?.phase === "confirm" ? voice.confirmId : undefined;
  // T29.6: the button that is about to be made: its icon, caption and page.
  const draft = voice?.confirm?.args;
  const rawHasContent = mode === "expanded" && hasVoiceContent(event);
  const [stickyContent, setStickyContent] = useState(rawHasContent);
  const [maxWidthRank, setMaxWidthRank] = useState<0 | 1 | 2>(0);
  const prevModeRef = useRef(mode);
  const prevPhaseRef = useRef<IslandVoicePhase | undefined>(voice?.phase);

  // Stay in content layout until leaving expanded OR starting a new voice request (listening/loading with no text).
  if (mode !== "expanded") {
    if (stickyContent) setStickyContent(false);
    if (maxWidthRank !== 0) setMaxWidthRank(0);
  } else if (rawHasContent) {
    if (!stickyContent) setStickyContent(true);
  } else if (
    stickyContent &&
    (voice?.phase === "listening" || voice?.phase === "loading") &&
    prevPhaseRef.current !== "listening" &&
    prevPhaseRef.current !== "loading"
  ) {
    setStickyContent(false);
  }

  const previewRatio = typeof transitionPreview === "number" ? transitionPreview : -1;
  const gtZero = previewRatio > 0;
  const ltOne = previewRatio < 1;
  const isPreviewMid = mode === "expanded" && gtZero && ltOne;
  const isContent = mode === "expanded" && (rawHasContent || Boolean(memoryProcesses && memoryProcesses.length > 0) || stickyContent || isPreviewMid);

  const panelRef = useRef<HTMLDivElement>(null);
  const orbSlotRef = useRef<HTMLDivElement>(null);
  const orbWrapRef = useRef<HTMLDivElement>(null);
  const prevIsContentRef = useRef(isContent);
  const prevSoloOrbRectRef = useRef<DOMRect | null>(null);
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

  // Measure solo orb geometry and run 320 ms FLIP transition when switching solo -> content.
  useLayoutEffect(() => {
    if (mode !== "expanded" || isPreviewMid) {
      prevIsContentRef.current = isContent;
      if (flipping) setFlipping(false);
      if (animateContent) setAnimateContent(false);
      return;
    }

    const panelEl = panelRef.current;
    const slotEl = orbSlotRef.current;
    const wrapEl = orbWrapRef.current;

    if (!isContent) {
      if (wrapEl) prevSoloOrbRectRef.current = wrapEl.getBoundingClientRect();
      prevIsContentRef.current = false;
      if (flipping) setFlipping(false);
      if (animateContent) setAnimateContent(false);
      return;
    }

    const justEnteredContent = !prevIsContentRef.current;
    prevIsContentRef.current = true;
    if (!justEnteredContent || !panelEl || !slotEl || !wrapEl) return;

    if (prefersReducedMotion()) {
      panelEl.style.width = "";
      panelEl.style.height = "";
      panelEl.style.transition = "";
      wrapEl.style.transform = "";
      wrapEl.style.transition = "";
      setFlipping(false);
      setAnimateContent(false);
      return;
    }

    if (flipTimerRef.current !== null) {
      window.clearTimeout(flipTimerRef.current);
      flipTimerRef.current = null;
    }

    const targetHeight = Math.min(360, Math.max(112, panelEl.scrollHeight || 180));
    const slotRect = slotEl.getBoundingClientRect();
    const firstRect = prevSoloOrbRectRef.current;

    let dx = FLIP_DX;
    let dy = FLIP_DY;
    if (firstRect && firstRect.width > 0 && slotRect.width > 0) {
      dx = firstRect.left + firstRect.width / 2 - (slotRect.left + slotRect.width / 2);
      dy = firstRect.top + firstRect.height / 2 - (slotRect.top + slotRect.height / 2);
    }

    setFlipping(true);
    setAnimateContent(true);

    panelEl.style.transition = "none";
    panelEl.style.width = "260px";
    panelEl.style.height = "230px";

    wrapEl.style.transition = "none";
    wrapEl.style.transform = `translate(${dx}px, ${dy}px) scale(1)`;

    void panelEl.offsetWidth;

    const easing = `cubic-bezier(0.2, 0.8, 0.2, 1)`;
    panelEl.style.transition = `width ${FLIP_MS}ms ${easing}, height ${FLIP_MS}ms ${easing}, opacity 150ms ease`;
    panelEl.style.width = "520px";
    panelEl.style.height = `${targetHeight}px`;

    wrapEl.style.transition = `transform ${FLIP_MS}ms ${easing}`;
    wrapEl.style.transform = `translate(0px, 0px) scale(${ORB_CONTENT_SIZE / ORB_SOLO_SIZE})`;

    flipTimerRef.current = window.setTimeout(() => {
      flipTimerRef.current = null;
      if (panelRef.current) {
        panelRef.current.style.transition = "";
        panelRef.current.style.width = "";
        panelRef.current.style.height = "";
      }
      if (orbWrapRef.current) {
        orbWrapRef.current.style.transition = "";
        orbWrapRef.current.style.transform = "";
      }
      setFlipping(false);
    }, FLIP_MS);
  }, [mode, isContent, isPreviewMid]);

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

  // mode === "expanded": Solo (260x230, 140px orb) vs Content (520px, 72px orb left + right column).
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
  // T30.2: the button of the memory note.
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

  const isListeningCapsule = !isContent && !flipping && !isPreviewMid && voice?.phase === "listening";
  const orbCanvasSize = isListeningCapsule ? 48 : !isContent || flipping || isPreviewMid ? ORB_SOLO_SIZE : ORB_CONTENT_SIZE;
  const orbRingDiameter = Math.round(orbCanvasSize * 0.86);
  const orbGlowCanvasSize = orbCanvasSize === ORB_SOLO_SIZE ? 240 : orbCanvasSize === 48 ? 90 : 84;
  const currentWidthRank: 0 | 1 | 2 = isContent ? 2 : isListeningCapsule ? 1 : 0;
  if (mode === "expanded" && !isPreviewMid && currentWidthRank > maxWidthRank) {
    setMaxWidthRank(currentWidthRank);
  }
  const effectiveWidthRank: 0 | 1 | 2 =
    mode === "expanded" && !isPreviewMid ? (Math.max(maxWidthRank, currentWidthRank) as 0 | 1 | 2) : 0;
  const widthLockClass =
    effectiveWidthRank === 2 ? " is-w-560" : effectiveWidthRank === 1 ? " is-w-420" : "";

  const easeOutCurve = (p: number) => 1 - Math.pow(1 - Math.max(0, Math.min(1, p)), 3);
  const previewT = isPreviewMid ? previewRatio : 0;
  const previewEase = easeOutCurve(previewT);
  const contentT = Math.max(0, Math.min(1, (previewT * FLIP_MS - 120) / 160));
  const previewPanelStyle = isPreviewMid
    ? {
        width: `${Math.round(260 + (520 - 260) * previewEase)}px`,
        height: `${Math.round(230 + (186 - 230) * previewEase)}px`,
      }
    : undefined;
  const previewOrbWrapStyle = isPreviewMid
    ? {
        transform: `translate(${(FLIP_DX * (1 - previewEase)).toFixed(1)}px, ${(FLIP_DY * (1 - previewEase)).toFixed(1)}px) scale(${(1 + (ORB_CONTENT_SIZE / ORB_SOLO_SIZE - 1) * previewEase).toFixed(4)})`,
      }
    : undefined;
  const previewContentStyle = isPreviewMid
    ? {
        opacity: contentT,
        transform: `translateX(${(8 * (1 - contentT)).toFixed(1)}px)`,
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

  return (
    <div className="island-host" data-island-theme={theme} data-style={windowStyle}>
      <div
        ref={panelRef}
        className={`island-panel island-expanded ${isContent ? "is-content" : "is-solo"}${isListeningCapsule ? " is-capsule" : ""}${widthLockClass}${flipping || isPreviewMid ? " is-transitioning" : ""}${hovered ? " is-hovered" : ""}`}
        style={previewPanelStyle ?? (showState?.recording && isListeningCapsule ? { width: 460 } : undefined)}
        role="dialog"
        aria-label={t("orb.aria")}
      >
        <div
          ref={orbSlotRef}
          className={`island-orb-slot ${isContent ? "is-content" : "is-solo"}${isListeningCapsule ? " is-capsule" : ""}`}
        >
          <div
            ref={orbWrapRef}
            className={`island-orb-wrap expanded${isError ? " is-error" : ""}`}
            style={previewOrbWrapStyle}
          >
            <RingFace
              state={ringState}
              variant="widget"
              theme={theme}
              size={orbGlowCanvasSize}
              ringDiameterPx={orbRingDiameter}
              progress={ringProgress}
              level={ringLevel}
              levelSource={ringLevelSource}
              maxFps={ORB_FPS}
            />
          </div>
        </div>

        {!isContent ? (
          isListeningCapsule ? (
            <>
              <div className="island-capsule-copy">
                {showState?.recording ? (
                  (() => {
                    const showTime = formatRecTimer(showState.seconds);
                    const full = t("show.recording", { time: showTime, count: showState.steps });
                    const label = full.length > 23 ? `${showTime} · ${showState.steps}` : full;
                    return (
                      <div
                        className="island-capsule-title"
                        style={{ display: "flex", alignItems: "center", gap: 7, whiteSpace: "nowrap", fontSize: 14.5 }}
                      >
                        <span className="island-rec-dot" aria-hidden="true" />
                        <span>{label}</span>
                      </div>
                    );
                  })()
                ) : (
                  <>
                    <div className="island-capsule-title">{statusLabel}</div>
                    <div className="island-capsule-lang">{LANGUAGE_NAMES[currentLang as Language] ?? currentLang}</div>
                  </>
                )}
              </div>
              {recording?.active && (
                <div className="island-rec-pill is-solo" aria-label={t("m30.rec_label")}>
                  <span className="island-rec-dot" aria-hidden="true" />
                  <span>{formatRecTimer(recording.elapsedSec)}</span>
                  {stopRecording}
                </div>
              )}
              <div className="island-capsule-wave" aria-hidden="true">
                {[6, 12, 20, 28, 18, 24, 10, 16, 26, 14, 8, 20, 12, 6].map((h, i) => (
                  <span key={i} style={{ height: `${Math.max(4, Math.round(h * (0.55 + (ringLevel ?? 0.35) * 0.65)))}px` }} />
                ))}
              </div>
            </>
          ) : (
            <>
              <div className="island-solo-status">{statusLabel}</div>
              {recording?.active && (
                <div className="island-rec-pill is-solo" aria-label={t("m30.rec_label")}>
                  <span className="island-rec-dot" aria-hidden="true" />
                  <span>{formatRecTimer(recording.elapsedSec)}</span>
                  {stopRecording}
                </div>
              )}
              {showState?.recording && (
                <div className="island-rec-pill is-solo" aria-label={t("show.recording", { time: formatRecTimer(showState.seconds), count: showState.steps })}>
                  <span className="island-rec-dot" aria-hidden="true" />
                  <span>{t("show.recording", { time: formatRecTimer(showState.seconds), count: showState.steps })}</span>
                </div>
              )}
            </>
          )
        ) : (
          <div
            className={`island-content-col${animateContent ? " is-entering" : ""}`}
            style={previewContentStyle}
          >
            {slow ? (
              <div className="island-slow island-slow-expanded">
                <div className="island-slow-row">
                  <span>{slowOverdue ? t("island.slow_almost") : t("island.slow_eta", { s: Math.max(1, Math.round(slow.etaSec)) })}</span>
                  {onStopSlow && (
                    <button type="button" className="island-stop-btn" onClick={onStopSlow}>
                      {t("island.stop")}
                    </button>
                  )}
                </div>
                <div className="island-slow-track">
                  <div className="island-slow-fill" style={{ width: `${Math.max(10, slowPct)}%` }} />
                </div>
              </div>
            ) : (
              voiceActive &&
              !voice?.reply &&
              !voice?.executing &&
              voice?.phase !== "done" &&
              voice?.phase !== "idle" && <div className="island-content-status">{statusLabel}</div>
            )}

            {voice?.heard && (
              <div className="island-heard">
                <Mic size={12} strokeWidth={1.75} className="island-heard-mic" aria-hidden="true" />
                {/* T28.3: a command shows its stages, "Heard" -> "Understood" -> "Doing it". */}
                <span className="island-heard-text">{voice.understood ? t("voice.stage.heard", { text: voice.heard }) : voice.heard}</span>
              </div>
            )}

            {voice?.understood && <div className="island-understood">{t("voice.stage.understood", { what: voice.understood.text })}</div>}
            {voice?.executing && <div className="island-content-status island-doing">{t("voice.stage.doing")}</div>}

            {voice?.phase === "error" ? (
              <div className="island-error-card" role="alert">
                <div className="island-error-text">{voice.speakingPart ?? voice.reply ?? statusLabel}</div>
                <div>
                  {errorButtonKind(voice) === "retry" ? (
                    // Nothing was heard: listen again instead of asking for another variant of nothing.
                    <button type="button" className="island-text-action" onClick={() => onRetry?.()}>
                      {t("island.retry")}
                    </button>
                  ) : (
                    <button
                      type="button"
                      className="island-text-action"
                      onClick={() => onAction?.("again")}
                    >
                      {t("island.again")}
                    </button>
                  )}
                </div>
              </div>
            ) : (
              <>
                {voice?.reply && <AnswerText text={voice.reply} part={voice.speakingPart} paste={Boolean(voice.pasteHint)} />}
                {voice?.pasteHint && <div className="island-paste-hint">{t(voice.pasteHint === "copied" ? "m34.paste_copied" : "m34.paste_check")}</div>}
                {!voice?.reply && voice?.confirm?.text && (
                  <div className="island-card">
                    <div className="island-reply">{voice.confirm.text}</div>
                  </div>
                )}
              </>
            )}

            {voice?.phase === "listening" && voice.followMs !== undefined && (
              <div className="island-follow" role="timer" aria-label={t("m43.follow_wait")}>
                <div key={`${voice.followMs}:${voice.reply ?? ""}`} className="island-follow-fill" style={{ animationDuration: `${voice.followMs}ms` }} />
              </div>
            )}

            {voice?.download && (
              <div className="island-slow island-slow-expanded">
                <div className="island-slow-row">
                  <span>{t("m29.screen_pack_downloading", { pct: Math.round(voice.download.pct) })}</span>
                </div>
                <div className="island-slow-track">
                  <div className="island-slow-fill" style={{ width: `${Math.max(2, Math.min(100, voice.download.pct))}%` }} />
                </div>
              </div>
            )}

            {confirmId && draft?.icon && (
              <div className="island-draft">
                <span className="island-draft-key">
                  <Icon icon={draft.icon} size={20} />
                  <span className="island-draft-label">{draft.label}</span>
                </span>
                <span className="island-draft-page">{draft.page}</span>
              </div>
            )}

            {recording?.active && (
              <div className="island-rec-pill" style={{ marginBottom: 6 }} aria-label={t("m30.rec_label")}>
                <span className="island-rec-dot" aria-hidden="true" />
                <span>{t("m30.rec_label")} {formatRecTimer(recording.elapsedSec)}</span>
                {stopRecording}
              </div>
            )}
            {showState?.recording && (
              <div className="island-rec-pill" style={{ marginBottom: 6 }} aria-label={t("show.recording", { time: formatRecTimer(showState.seconds), count: showState.steps })}>
                <span className="island-rec-dot" aria-hidden="true" />
                <span>{t("show.recording", { time: formatRecTimer(showState.seconds), count: showState.steps })}</span>
              </div>
            )}

            {/* T29.2: inside the panel - a click outside it passes through the window. */}
            {(voice?.phase === "confirm" || Boolean(voice?.confirm)) && (
              <div className="island-confirm-row">
                <button type="button" className="island-confirm-btn is-yes" onClick={() => onConfirm?.(voice?.confirmId ?? "", true)}>
                  <Check size={14} strokeWidth={1.75} aria-hidden="true" />
                  <span>{t("island.yes")}</span>
                </button>
                <button type="button" className="island-confirm-btn is-no" onClick={() => onConfirm?.(voice?.confirmId ?? "", false)}>
                  <X size={14} strokeWidth={1.75} aria-hidden="true" />
                  <span>{t("island.no")}</span>
                </button>
              </div>
            )}
            {visibleChips(voice?.chips, voice?.reply).length > 0 && (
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

            {hasActions && (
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
                    {isCopied ? <Check size={18} strokeWidth={1.75} aria-hidden="true" /> : <Copy size={18} strokeWidth={1.75} aria-hidden="true" />}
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
                    <ClipboardPaste size={18} strokeWidth={1.75} aria-hidden="true" />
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
                    {isSpeaking ? <Square size={18} strokeWidth={1.75} aria-hidden="true" /> : <Volume2 size={18} strokeWidth={1.75} aria-hidden="true" />}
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
                      size={18}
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
                      <Languages size={18} strokeWidth={1.75} aria-hidden="true" />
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
          </div>
        )}
      </div>
    </div>
  );
}
