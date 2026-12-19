// The event types are shared with the agent (`shared/src/island.ts`, T26.4); only the mapping to the face lives here.
import type { IslandEvent, OrbState } from "@aisana/shared";
import type { RingState } from "../ring/ringModel";

export type {
  IslandMode,
  OrbState,
  IslandVoicePhase,
  IslandActionKind,
  IslandSlowProgress,
  IslandContextChip,
  IslandVoiceState,
  IslandLyricsState,
  IslandMediaKind,
  IslandEvent,
} from "@aisana/shared";
/** What the compact island shows for a song, derived from the shared event (no second protocol): see `IslandEvent`. */
export interface SongView {
  playing: boolean;
  prev?: string;
  current?: string;
  next?: string;
  musicLevel?: number;
  muted: boolean;
  title?: string;
  artist?: string;
  art?: string;
  durationSec?: number | null;
  positionSec?: number | null;
  positionAt?: number;
  canSeek?: boolean;
  /** Seconds until the first line; `null` when the time is unknown. */
  nextInSec?: number | null;
  lyricsPending?: boolean;
}

/** The song of an event: `null` when no track is known and no lyrics are shown. */
export function songView(event: IslandEvent): SongView | null {
  const { lyrics, track } = event;
  if (!lyrics && !track && !event.playing) return null;
  const ms = lyrics?.firstLineInMs;
  return {
    playing: Boolean(event.playing ?? lyrics?.playing),
    prev: lyrics?.prev ?? undefined,
    current: lyrics?.current,
    next: lyrics?.next,
    musicLevel: event.musicLevel,
    muted: Boolean(event.muted),
    title: track?.title,
    artist: track?.artist,
    art: track?.art,
    durationSec: track?.durationSec,
    positionSec: track?.positionSec,
    positionAt: track?.positionAt,
    canSeek: track?.canSeek,
    nextInSec: typeof ms === "number" ? ms / 1000 : undefined,
    lyricsPending: lyrics?.status === "loading",
  };
}

/** The words of the compact island when it shows no lyrics: what was heard or answered; "Listening..." only while the microphone records. */
export function compactVoiceText(voice: IslandEvent["voice"], listeningLabel: string): string {
  if (!voice) return "";
  const said = voice.reply ?? voice.heard;
  if (said) return said;
  return voice.active && voice.phase === "listening" ? listeningLabel : "";
}

/**
 * Maps an island state snapshot into the orb's visual state + error flag (TASKS.md §T26.5b, §T26.F.11).
 * - loading / starting server -> `connecting`
 * - listening -> `listening`
 * - waiting on model or slow path -> `thinking`
 * - speaking (or playing song when voice is inactive) -> `speaking`
 * - error -> `idle` with `isError: true` (60% desaturation + 200 ms shake wrapper)
 */
export function orbStateFromIsland(event: IslandEvent): { orbState: OrbState; isError: boolean } {
  const voice = event.voice;
  if (voice) {
    if (voice.phase === "error") return { orbState: "idle", isError: true };
    if (voice.phase === "loading") return { orbState: "connecting", isError: false };
    // T26.F.12: "listening" only while the microphone really records (the voice host is active), never for a song without a line.
    if (voice.phase === "listening" && voice.active) return { orbState: "listening", isError: false };
    if (voice.phase === "recognizing" || voice.phase === "thinking" || voice.slow) {
      return { orbState: "thinking", isError: false };
    }
    if (voice.phase === "speaking") return { orbState: "speaking", isError: false };
  }
  // A playing song moves the orb like speech (T26.F.11), driven by `musicLevel`.
  if (!voice?.active && (event.playing ?? event.lyrics?.playing)) {
    return { orbState: "speaking", isError: false };
  }
  return { orbState: "idle", isError: false };
}

/** Maps an island state snapshot into the T48.5 `RingFace` state, optional `work` progress, and audio source flag. */
export function ringStateFromIsland(event: IslandEvent): {
  ringState: RingState;
  progress?: number;
  isError: boolean;
  isMusic: boolean;
} {
  const voice = event.voice;
  if (voice) {
    if (voice.phase === "error") return { ringState: "error", isError: true, isMusic: false };
    if (voice.phase === "confirm") return { ringState: "ask", isError: false, isMusic: false };
    if (voice.download && typeof voice.download.pct === "number") {
      return { ringState: "work", progress: Math.max(0, Math.min(1, voice.download.pct / 100)), isError: false, isMusic: false };
    }
    if (voice.phase === "loading" || voice.phase === "recognizing" || voice.phase === "thinking" || voice.slow) {
      return { ringState: "think", isError: false, isMusic: false };
    }
    if (voice.phase === "listening" && voice.active) return { ringState: "listen", isError: false, isMusic: false };
    if (voice.phase === "speaking") return { ringState: "speak", isError: false, isMusic: false };
    if (voice.phase === "done") return { ringState: "happy", isError: false, isMusic: false };
  }
  if (!voice?.active && (event.playing ?? event.lyrics?.playing)) {
    return { ringState: "speak", isError: false, isMusic: true };
  }
  return { ringState: "idle", isError: false, isMusic: false };
}
