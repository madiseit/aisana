import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

export type SetupMode = "install" | "update";

export interface SetupInfo {
  version: string;
  mode: SetupMode;
  installedVersion?: string;
  lang: string;
}

export interface SetupProgressEvent {
  pct: number;
}

export interface SetupDoneEvent {
  ok: boolean;
  error?: string;
}

export interface SetupCountdownEvent {
  left: number;
}

export interface SetupBridge {
  isMock: boolean;
  initialScreen?: "welcome" | "progress" | "done" | "error";
  initialPct?: number;
  setupInfo(): Promise<SetupInfo>;
  setupStart(): Promise<void>;
  onProgress(cb: (ev: SetupProgressEvent) => void): Promise<() => void>;
  onDone(cb: (ev: SetupDoneEvent) => void): Promise<() => void>;
  /** T60.F: the seconds left before the shell starts Aisana by itself (the timer runs in Rust). */
  onCountdown(cb: (ev: SetupCountdownEvent) => void): Promise<() => void>;
  setupLaunch(): Promise<void>;
  setupOpenLog(): Promise<void>;
  setupClose(): Promise<void>;
  setupMinimize(): Promise<void>;
}

declare global {
  interface Window {
    __TAURI__?: unknown;
    __TAURI_INTERNALS__?: unknown;
  }
}

function hasTauriRuntime(): boolean {
  return typeof window !== "undefined" && (window.__TAURI__ !== undefined || window.__TAURI_INTERNALS__ !== undefined);
}

function createTauriBridge(): SetupBridge {
  return {
    isMock: false,
    setupInfo: () => invoke<SetupInfo>("setup_info"),
    setupStart: () => invoke<void>("setup_start"),
    onProgress: (cb) => listen<SetupProgressEvent>("setup_progress", (e) => cb(e.payload)),
    onDone: (cb) => listen<SetupDoneEvent>("setup_done", (e) => cb(e.payload)),
    onCountdown: (cb) => listen<SetupCountdownEvent>("setup_countdown", (e) => cb(e.payload)),
    setupLaunch: () => invoke<void>("setup_launch"),
    setupOpenLog: () => invoke<void>("setup_open_log"),
    setupClose: () => invoke<void>("setup_close"),
    setupMinimize: () => getCurrentWindow().minimize(),
  };
}

function createMockBridge(): SetupBridge {
  const params = new URLSearchParams(typeof window !== "undefined" ? window.location.search : "");
  const mock = params.get("mock");
  const lang = params.get("lang") || (typeof navigator !== "undefined" ? navigator.language.split("-")[0] : "en") || "en";
  const pctParam = params.get("pct");
  const fixedPct = pctParam !== null && !Number.isNaN(Number(pctParam)) ? Math.max(0, Math.min(100, Number(pctParam))) : undefined;

  const progressListeners = new Set<(ev: SetupProgressEvent) => void>();
  const doneListeners = new Set<(ev: SetupDoneEvent) => void>();
  let timerId: number | null = null;

  const stopTimer = () => {
    if (timerId !== null) {
      window.clearInterval(timerId);
      timerId = null;
    }
  };

  const runMockProgress = () => {
    stopTimer();
    const start = performance.now();
    const duration = 6000;
    timerId = window.setInterval(() => {
      const elapsed = performance.now() - start;
      const pct = Math.min(100, Math.round((elapsed / duration) * 100));
      for (const cb of progressListeners) cb({ pct });
      if (pct >= 100) {
        stopTimer();
        for (const cb of doneListeners) cb({ ok: true });
      }
    }, 50);
  };

  const initialScreen =
    mock === "progress" || mock === "done" || mock === "error"
      ? mock
      : "welcome";

  return {
    isMock: true,
    initialScreen,
    initialPct: fixedPct ?? (mock === "progress" ? 0 : undefined),
    async setupInfo() {
      return {
        version: "0.82.0",
        mode: mock === "update" ? "update" : "install",
        installedVersion: mock === "update" ? "0.81.0" : undefined,
        lang,
      };
    },
    async setupStart() {
      if (fixedPct === undefined) runMockProgress();
    },
    async onProgress(cb) {
      progressListeners.add(cb);
      if (mock === "progress" && fixedPct === undefined && timerId === null) {
        runMockProgress();
      }
      return () => progressListeners.delete(cb);
    },
    async onDone(cb) {
      doneListeners.add(cb);
      return () => doneListeners.delete(cb);
    },
    async onCountdown() {
      return () => {};
    },
    async setupLaunch() {},
    async setupOpenLog() {},
    async setupClose() {
      stopTimer();
    },
    async setupMinimize() {},
  };
}

export const setupBridge: SetupBridge = hasTauriRuntime() ? createTauriBridge() : createMockBridge();
