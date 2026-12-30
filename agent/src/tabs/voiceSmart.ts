import { invoke } from "@tauri-apps/api/core";
import { gbNumber, t, type VoiceMode, type VoiceStatus } from "@aisana/shared";

/**
 * Temporary local type for T78.14b until T78.14a lands `smart` in `shared/src/ipc.ts` (PROTOCOL §11).
 * Do NOT duplicate or modify `shared/src/ipc.ts` here.
 */
export interface VoiceSmartStatus {
  ready: boolean;
  leftBytes: number;
  progress?: { done: number; total: number };
}

export interface VoiceStatusWithSmart extends VoiceStatus {
  smart?: VoiceSmartStatus;
  /** Optional preview / local error marker (tests & snapshots). */
  smartPaused?: boolean;
  smartError?: string;
}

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
 * Resolves the single visual state of the "Smart answers" row in Essentials (DESIGN §14.19).
 */
export function resolveSmartState(
  status: VoiceStatusWithSmart,
  mode: VoiceMode,
  localError?: string | null,
  localPaused?: boolean,
): SmartUiState {
  if (localError || status.smartError) return "error";
  const smart = status.smart;
  if (smart?.progress && smart.progress.total > 0 && !smart.ready && !localPaused && !status.smartPaused) {
    return "downloading";
  }
  if (status.weakPc) {
    if (smart?.ready) return mode === "ai" ? "weak_ready_on" : "weak_ready_off";
    return "weak_none";
  }
  if (smart?.ready) {
    return mode === "ai" ? "ready_on" : "ready_off";
  }
  // If no explicit `smart` object is present (older backend before T78.14a), infer ready when voice is ready in AI mode.
  if (!smart && status.state === "ready" && mode === "ai") {
    return "ready_on";
  }
  if (localPaused || status.smartPaused) return "paused";
  if (smart && smart.progress && smart.progress.done > 0 && smart.progress.done < smart.progress.total) {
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

/** Safe IPC call to `voice_smart_download` (T78.14a). Throws when backend lacks command so UI shows error state. */
export async function invokeSmartDownload(): Promise<VoiceStatusWithSmart> {
  return await invoke<VoiceStatusWithSmart>("voice_smart_download");
}

/** Safe IPC call to `voice_smart_pause` (T78.14a). Throws when backend lacks command so UI shows error state. */
export async function invokeSmartPause(): Promise<VoiceStatusWithSmart> {
  return await invoke<VoiceStatusWithSmart>("voice_smart_pause");
}
