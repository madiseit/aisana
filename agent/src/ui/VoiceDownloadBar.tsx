import { useState } from "react";
import { gbNumber, gbText, sizeNumber, t, type VoiceStatus } from "@aisana/shared";
import { formatChord } from "../editor/addButton";
import { downloadingText, useDownloadEta } from "../tabs/downloadEta";
import { voiceErrorCopy } from "../tabs/voiceM28Types";
import Button from "./Button";
import PhIcon from "./PhIcon";

export type VoiceDownloadErrorKind = "network" | "space" | "other";

/** Classifies a voice download error message into user-facing categories without changing agent/core. */
export function classifyVoiceDownloadError(voice: Pick<VoiceStatus, "error" | "reason" | "exitCode">): {
  kind: VoiceDownloadErrorKind;
  text: string;
} {
  if (voice.reason) {
    return { kind: "other", text: voiceErrorCopy(voice.reason, voice.exitCode).reason };
  }
  const raw = (voice.error ?? "").trim();
  const lower = raw.toLowerCase();
  if (
    /no space|not enough space|disk full|enospc|insufficient space|disk error|os error 112|места на диске|диск заполнен/.test(lower)
  ) {
    return { kind: "space", text: t("talk.voice_err_space") };
  }
  if (
    /network|offline|dns|timed out|timeout|failed to connect|connection|unreachable|send request|socket|сеть|интернет|подключен/.test(lower)
  ) {
    return { kind: "network", text: t("talk.voice_err_network") };
  }
  return { kind: "other", text: raw || t("talk.voice_err_generic") };
}

/** T80.19: the offer of the better recognition of Russian was closed in Talk; the voice settings keep it. */
const OFFER_CLOSED = "aisana.gigaam.offer.closed";

function offerClosed(): boolean {
  try {
    return window.localStorage.getItem(OFFER_CLOSED) === "1";
  } catch {
    return false;
  }
}

export interface VoiceDownloadBarProps {
  voice: VoiceStatus;
  busy?: boolean;
  /** Show the brief completion line after a download finishes in this session. */
  showReady?: boolean;
  onDownload: () => void;
  onPause: () => void;
  onDismissReady?: () => void;
}

/**
 * T80.17: compact, quiet voice download status bar inside Talk.
 * Monochrome hairline surface, 2 px progress track, no extra Aisana orb (composer owns the orb).
 */
export default function VoiceDownloadBar({
  voice,
  busy = false,
  showReady = false,
  onDownload,
  onPause,
  onDismissReady,
}: VoiceDownloadBarProps) {
  const eta = useDownloadEta(voice);
  const sizeNum = sizeNumber(voice.downloadGb, 1);
  const sizeLabel = t("size.gb", { n: sizeNum });

  const [closed, setClosed] = useState(offerClosed);
  // T80.19: the better recognition of Russian: offered while voice works, and its download leaves voice on.
  const coming = voice.state === "ready" ? voice.recognitionUpgradeProgress : undefined;
  const offer = voice.state === "ready" && !closed ? voice.recognitionUpgradeBytes : undefined;

  if (voice.state === "ready" && !showReady && !coming && !offer) return null;

  if (voice.state === "downloading" || coming) {
    const progress = coming ?? voice.progress;
    const pct =
      progress && progress.total > 0
        ? Math.min(100, Math.round((progress.done / progress.total) * 100))
        : 0;
    return (
      <div className="voice-dl-bar" role="status" aria-live="polite">
        <div className="voice-dl-row">
          <span className="voice-dl-text">
            {downloadingText(progress, coming ? gbNumber(voice.recognitionUpgradeBytes ?? 0) : sizeNum)}
            {eta ? ` · ${eta}` : ""}
          </span>
          <Button variant="secondary" disabled={busy} onClick={onPause}>
            {t("m37.pause_download")}
          </Button>
        </div>
        <div className="voice-dl-track" aria-hidden="true">
          <div className="voice-dl-fill" style={{ width: `${pct}%` }} />
        </div>
      </div>
    );
  }

  if (offer) {
    return (
      <div className="voice-dl-bar">
        <div className="voice-dl-row">
          <span className="voice-dl-text">{t("voice.recognition_offer")}</span>
          <Button variant="secondary" disabled={busy} onClick={onDownload}>
            {t("voice.smart_download_btn", { size: gbText(offer) })}
          </Button>
          <button
            type="button"
            className="talk-icon-btn"
            aria-label={t("common.close")}
            title={t("common.close")}
            onClick={() => {
              try {
                window.localStorage.setItem(OFFER_CLOSED, "1");
              } catch {
                // not remembered
              }
              setClosed(true);
            }}
          >
            <PhIcon name="x" size={16} />
          </button>
        </div>
      </div>
    );
  }

  if (voice.state === "loading") {
    return (
      <div className="voice-dl-bar" role="status" aria-live="polite">
        <div className="voice-dl-row">
          <span className="voice-dl-text">{t("voice.loading")}</span>
        </div>
        <div className="voice-dl-track" aria-hidden="true">
          <div className="voice-dl-fill is-indeterminate" />
        </div>
      </div>
    );
  }

  if (voice.state === "error") {
    const err = classifyVoiceDownloadError(voice);
    return (
      <div className="voice-dl-bar" role="alert" data-error-kind={err.kind}>
        <div className="voice-dl-row">
          <span className="voice-dl-text">
            <PhIcon name="warning-circle" size={16} color="var(--muted)" />
            <span>{err.text}</span>
          </span>
          <Button variant="secondary" disabled={busy} onClick={onDownload}>
            {t("m28.err_btn_retry")}
          </Button>
        </div>
      </div>
    );
  }

  if (voice.state === "ready") {
    return (
      <div className="voice-dl-bar" role="status" aria-live="polite">
        <div className="voice-dl-row">
          <span className="voice-dl-text">
            <PhIcon name="check" size={16} color="var(--muted)" />
            <span>{t("voice.ready", { hotkey: formatChord(voice.hotkey) })}</span>
          </span>
          {onDismissReady && (
            <button
              type="button"
              className="talk-icon-btn"
              aria-label={t("common.close")}
              title={t("common.close")}
              onClick={onDismissReady}
            >
              <PhIcon name="x" size={16} />
            </button>
          )}
        </div>
      </div>
    );
  }

  // voice.state === "off"
  const paused = voice.remainingBytes !== undefined && voice.remainingBytes > 0;
  const leftSize = paused ? t("size.gb", { n: gbNumber(voice.remainingBytes!) }) : sizeLabel;

  return (
    <div className="voice-dl-bar" role="status" aria-live="polite">
      <div className="voice-dl-row">
        <span className="voice-dl-text">
          {paused ? t("talk.voice_paused", { size: leftSize }) : t("talk.voice_not_downloaded")}
        </span>
        <Button variant="secondary" disabled={busy} onClick={onDownload}>
          {paused
            ? t("talk.btn_resume")
            : t("wizard.download_voice_btn", { size: sizeLabel })}
        </Button>
      </div>
    </div>
  );
}
