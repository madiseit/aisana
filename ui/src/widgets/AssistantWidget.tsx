import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { t, tVoice, type AssistantItem, type FaceInfo } from "@aisana/shared";
import { useDeckEnv, type AssistantVoiceInfo } from "../deckEnv";
import { useDeckMetrics } from "../metricsContext";
import RingFace from "../ring/RingFace";
import { clamp, formatWorkCaption, RING_CONFIG, type RingState } from "../ring/ringModel";

export const ASSISTANT_REPLY_FADE_MS = 8000;

const WIDGET_PAD_PX = 12;
const WIDGET_BORDER_PX = 1;
const RING_GROWTH_HEADROOM = 1.21;
const STROKE_SLACK_PX = 6;

export interface AssistantRingGeometry {
  horizontal: boolean;
  ringDiameterPx: number;
  canvasSize: number;
}

/**
 * Computes resting ring diameter (`DESIGN.md §9.1`, no `0.96` multiplier) with vocal growth
 * headroom so peak `listen`/`speak` wave lobes stay at least `WIDGET_PAD_PX` inside the card edge.
 */
export function assistantRingLayout(outerW: number, outerH: number, horizontal: boolean): AssistantRingGeometry {
  const innerW = Math.max(32, outerW - 2 * (WIDGET_PAD_PX + WIDGET_BORDER_PX));
  const innerH = Math.max(32, outerH - 2 * (WIDGET_PAD_PX + WIDGET_BORDER_PX));
  const rawDiameter = horizontal ? outerH * 0.70 : outerW * 0.55;
  const availSide = horizontal ? Math.min(innerH, innerW * 0.58) : Math.min(innerW, innerH * 0.56);
  const maxSafeDiameter = Math.max(28, (availSide - STROKE_SLACK_PX) / RING_GROWTH_HEADROOM);
  const ringDiameterPx = Math.round(clamp(rawDiameter, 28, maxSafeDiameter));
  const canvasSize = Math.max(
    ringDiameterPx,
    Math.min(Math.floor(availSide), Math.ceil(ringDiameterPx * RING_GROWTH_HEADROOM + STROKE_SLACK_PX)),
  );
  return { horizontal, ringDiameterPx, canvasSize };
}

export interface AssistantViewState {
  ringState: RingState;
  level: number;
  progress: number;
  heardText?: string;
  mainText: string;
  isHint: boolean;
  isConfirm: boolean;
  disabled: boolean;
}

