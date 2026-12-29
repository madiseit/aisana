import { t, type VoiceChoices } from "@aisana/shared";
import { Ear, EarOff, Mic, MicOff, Music, Pause, Play, Settings, SkipBack, SkipForward, Video, Volume2, VolumeX } from "lucide-react";
import Icon from "../Icon";
import ChoiceOptions from "../island/ChoiceOptions";
import { validChoices } from "../island/choiceModel";
import RingFace from "../ring/RingFace";
import { formatWorkCaption, type RingState } from "../ring/ringModel";
import "./tray.css";

export interface TrayMiniAction {
  id: string;
  label: string;
  icon: string;
  active?: boolean;
}

export interface TrayMiniNextEvent {
  title: string;
  startTime: string;
  joinActionId?: string;
}

export interface TrayMiniPanelProps {
  theme?: "light" | "dark";
  windowStyle?: "moon" | "graphite" | "classic";
  track?: {
    title: string;
    artist?: string;
    art?: string;
    playing: boolean;
  } | null;
  volume?: number;
  muted?: boolean;
  micMuted?: boolean;
  favorites: TrayMiniAction[];
  nextEvent?: TrayMiniNextEvent | null;
  onMedia?: (op: "prev" | "play_pause" | "next") => void;
  onVolumeChange?: (pct: number) => void;
  onToggleMute?: () => void;
  onToggleMic?: () => void;
  onFavorite?: (actionId: string) => void;
  onJoinEvent?: (actionId: string) => void;
  onOpenSettings?: () => void;
  /** DESIGN §10.7: clicking the top ring triggers voice listening. */
  onVoiceClick?: () => void;
  /** DESIGN §10.7: clicking the reply box opens the island with the full answer. */
  onOpenIsland?: () => void;
  /** DESIGN §10.7: toggle wake-word listening or open Voice settings if wake model missing. */
  onToggleWake?: () => void;
  /** DESIGN §10.7: Yes/No confirm pills inside the 2-line reply field. */
  onConfirm?: (yes: boolean) => void;
  /** T76.7: 0-based choice selection inside the tray reply box (never sends names). */
  onChoose?: (ask: string, index: number) => void;
  /** T76.7: optional 2..5 choice prompt for PC-local tray panel. */
  choices?: VoiceChoices | null;
  /** T76.7: optional language override for `item.key` labels in choices. */
  choicesLang?: string;
  /** DESIGN §10.7: Turn voice on when voiceEnabled === false. */
  onEnableVoice?: () => void;
  /** DESIGN §10.7: state of voice & wake word. */
  voiceEnabled?: boolean;
  wakeEnabled?: boolean;
  /** DESIGN §10.7 / T76.7: heard/reply/confirm/choice/error text shown in the top reply box. */
  replyMode?: "idle" | "listen" | "think" | "reply" | "confirm" | "choice" | "error" | "off";
  replyText?: string | null;
  /** T53.6: the part of the answer that is being read aloud now; the field shows it in place of the beginning. */
  replyPart?: string;
  /** T48.5 / T48.4: optional live Ring face state, progress, level, and caption. */
  faceState?: RingState;
  faceProgress?: number;
  faceLevel?: number;
  faceCaption?: string | null;
  /** What went wrong with the last button, in words. */
  error?: string;
}

/**
 * 320x420 Windows tray mini-panel (M32 T32.1b / T32.3): media player, volume + mic,
 * 6 favorite actions, upcoming calendar event, and Open settings button.
 */
