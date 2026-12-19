import { useRef } from "react";
import { X, Square } from "lucide-react";
import { t, tVoice, type FaceInfo } from "@aisana/shared";
import { formatWorkCaption, RingFace, type RingState } from "@aisana/ui";
import { confirmVoice, type VoiceInfo } from "./api";

export interface DerivedPhoneVoice {
  ringState: RingState;
  progress?: number;
  level?: number;
  caption: string;
  heard?: string;
  isListening: boolean;
  isConfirm: boolean;
}

function captionForFace(face: FaceInfo, voice: VoiceInfo | null): string {
  switch (face.state) {
    case "listen":
      return voice?.heard || t("ring.state.listen");
    case "think":
      return t("ring.state.think");
    case "speak":
      return tVoice(voice?.replyKey, voice?.replyArgs, voice?.reply, voice?.lang) || t("ring.state.speak");
    case "ask":
      return tVoice(voice?.confirm?.key, voice?.confirm?.args, voice?.confirm?.text, voice?.lang) || t("ring.state.ask");
    case "error":
      return tVoice(voice?.replyKey, voice?.replyArgs, voice?.reply, voice?.lang) || t("ring.state.error");
    case "happy":
      return tVoice(voice?.replyKey, voice?.replyArgs, voice?.reply, voice?.lang) || t("ring.state.happy");
    case "work":
      return formatWorkCaption(t("ring.state.work"), face.progress);
    case "muted":
      return t("ring.state.muted");
    case "sleep":
      return t("ring.state.sleep");
    case "idle":
    default:
      return t("ring.idle_hint");
  }
}

/**
 * Maps live M48 `FaceInfo` (preferred, with `recording` immediate override and legacy `VoiceInfo` fallback)
 * into `RingFace` props and localized caption (`PROTOCOL.md §M48`).
 */
export function ringStateFromVoice(
  voice: VoiceInfo | null,
  opts: { recording: boolean; night?: boolean; face?: FaceInfo | null; localLevel?: number },
): DerivedPhoneVoice {
  if (opts.recording) {
    return {
      ringState: "listen",
      level: opts.localLevel,
      caption: voice?.heard || t("ring.state.listen"),
      isListening: true,
      isConfirm: false,
    };
  }
  if (opts.face) {
    const face = opts.face;
    return {
      ringState: face.state,
      progress: face.progress,
      level:
        face.state === "listen" || face.state === "speak"
          ? Math.max(opts.localLevel ?? 0, face.level ?? 0)
          : face.level,
      caption: captionForFace(face, voice),
      heard: voice?.heard,
      isListening: face.state === "listen" && Boolean(voice?.state === "listening"),
      isConfirm: face.state === "ask" || Boolean(voice?.state === "confirm" || voice?.confirm),
    };
  }
  if (voice?.state === "listening") {
    return {
      ringState: "listen",
      level: opts.localLevel,
      caption: voice?.heard || t("ring.state.listen"),
      isListening: true,
      isConfirm: false,
    };
  }
  if (voice?.state === "loading" || voice?.state === "recognizing" || voice?.state === "thinking") {
    return {
      ringState: "think",
      caption: t("ring.state.think"),
      heard: voice.heard,
      isListening: false,
      isConfirm: false,
    };
  }
  if (voice?.state === "confirm" || voice?.confirm) {
    const confirmText = tVoice(voice?.confirm?.key, voice?.confirm?.args, voice?.confirm?.text, voice?.lang);
    return {
      ringState: "ask",
      caption: confirmText || t("ring.state.ask"),
      heard: voice?.heard,
      isListening: false,
      isConfirm: true,
    };
  }
  if (voice?.state === "error") {
    const errText = tVoice(voice.replyKey, voice.replyArgs, voice.reply, voice.lang);
    return {
      ringState: "error",
      caption: errText || t("ring.state.error"),
      heard: voice.heard,
      isListening: false,
      isConfirm: false,
    };
  }
  if (voice?.state === "done") {
    const reply = tVoice(voice.replyKey, voice.replyArgs, voice.reply, voice.lang);
    return {
      ringState: "happy",
      caption: reply || t("ring.state.happy"),
      heard: voice.heard,
      isListening: false,
      isConfirm: false,
    };
  }
  if (opts.night) {
    return {
      ringState: "sleep",
      caption: t("ring.state.sleep"),
      isListening: false,
      isConfirm: false,
    };
  }
  return {
    ringState: "idle",
    caption: t("ring.idle_hint"),
    isListening: false,
    isConfirm: false,
  };
}

