import { t, type FaceInfo } from "@aisana/shared";
import type { OrbState } from "./islandTypes";
import RingFace from "../ring/RingFace";
import type { RingState } from "../ring/ringModel";
import "./island.css";

function toRingState(state: OrbState, hasError: boolean): RingState {
  if (hasError) return "error";
  switch (state) {
    case "listening":
      return "listen";
    case "thinking":
    case "connecting":
      return "think";
    case "speaking":
      return "speak";
    default:
      return "idle";
  }
}

export interface DictationOrbProps {
  state?: OrbState;
  level?: number;
  /** M48 (T48.4): live `face` state from PC (`face` event / `face_get`). */
  face?: FaceInfo | null;
  colorFrom?: string;
  colorTo?: string;
  theme?: "light" | "dark";
  /** Caret/cursor screen coordinates; renders +8 px right and +8 px below. */
  x?: number;
  y?: number;
  /** Short error bubble shown when there is no active input target (T29.4). */
  error?: string | null;
  /** T62.5: the pair of languages of a translated dictation, `RU -> EN`. */
  label?: string | null;
}

/**
 * Compact 24 px dictation orb shown near the active text caret, with an optional error bubble (TASKS.md §T29.4, §T29.10b).
 */
export default function DictationOrb({
  state = "listening",
  level = 0.5,
  face = null,
  colorFrom: _colorFrom = "#22d3ee",
  colorTo: _colorTo = "#d946ef",
  theme = "dark",
  x,
  y,
  error,
  label,
}: DictationOrbProps) {
  const posStyle = x !== undefined && y !== undefined ? { left: x + 8, top: y + 8 } : undefined;
  const ringState = error ? "error" : (face?.state ?? toRingState(state, false));
  const ringLevel = face ? (face.state === "listen" || face.state === "speak" ? (face.level ?? level) : 0) : level;
  return (
    <div className="island-host" data-island-theme={theme}>
      <div
        className={`island-dictation-wrap${posStyle ? " is-positioned" : ""}`}
        style={posStyle}
        role="status"
        aria-label={t("orb.aria")}
      >
        <div className={`island-orb-wrap dictation${error || ringState === "error" ? " is-error" : ""}`}>
          <RingFace
            state={ringState}
            variant="mini"
            theme={theme}
            size={24}
            maxFps={24}
            progress={face?.progress ?? 0}
            level={ringLevel}
            staticFrame={Boolean(error) || ringState === "muted"}
          />
        </div>
        {!error && label && <div className="island-dictation-label">{label}</div>}
        {error && (
          <div className="island-dictation-bubble" role="alert">
            {error}
          </div>
        )}
      </div>
    </div>
  );
}