/** Pure derivation of RingFace props and widget copy from live `face`, `voice`, and `pcOff`. */
export function deriveAssistantState(input: {
  face?: FaceInfo | null;
  voice?: AssistantVoiceInfo | null;
  voiceRecording?: boolean;
  voiceLevel?: number;
  pcOff?: boolean;
  fadedReply?: boolean;
}): AssistantViewState {
  const { face, voice, voiceRecording = false, voiceLevel = 0, pcOff = false, fadedReply = false } = input;
  if (pcOff) {
    return {
      ringState: "muted",
      level: 0,
      progress: 0,
      mainText: t("assistant.pc_off"),
      isHint: false,
      isConfirm: false,
      disabled: true,
    };
  }
  if (voiceRecording) {
    return {
      ringState: "listen",
      level: voiceLevel,
      progress: 0,
      ...(voice?.heard ? { heardText: voice.heard } : {}),
      mainText: t("ring.state.listen"),
      isHint: false,
      isConfirm: false,
      disabled: false,
    };
  }
  if (face?.state === "ask" || voice?.state === "confirm" || Boolean(voice?.confirm)) {
    const confirmText = tVoice(voice?.confirm?.key, voice?.confirm?.args, voice?.confirm?.text);
    return {
      ringState: "ask",
      level: 0,
      progress: 0,
      ...(voice?.heard ? { heardText: voice.heard } : {}),
      mainText: confirmText || t("ring.state.ask"),
      isHint: false,
      isConfirm: true,
      disabled: false,
    };
  }
  const replyText = tVoice(voice?.replyKey, voice?.replyArgs, voice?.reply);
  if (face?.state === "speak" || face?.state === "happy" || (voice?.state === "done" && !fadedReply && (!face || face.state === "idle"))) {
    const ringState: RingState = face?.state === "happy" || face?.state === "speak" ? face.state : "speak";
    return {
      ringState,
      level: face?.level ?? 0,
      progress: 0,
      ...(voice?.heard ? { heardText: voice.heard } : {}),
      mainText: replyText || t(`ring.state.${ringState}`),
      isHint: false,
      isConfirm: false,
      disabled: false,
    };
  }
  if (face?.state === "think" || voice?.state === "loading" || voice?.state === "recognizing" || voice?.state === "thinking") {
    return {
      ringState: "think",
      level: 0,
      progress: 0,
      ...(voice?.heard ? { heardText: voice.heard } : {}),
      mainText: t("ring.state.think"),
      isHint: false,
      isConfirm: false,
      disabled: false,
    };
  }
  if (face?.state === "listen" || voice?.state === "listening") {
    return {
      ringState: "listen",
      level: Math.max(voiceLevel, face?.level ?? 0),
      progress: 0,
      ...(voice?.heard ? { heardText: voice.heard } : {}),
      mainText: t("ring.state.listen"),
      isHint: false,
      isConfirm: false,
      disabled: false,
    };
  }
  if (face?.state === "error" || (voice?.state === "error" && !fadedReply)) {
    return {
      ringState: "error",
      level: 0,
      progress: 0,
      ...(voice?.heard ? { heardText: voice.heard } : {}),
      mainText: replyText || t("ring.state.error"),
      isHint: false,
      isConfirm: false,
      disabled: false,
    };
  }
  if (face?.state === "work") {
    return {
      ringState: "work",
      level: 0,
      progress: face.progress ?? 0,
      ...(voice?.heard ? { heardText: voice.heard } : {}),
      mainText: formatWorkCaption(t("ring.state.work"), face.progress),
      isHint: false,
      isConfirm: false,
      disabled: false,
    };
  }
  if (face?.state === "muted" || face?.state === "sleep") {
    return {
      ringState: face.state,
      level: 0,
      progress: 0,
      mainText: t(`ring.state.${face.state}`),
      isHint: false,
      isConfirm: false,
      disabled: false,
    };
  }
  return {
    ringState: "idle",
    level: 0,
    progress: 0,
    mainText: t("assistant.idle_hint"),
    isHint: true,
    isConfirm: false,
    disabled: false,
  };
}

/**
 * In-grid Ring assistant widget (`DESIGN.md §9.1`):
 * - 3x2 / 4x2 horizontal (ring left, text right), 2x3 / 2x4 vertical (ring top, text bottom).
 * - Tap starts/stops voice recording; confirm displays 44px Yes/No buttons (compact 2-line rule in 2x3).
 */