export interface VoiceScreenProps {
  voice: VoiceInfo | null;
  face?: FaceInfo | null;
  theme?: "dark" | "light";
  recording: boolean;
  level: number;
  glow?: number;
  onStop: () => void;
  onClose: () => void;
  /** PROTOCOL.md §M48: tapping the face triggers the same action as pressing the voice button (`voice_start`). */
  onTapFace?: () => void;
}

/**
 * Full-screen phone voice assistant screen displaying "Кольцо" with touch reactions
 * (finger tracking, ring arc shudder, tap to talk) and localized bottom captions.
 */
export default function VoiceScreen({ voice, face = null, theme = "dark", recording, level, glow, onStop, onClose, onTapFace }: VoiceScreenProps) {
  const { ringState, progress, level: faceLevel, caption, heard, isListening, isConfirm } = ringStateFromVoice(voice, {
    recording,
    face,
    localLevel: level,
  });
  const downPos = useRef<{ x: number; y: number } | null>(null);

  return (
    <div
      className={`voice-screen${isListening || isConfirm ? " has-actions" : ""}${heard ? " has-heard" : ""}`}
      data-voice-theme={theme}
      role="dialog"
      aria-label={t("ring.aria")}
      onPointerDown={(e) => {
        downPos.current = { x: e.clientX, y: e.clientY };
      }}
      onPointerUp={(e) => {
        const start = downPos.current;
        downPos.current = null;
        if (!start || !onTapFace || isConfirm) return;
        const moved = Math.hypot(e.clientX - start.x, e.clientY - start.y);
        if (moved < 10) onTapFace();
      }}
    >
      <button
        type="button"
        className="voice-screen-close"
        aria-label={t("ring.phone.close")}
        onPointerDown={(e) => e.stopPropagation()}
        onPointerUp={(e) => e.stopPropagation()}
        onClick={(e) => {
          e.stopPropagation();
          onClose();
        }}
      >
        <X size={20} strokeWidth={2} aria-hidden="true" />
      </button>

      {heard && <div className="voice-screen-heard">{heard}</div>}

      <RingFace
        state={ringState}
        variant="phone"
        theme={theme}
        progress={progress}
        // The face of the PC carries the level of the microphone of the PC: silence while this phone records.
        level={Math.max(faceLevel ?? 0, level)}
        glow={glow}
        caption={caption}
        interactive
      />

      {(isListening || isConfirm) && (
        <div
          className="voice-screen-actions"
          onPointerDown={(e) => e.stopPropagation()}
          onPointerUp={(e) => e.stopPropagation()}
        >
          {isListening && (
            <button
              type="button"
              className="pill-btn secondary voice-screen-stop"
              onClick={onStop}
            >
              <Square size={14} fill="currentColor" aria-hidden="true" />
              <span>{t("ring.phone.tap_stop")}</span>
            </button>
          )}
          {isConfirm && (
            <>
              <button type="button" className="pill-btn primary" onClick={() => confirmVoice(true)}>
                {t("voice.yes")}
              </button>
              <button type="button" className="pill-btn secondary" onClick={() => confirmVoice(false)}>
                {t("voice.no")}
              </button>
            </>
          )}
        </div>
      )}
    </div>
  );
}
