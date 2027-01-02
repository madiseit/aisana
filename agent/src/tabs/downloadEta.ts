import { useEffect, useRef, useState } from "react";
import { gbNumber, LANGUAGE_NAMES, sizeNumber, t, type Language, type VoiceStatus } from "@aisana/shared";

export interface Sample {
  done: number;
  at: number;
}

/** The time watched: long enough to smooth the jumps of a download, short enough to follow a change of speed. */
const WINDOW_MS = 30_000;
/** Before this much was watched the speed says nothing. */
const SETTLE_MS = 5_000;

/** Seconds left, from the bytes gained between two samples; `null` while it cannot be told. */
export function secondsLeft(first: Sample, last: Sample, total: number): number | null {
  const elapsed = last.at - first.at;
  const gained = last.done - first.done;
  if (elapsed < SETTLE_MS || gained <= 0 || total <= last.done) return null;
  return Math.ceil(((total - last.done) * elapsed) / gained / 1000);
}

export function etaText(seconds: number | null): string {
  if (seconds === null) return "";
  return seconds < 60 ? t("m37.eta_under_minute") : t("m37.eta_minutes", { n: Math.ceil(seconds / 60) });
}

/** T37.1: "About 4 min left" under the progress of the voice download; empty until the speed is known. */
export function useDownloadEta(status: VoiceStatus | null | undefined): string {
  const samples = useRef<Sample[]>([]);
  const [text, setText] = useState("");
  // T80.19: the better recognition comes while `state` stays as it is.
  const progress = status?.state === "downloading" ? status.progress : status?.recognitionUpgradeProgress;
  const done = progress?.done;
  const total = progress?.total;

  useEffect(() => {
    if (done === undefined || total === undefined) {
      samples.current = [];
      setText("");
      return;
    }
    const at = Date.now();
    const kept = samples.current.filter((s) => at - s.at <= WINDOW_MS && s.done <= done);
    samples.current = [...kept, { done, at }];
    setText(etaText(secondsLeft(samples.current[0]!, { done, at }, total)));
  }, [done, total]);

  return text;
}

/** "0,12 из 0,19 ГБ · English": what is downloading now; `sizeGb` while the agent has not counted it yet. */
export function downloadingText(progress: VoiceStatus["progress"], sizeGb: string, key: "voice.downloading" | "m37.done_downloading" = "voice.downloading"): string {
  const counted = progress && progress.total > 0;
  const total = counted ? gbNumber(progress.total) : sizeGb;
  const done = gbNumber(progress?.done ?? 0, counted ? progress.total : 1e9);
  const langs = progress?.langs?.map((l) => LANGUAGE_NAMES[l as Language] ?? l).join(", ");
  return [t(key, { done, total }), langs].filter(Boolean).join(" · ");
}

/** T38.4: the button that starts the download, or goes on with it after a pause. */
export function enableLabel(status: Pick<VoiceStatus, "remainingBytes"> | null, size: string): string {
  if (status?.remainingBytes === undefined) return t("voice.turn_on", { size });
  const left = sizeNumber(Math.max(0.1, status.remainingBytes / 1e9), 1);
  return t("m38.continue_download", { size: left });
}
