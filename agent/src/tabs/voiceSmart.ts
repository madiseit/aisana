import { gbNumber, t, type VoiceMode, type VoiceStatus } from "@aisana/shared";
import { call } from "../ipc";

export type SmartUiState =
  | "none"
  | "downloading"
  | "paused"
  | "ready_on"
  | "ready_off"
  | "weak_none"
  | "weak_ready_on"
  | "weak_ready_off"
  | "error";

/** Default fallback size when the PC hasn't reported `smart.leftBytes` yet (matches DESIGN §14.19). */
export const DEFAULT_SMART_BYTES = 2_600_000_000;

/**
 * Never expose the raw backend token `not_downloaded` to users. `VoiceStatus.error` also carries the trouble with the
 * hotkey (taken by another program): that is not about the download, so the row does not report it as a failed one.
 */
export function smartErrorFrom(error: string | null | undefined): string | null {
  // A taken shortcut may stand beside another trouble (T80.8): it is not part of it.
  const err = error?.split("; ").filter((part) => !/\bhotkey\b.*used by another program/i.test(part)).join("; ");
  if (!err) return null;
  if (err.trim() === "not_downloaded" || err.includes("not_downloaded")) return null;
  if (/\bhotkey\b/i.test(err)) return null;
  return err;
}

/** T78.19: a download that stopped because the disk is full (Windows says 112 or 39 in its own language). */
export function isNoSpace(err: string | null | undefined): boolean {
  return /os error (112|39)\b|not enough space|no space left/i.test(err ?? "");
}

/**
 * Resolves the single visual state of the "Smart answers" row in Essentials (DESIGN §14.19)
 * using the real `VoiceStatus.smart` field from `shared/src/ipc.ts` (T78.14a).
 */
export function resolveSmartState(
  status: VoiceStatus,
  mode: VoiceMode,
  localError?: string | null,
  localPaused?: boolean,
): SmartUiState {
  const smart = status.smart;
  const visibleError = smartErrorFrom(localError) ?? (status.state !== "off" && !smart.ready ? smartErrorFrom(status.error) : null);
  if (visibleError) return "error";
  if (smart.progress && smart.progress.total > 0 && !smart.ready && !localPaused) {
    return "downloading";
  }
  if (smart.ready) {
    if (status.weakPc) return mode === "ai" ? "weak_ready_on" : "weak_ready_off";
    return mode === "ai" ? "ready_on" : "ready_off";
  }
  // T78.20: the PC says whether the button continues, also after a restart. The size says nothing: the light model is
  // smaller than the default one before anything of it is on the disk.
  if (localPaused || smart.paused) return "paused";
  if (status.weakPc) return "weak_none";
  if (smart.progress && smart.progress.done > 0 && smart.progress.done < smart.progress.total) {
    return "paused";
  }
  return "none";
}

/** Human-readable localized size string for `leftBytes` (e.g. "2,6 ГБ" / "2.6 GB"). */
export function smartBytesLabel(bytes: number | undefined): string {
  const safe = typeof bytes === "number" && bytes > 0 ? bytes : DEFAULT_SMART_BYTES;
  return t("size.gb", { n: gbNumber(safe) });
}

/** Progress text "{done} of {total}" formatted in GB (no model names, no AI jargon). */
export function smartProgressText(done: number, total: number): string {
  return t("voice.smart_progress", {
    done: gbNumber(Math.max(0, done)),
    total: t("size.gb", { n: gbNumber(Math.max(1, total)) }),
  });
}

/** Typed IPC call to `voice_smart_download` (T78.14a). */
export async function invokeSmartDownload(): Promise<VoiceStatus> {
  return await call("voice_smart_download");
}

/** Typed IPC call to `voice_smart_pause` (T78.14a). */
export async function invokeSmartPause(): Promise<VoiceStatus> {
  return await call("voice_smart_pause");
}