export default function TrayMiniPanel({
  theme = "dark",
  windowStyle,
  track,
  volume = 0,
  muted = false,
  micMuted = false,
  favorites,
  nextEvent,
  onMedia,
  onVolumeChange,
  onToggleMute,
  onToggleMic,
  onFavorite,
  onJoinEvent,
  onOpenSettings,
  onVoiceClick,
  onOpenIsland,
  onToggleWake,
  onConfirm,
  onChoose,
  choices,
  choicesLang,
  onEnableVoice,
  voiceEnabled = true,
  wakeEnabled = true,
  replyMode,
  replyText,
  replyPart,
  faceState,
  faceProgress,
  faceLevel,
  faceCaption,
  error,
}: TrayMiniPanelProps) {
  const pct = Math.min(100, Math.max(0, Math.round(volume)));
  const shownFavs = favorites.slice(0, 6);
  const effectiveFaceState: RingState = !voiceEnabled ? "muted" : (faceState ?? (micMuted ? "muted" : "idle"));
  const effectiveReplyMode =
    replyMode ??
    (!voiceEnabled
      ? "off"
      : effectiveFaceState === "error"
        ? "error"
        : effectiveFaceState === "ask"
          ? "confirm"
          : effectiveFaceState === "listen" || effectiveFaceState === "think"
            ? effectiveFaceState
            : effectiveFaceState === "speak" || effectiveFaceState === "happy" || replyText
              ? "reply"
              : "idle");

  const defaultText =
    effectiveFaceState === "work"
      ? formatWorkCaption(t("ring.state.work"), faceProgress)
      : t("tray.ask_hint");
  const shownReply = replyText ?? faceCaption ?? defaultText;

  return (
    <div className="tray-mini" data-tray-theme={theme} data-style={windowStyle}>
      {/* DESIGN §11.3: Ask/Reply field with 36 px RingFace */}
      <div className="tray-top-row">
        {effectiveReplyMode === "off" ? (
          <div className="tray-reply-box is-interactive">
            <button
              type="button"
              className="tray-ring-btn"
              aria-label={t("home.cta.talk")}
              title={t("home.cta.talk")}
              onClick={onVoiceClick}
            >
              <RingFace state={effectiveFaceState} variant="widget" theme={theme} size={72} ringDiameterPx={31} progress={faceProgress} level={faceLevel} />
            </button>
            <div className="tray-reply-inner">
              <span className="tray-reply-line1 is-muted">{t("tray.voice_off")}</span>
              <button type="button" className="tray-pill-btn" onClick={onEnableVoice}>
                {t("tray.voice_enable")}
              </button>
            </div>
          </div>
        ) : effectiveReplyMode === "choice" && validChoices(choices) ? (
          <div className="tray-reply-box is-choice is-interactive">
            <div className="tray-choice-head">
              <button
                type="button"
                className="tray-ring-btn"
                aria-label={t("home.cta.talk")}
                title={t("home.cta.talk")}
                onClick={onVoiceClick}
              >
                <RingFace state={effectiveFaceState} variant="widget" theme={theme} size={72} ringDiameterPx={31} progress={faceProgress} level={faceLevel} />
              </button>
              <span className="tray-reply-line1" title={shownReply}>
                {shownReply}
              </span>
            </div>
            <ChoiceOptions
              choices={choices}
              lang={choicesLang}
              compact
              showHint={false}
              onChoose={(ask, index) => onChoose?.(ask, index)}
              onCancel={() => onConfirm?.(false)}
            />
          </div>
        ) : effectiveReplyMode === "confirm" ? (
          <div className="tray-reply-box is-interactive">
            <button
              type="button"
              className="tray-ring-btn"
              aria-label={t("home.cta.talk")}
              title={t("home.cta.talk")}
              onClick={onVoiceClick}
            >
              <RingFace state={effectiveFaceState} variant="widget" theme={theme} size={72} ringDiameterPx={31} progress={faceProgress} level={faceLevel} />
            </button>
            <div className="tray-reply-inner">
              <span className="tray-reply-line1" title={shownReply}>
                {shownReply}
              </span>
              <div className="tray-confirm-pills">
                <button type="button" className="tray-pill-btn primary" onClick={() => onConfirm?.(true)}>
                  {t("voice.yes")}
                </button>
                <button type="button" className="tray-pill-btn" onClick={() => onConfirm?.(false)}>
                  {t("voice.no")}
                </button>
              </div>
            </div>
          </div>
        ) : (
          <div className={`tray-reply-box is-${effectiveReplyMode}`}>
            <button
              type="button"
              className="tray-ring-btn"
              aria-label={t("home.cta.talk")}
              title={t("home.cta.talk")}
              onClick={onVoiceClick}
            >
              <RingFace state={effectiveFaceState} variant="widget" theme={theme} size={72} ringDiameterPx={31} progress={faceProgress} level={faceLevel} />
            </button>
            <button
              type="button"
              className="tray-reply-text-btn"
              title={shownReply}
              onClick={onOpenIsland}
            >
              <span key={replyPart ?? ""} className={replyPart ? "tray-reply-clamp tray-spoken" : "tray-reply-clamp"}>
                {replyPart ?? shownReply}
              </span>
            </button>
            {effectiveReplyMode === "idle" && <span className="tray-ask-kbd">{"Alt"} {"D"}</span>}
          </div>
        )}
      </div>

      {/* Player without card border */}
      <div className="tray-player">
        {track?.art ? (
          <img className="tray-art" src={track.art} alt="" width={52} height={52} />
        ) : (
          <div className="tray-art tray-art-empty" aria-hidden="true">
            <Music size={20} strokeWidth={1.75} />
          </div>
        )}
        <div className="tray-track-copy">
          <div className="tray-track-title">{track?.title ?? "—"}</div>
          {track?.artist && <div className="tray-track-artist">{track.artist}</div>}
        </div>
        <div className="tray-media-btns">
          <button type="button" className="tray-icon-btn" aria-label={t("preset.prev")} onClick={() => onMedia?.("prev")}>
            <SkipBack size={16} strokeWidth={1.75} />
          </button>
          <button type="button" className="tray-icon-btn primary" aria-label={t("preset.play_pause")} onClick={() => onMedia?.("play_pause")}>
            {track?.playing ? <Pause size={16} strokeWidth={1.75} /> : <Play size={16} strokeWidth={1.75} />}
          </button>
          <button type="button" className="tray-icon-btn" aria-label={t("preset.next")} onClick={() => onMedia?.("next")}>
            <SkipForward size={16} strokeWidth={1.75} />
          </button>
        </div>
      </div>
      <div className="tray-prog" aria-hidden="true">
        <span className="tray-prog-fill" style={{ width: track?.playing ? "38%" : "0%" }} />
      </div>

      {/* Volume 6 px bar + compact mic/wake/settings controls */}
      <div className="tray-audio-row">
        <button
          type="button"
          className="tray-vol-mute-btn"
          aria-label={t("widget_name.volume")}
          onClick={() => onToggleMute?.()}
        >
          {muted || pct === 0 ? <VolumeX size={16} strokeWidth={1.75} /> : <Volume2 size={16} strokeWidth={1.75} />}
        </button>
        <div className="tray-vol-track">
          <span className="tray-vol-fill" style={{ width: `${muted ? 0 : pct}%` }} />
          {onVolumeChange && (
            <input
              className="tray-vol-range"
              type="range"
              min={0}
              max={100}
              value={pct}
              aria-label={t("widget_name.volume")}
              onChange={(e) => onVolumeChange(Number(e.target.value))}
            />
          )}
        </div>
        <span className="tray-vol-pct">{pct}</span>
        <button
          type="button"
          className={`tray-sq-btn${micMuted ? " is-muted" : ""}`}
          aria-label={micMuted ? t("tray.mic_off") : t("tray.mic_on")}
          title={micMuted ? t("tray.mic_off") : t("tray.mic_on")}
          onClick={() => onToggleMic?.()}
        >
          {micMuted ? <MicOff size={15} strokeWidth={1.75} /> : <Mic size={15} strokeWidth={1.75} />}
        </button>
        <button
          type="button"
          className={`tray-sq-btn${wakeEnabled ? " is-wake-on" : " is-wake-off"}`}
          aria-label={wakeEnabled ? t("tray.wake_on") : t("tray.wake_off")}
          title={wakeEnabled ? t("tray.wake_on") : t("tray.wake_off")}
          onClick={() => onToggleWake?.()}
        >
          {wakeEnabled ? <Ear size={15} strokeWidth={1.75} /> : <EarOff size={15} strokeWidth={1.75} />}
        </button>
        <button
          type="button"
          className="tray-sq-btn"
          aria-label={t("m32.tray_open_settings")}
          title={t("m32.tray_open_settings")}
          onClick={() => onOpenSettings?.()}
        >
          <Settings size={15} strokeWidth={1.75} />
        </button>
      </div>

      <div className="tray-sep" />

      {/* 6 Favorite Actions (3 x N, height 68) */}
      <div className="tray-favs-section">
        <div className="tray-sec-title">{t("m32.tray_favorites")}</div>
        {shownFavs.length === 0 ? (
          <div className="tray-favs-empty">{t("tray.favs_empty_hint")}</div>
        ) : (
          <div className="tray-favs-grid">
            {shownFavs.map((act) => (
              <button
                key={act.id}
                type="button"
                className={`tray-fav-btn${act.active ? " active" : ""}`}
                onClick={() => onFavorite?.(act.id)}
              >
                <Icon icon={act.icon} size={19} />
                <span className="tray-fav-label">{act.label}</span>
              </button>
            ))}
          </div>
        )}
      </div>

      {/* Calendar row */}
      <div className="tray-cal-row">
        {nextEvent ? (
          <>
            <div className="tray-cal-meta">
              <span className="tray-cal-time">{nextEvent.startTime}</span>
              <span className="tray-cal-title">{nextEvent.title}</span>
            </div>
            {nextEvent.joinActionId && (
              <button type="button" className="tray-join-btn" onClick={() => onJoinEvent?.(nextEvent.joinActionId!)}>
                <Video size={13} strokeWidth={1.75} />
                <span>{t("m32.cal_join")}</span>
              </button>
            )}
          </>
        ) : (
          <span className="tray-cal-empty">{t("m32.cal_empty")}</span>
        )}
      </div>

      {error && (
        <div className="tray-error" role="alert" title={error}>
          {error}
        </div>
      )}
    </div>
  );
}