export default function AssistantWidget({ item }: { item: AssistantItem }) {
  const {
    online,
    preview,
    vars,
    face,
    voice,
    voiceReady,
    voiceRecording,
    voiceLevel,
    assistantEnabled = true,
    faceGlow,
    freezeAtSec,
    onVoiceTap,
    onVoiceConfirm,
  } = useDeckEnv();
  const { side, cellW, cellH, gap } = useDeckMetrics();
  const rootRef = useRef<HTMLDivElement>(null);

  const cw = cellW ?? side;
  const ch = cellH ?? side;
  const estimatedW = Math.max(120, Math.round(item.w * cw + Math.max(0, item.w - 1) * gap));
  const estimatedH = Math.max(120, Math.round(item.h * ch + Math.max(0, item.h - 1) * gap));
  const [box, setBox] = useState<{ w: number; h: number }>({ w: estimatedW, h: estimatedH });

  useLayoutEffect(() => {
    const host = rootRef.current?.closest<HTMLElement>(".tile.panel") ?? rootRef.current;
    if (!host) return;
    const measure = () => {
      const rect = host.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        setBox({ w: rect.width, h: rect.height });
      } else {
        setBox({ w: estimatedW, h: estimatedH });
      }
    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(measure);
    ro.observe(host);
    return () => ro.disconnect();
  }, [estimatedW, estimatedH]);

  const replyMarker = voice ? `${voice.state}:${voice.id ?? ""}:${voice.replyKey ?? ""}:${voice.reply ?? ""}` : "";
  const isSettledDone = voice?.state === "done" && face?.state !== "speak";
  const [fadedReply, setFadedReply] = useState(false);

  useEffect(() => {
    setFadedReply(false);
    if (!isSettledDone || typeof window === "undefined") return;
    const timer = window.setTimeout(() => setFadedReply(true), ASSISTANT_REPLY_FADE_MS);
    return () => window.clearTimeout(timer);
  }, [isSettledDone, replyMarker]);

  const pcOff = voiceReady === false || (voiceReady === undefined && online && !preview && vars["voice.ready"] !== true);
  const view = deriveAssistantState({
    face,
    voice,
    voiceRecording,
    voiceLevel,
    pcOff,
    fadedReply,
  });

  const horizontal = item.w > item.h;
  const geom = assistantRingLayout(box.w || estimatedW, box.h || estimatedH, horizontal);
  const compactConfirm = item.w === 2 && item.h === 3;
  const showHeard = Boolean(view.heardText) && !(view.isConfirm && compactConfirm);

  const handleActivate = () => {
    if (view.disabled) return;
    onVoiceTap?.();
  };

  return (
    <div
      ref={rootRef}
      className={`assistant-widget ${horizontal ? "layout-row" : "layout-col"}${view.disabled ? " is-disabled" : ""}${!assistantEnabled && preview ? " is-off-preview" : ""}`}
      role="button"
      tabIndex={view.disabled ? -1 : 0}
      aria-disabled={view.disabled ? "true" : undefined}
      aria-label={t("widget_name.assistant")}
      data-assistant-state={view.ringState}
      data-ring-diameter={geom.ringDiameterPx}
      onClick={handleActivate}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          handleActivate();
        }
      }}
    >
      <div
        className="aw-ring-slot"
        style={{ width: geom.ringDiameterPx, height: geom.ringDiameterPx }}
      >
        <RingFace
          state={view.ringState}
          variant="widget"
          size={geom.canvasSize}
          ringDiameterPx={geom.ringDiameterPx}
          level={view.level}
          progress={view.progress}
          glow={faceGlow ?? RING_CONFIG.glow}
          preserveFullGlow
          freezeAtSec={freezeAtSec}
          interactive={false}
        />
      </div>
      <div className="aw-text-col">
        {!assistantEnabled && preview && (
          <span className="aw-off-badge">{t("assistant.disabled_on_panel")}</span>
        )}
        {showHeard && (
          <div className="aw-heard" title={view.heardText}>
            {view.heardText}
          </div>
        )}
        <div className={`aw-main${view.isHint ? " is-hint" : ""}${view.isConfirm && compactConfirm ? " is-two-lines" : ""}`}>
          {view.mainText}
        </div>
        {view.isConfirm && (
          <div className="aw-actions">
            <button
              type="button"
              className="aw-btn-yes"
              onPointerDown={(e) => e.stopPropagation()}
              onClick={(e) => {
                e.stopPropagation();
                onVoiceConfirm?.(true);
              }}
            >
              {t("voice.yes")}
            </button>
            <button
              type="button"
              className="aw-btn-no"
              onPointerDown={(e) => e.stopPropagation()}
              onClick={(e) => {
                e.stopPropagation();
                onVoiceConfirm?.(false);
              }}
            >
              {t("voice.no")}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
