import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  buildExampleDraft,
  canShowMissedResult,
  clampCalendarOffset,
  clampVolume,
  createEmptyScheduleDraft,
  formatAutomationPhrase,
  formatStepPhrase,
  isAutomationUnsupported,
  MAX_AUTOMATION_STEPS,
  MAX_AUTOMATION_TEXT,
  MAX_AUTOMATION_VOLUME,
  MAX_CALENDAR_OFFSET,
  MIN_AUTOMATION_VOLUME,
  MIN_CALENDAR_OFFSET,
  normalizeDays,
  normalizeDraftForSave,
  t,
  validateAutomationDraft,
  type Automation,
  type AutomationDraft,
  type AutomationStep,
  type AutomationTrigger,
  type AutomationValidationError,
  type ScheduleExampleId,
} from "@aisana/shared";
import Banner from "../ui/Banner";
import Button from "../ui/Button";
import { formatShortDate } from "../ui/formatDate";
import PhIcon from "../ui/PhIcon";
import Segmented from "../ui/Segmented";
import Select from "../ui/Select";
import Switch from "../ui/Switch";
import TimeField from "../ui/TimeField";
import { tauriSchedulesTransport, type SchedulesTransport } from "./schedulesIpc";

export interface ScheduleAppOption {
  id: string;
  name: string;
}

export interface ScheduleModeOption {
  id: string;
  name: string;
  /** It has a program of "Do not touch": a step may not take it, but it is not a deleted one. */
  blocked?: boolean;
}

export interface ScheduleAudioOption {
  id: string;
  name: string;
  connected: boolean;
}

export interface SchedulesTabProps {
  onError?: (e: unknown) => void;
  /** Thin injectable layer from DATA_MODEL.md §25 (defaults to real Tauri invoke). */
  transport?: SchedulesTransport;
  /** Optional initial values for tests and headless renders. */
  initialItems?: Automation[];
  initialApps?: ScheduleAppOption[];
  initialModes?: ScheduleModeOption[];
  initialAudioDevices?: ScheduleAudioOption[];
  initialCalendarConnected?: boolean;
  initialEditingId?: string | "new" | null;
  initialFocusStepIndex?: number | null;
  initialConfirmDeleteId?: string | null;
  /** Optional override for deterministic relative dates in tests/shots. */
  now?: Date;
}

const WEEKDAYS = [1, 2, 3, 4, 5, 6, 7] as const;

const STEP_KINDS: AutomationStep["do"][] = [
  "open_app",
  "mode",
  "music_play",
  "volume",
  "say",
  "remind",
];

function draftFromItem(item: Automation): AutomationDraft {
  return {
    id: item.id,
    name: item.name,
    on: item.on,
    trigger: structuredClone(item.trigger),
    steps: structuredClone(item.steps),
  };
}

function defaultStep(kind: AutomationStep["do"], apps: ScheduleAppOption[], modes: ScheduleModeOption[]): AutomationStep {
  switch (kind) {
    case "open_app":
      return { do: "open_app", app: apps[0]?.id ?? "" };
    case "mode":
      return { do: "mode", modeId: modes[0]?.id ?? "" };
    case "music_play":
      return { do: "music_play" };
    case "volume":
      return { do: "volume", level: 35 };
    case "say":
      return { do: "say", what: "weather" };
    case "remind":
      return { do: "remind", text: "" };
  }
}

function draftsEqual(a: AutomationDraft, b: AutomationDraft): boolean {
  return JSON.stringify(normalizeDraftForSave(a)) === JSON.stringify(normalizeDraftForSave(b));
}

function errorMessage(err: AutomationValidationError): string {
  switch (err.code) {
    case "name_too_long":
      return t("sched.err.name_too_long");
    case "bad_time":
      return t("sched.err.bad_time");
    case "no_days":
      return t("sched.err.no_days");
    case "missing_audio":
      return t("sched.err.missing_audio");
    case "bad_offset":
      return t("sched.err.bad_offset");
    case "no_steps":
      return t("sched.err.no_steps");
    case "too_many_steps":
      return t("sched.err.too_many_steps");
    case "missing_app":
      return t("sched.err.missing_app");
    case "missing_mode":
      return t("sched.err.missing_mode");
    case "bad_volume":
      return t("sched.err.bad_volume");
    case "empty_text":
      return t("sched.err.empty_text");
    case "text_too_long":
      return t("sched.err.text_too_long");
  }
}

function findMissingAppStep(item: Automation, appIds: Set<string> | null): { index: number; app: string } | null {
  if (!appIds) return null;
  for (let i = 0; i < item.steps.length; i++) {
    const s = item.steps[i]!;
    if (s.do === "open_app" && s.app.trim() && !appIds.has(s.app)) {
      return { index: i, app: s.app };
    }
  }
  return null;
}

function formatLastRunLabel(iso: string, now = new Date()): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return t("sched.last_ran", { when: iso });
  // Match the phrase time format (no leading zero on hour, e.g. "9:00").
  const time = `${d.getHours()}:${String(d.getMinutes()).padStart(2, "0")}`;
  const sameDay = (a: Date, b: Date) =>
    a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
  const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
  let when: string;
  if (sameDay(d, now)) when = t("date.today_at", { time });
  else if (sameDay(d, yesterday)) when = t("date.yesterday_at", { time });
  else when = `${formatShortDate(d)}, ${time}`;
  return t("sched.last_ran", { when });
}

function formatOffsetOption(min: number): string {
  if (min === 0) return t("sched.cal_offset_exact");
  return min > 0 ? `+${min}` : `${min}`;
}

const OFFSET_PRESETS = [-30, -15, -10, -5, 0, 5, 10, 15, 30] as const;

/**
 * T75.4 (M75, D-66, DESIGN §14): "Schedules" tab — Variant B (inline accordion editor in 760 px column).
 * Phrase-based rows with lowercase verb after colon, empty state with 3 owner examples,
 * inline delete confirmation, keyboard support (Tab/Enter/Esc) with unsaved-changes guard.
 */
export default function SchedulesTab({
  onError,
  transport = tauriSchedulesTransport,
  initialItems,
  initialApps,
  initialModes,
  initialAudioDevices,
  initialCalendarConnected = true,
  initialEditingId = null,
  initialFocusStepIndex = null,
  initialConfirmDeleteId = null,
  now,
}: SchedulesTabProps) {
  const [items, setItems] = useState<Automation[]>(initialItems ?? []);
  const [loaded, setLoaded] = useState<boolean>(initialItems !== undefined);
  const [localError, setLocalError] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [runningId, setRunningId] = useState<string | null>(null);

  const [editingId, setEditingId] = useState<string | "new" | null>(initialEditingId);
  const [draft, setDraft] = useState<AutomationDraft | null>(() => {
    if (initialEditingId === "new") return createEmptyScheduleDraft();
    if (initialEditingId && initialItems) {
      const found = initialItems.find((x) => x.id === initialEditingId);
      return found ? draftFromItem(found) : null;
    }
    return null;
  });
  const [baseline, setBaseline] = useState<AutomationDraft | null>(() => (draft ? structuredClone(draft) : null));
  const [focusStepIndex, setFocusStepIndex] = useState<number | null>(initialFocusStepIndex);
  const [validationErrors, setValidationErrors] = useState<AutomationValidationError[]>([]);
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(initialConfirmDeleteId);
  const [pendingSwitch, setPendingSwitch] = useState<{ kind: "close" } | { kind: "open"; id: string; stepIndex?: number | null } | { kind: "new"; preset?: AutomationDraft } | null>(null);

  const stepFocusRefs = useRef<Map<number, HTMLDivElement>>(new Map());
  const apps = initialApps ?? [];
  const modes = (initialModes ?? []).filter((m) => !m.blocked);
  // T76.5: a mode the schedule names and the PC has no more (`undefined`: the list is not known).
  const modeDeleted = (id: string) => Boolean(initialModes && id.trim() && !initialModes.some((m) => m.id === id));
  const audioDevices = initialAudioDevices ?? [];
  const appIds = useMemo(() => (initialApps ? new Set(initialApps.map((a) => a.id)) : null), [initialApps]);
  const appName = useCallback(
    (id: string) => apps.find((a) => a.id === id)?.name ?? id,
    [apps],
  );
  const modeName = useCallback(
    (id: string) => initialModes?.find((m) => m.id === id)?.name ?? id,
    [initialModes],
  );

  const reportError = useCallback(
    (e: unknown) => {
      const msg = e instanceof Error ? e.message : String(e);
      setLocalError(msg);
      onError?.(e);
    },
    [onError],
  );

  const load = useCallback(async () => {
    try {
      const list = await transport.get();
      setItems(list);
      setLoaded(true);
    } catch (e) {
      reportError(e);
      setLoaded(true);
    }
  }, [transport, reportError]);

  useEffect(() => {
    if (initialItems === undefined) {
      void load();
    }
  }, [initialItems, load]);

  // T75.5: a schedule added or turned off by voice, or the result of a run, shows without reopening the tab.
  useEffect(() => transport.onChanged?.(() => void load()), [transport, load]);

  const isDirty = useMemo(() => {
    if (!draft || !baseline) return false;
    return !draftsEqual(draft, baseline);
  }, [draft, baseline]);

  useEffect(() => {
    if (!isDirty) return;
    const onBeforeUnload = (e: BeforeUnloadEvent) => {
      e.preventDefault();
      e.returnValue = "";
    };
    window.addEventListener("beforeunload", onBeforeUnload);
    return () => window.removeEventListener("beforeunload", onBeforeUnload);
  }, [isDirty]);

  // Focus the targeted step when opened via "Выбрать" on a missing app row.
  useEffect(() => {
    if (focusStepIndex === null || !editingId) return;
    const el = stepFocusRefs.current.get(focusStepIndex);
    if (!el) return;
    const focusable = el.querySelector<HTMLElement>("button, input, [role='combobox']");
    focusable?.focus();
    setFocusStepIndex(null);
  }, [focusStepIndex, editingId, draft]);

  const openEditorImmediate = useCallback((id: string | "new", nextDraft: AutomationDraft, stepIndex?: number | null) => {
    setLocalError(null);
    setValidationErrors([]);
    setPendingSwitch(null);
    setConfirmDeleteId(null);
    setEditingId(id);
    setDraft(structuredClone(nextDraft));
    setBaseline(structuredClone(nextDraft));
    setFocusStepIndex(stepIndex ?? null);
  }, []);

  const requestClose = useCallback(() => {
    if (editingId === null) return;
    if (isDirty) {
      setPendingSwitch({ kind: "close" });
      return;
    }
    setEditingId(null);
    setDraft(null);
    setBaseline(null);
    setValidationErrors([]);
    setConfirmDeleteId(null);
    setPendingSwitch(null);
  }, [editingId, isDirty]);

  const requestOpenRow = useCallback(
    (item: Automation, stepIndex: number | null = null) => {
      if (isAutomationUnsupported(item)) return;
      if (editingId === item.id && stepIndex === null) {
        requestClose();
        return;
      }
      if (isDirty && editingId !== item.id) {
        setPendingSwitch({ kind: "open", id: item.id, stepIndex });
        return;
      }
      openEditorImmediate(item.id, draftFromItem(item), stepIndex);
    },
    [editingId, isDirty, openEditorImmediate, requestClose],
  );

  const requestNew = useCallback(
    (preset?: AutomationDraft) => {
      const nextDraft = preset ?? createEmptyScheduleDraft();
      if (isDirty && editingId !== null) {
        setPendingSwitch({ kind: "new", preset: nextDraft });
        return;
      }
      openEditorImmediate("new", nextDraft);
    },
    [isDirty, editingId, openEditorImmediate],
  );

  const onExampleClick = useCallback(
    (exampleId: ScheduleExampleId) => {
      const mailApp = apps.find((a) => /outlook|mail|thunderbird/i.test(a.name))?.id ?? apps[0]?.id ?? "Microsoft Outlook";
      // The speakers of the PC are usually first in the list: headphones are preferred, then a real output that is on
      // (Windows often calls a wireless headset "Speakers").
      const real = audioDevices.filter((d) => !/virtual|steam streaming/i.test(d.name));
      const likely = audioDevices.find((d) => /headphone|headset|earbud|buds|airpods|наушник|гарнитур|wh-|wf-/i.test(d.name)) ?? real.find((d) => d.connected) ?? audioDevices[0];
      const headphones = likely ? { id: likely.id, name: likely.name } : undefined;
      requestNew(buildExampleDraft(exampleId, undefined, { mailApp, headphones }));
    },
    [apps, audioDevices, requestNew],
  );

  const saveDraft = useCallback(async () => {
    if (!draft) return false;
    const errors = validateAutomationDraft(draft);
    if (errors.length > 0) {
      setValidationErrors(errors);
      return false;
    }
    const clean = normalizeDraftForSave(draft);
    setBusyId(editingId ?? "new");
    setLocalError(null);
    setValidationErrors([]);
    try {
      const saved = await transport.upsert(clean);
      setItems((prev) => {
        const idx = prev.findIndex((x) => x.id === saved.id);
        if (idx >= 0) return [...prev.slice(0, idx), saved, ...prev.slice(idx + 1)];
        return [saved, ...prev];
      });
      setEditingId(null);
      setDraft(null);
      setBaseline(null);
      setPendingSwitch(null);
      setConfirmDeleteId(null);
      return true;
    } catch (e) {
      reportError(e);
      return false;
    } finally {
      setBusyId(null);
    }
  }, [draft, editingId, transport, reportError]);

  const applyPendingAction = useCallback(
    (action: NonNullable<typeof pendingSwitch>) => {
      if (action.kind === "close") {
        setEditingId(null);
        setDraft(null);
        setBaseline(null);
        setValidationErrors([]);
        setConfirmDeleteId(null);
        setPendingSwitch(null);
        return;
      }
      if (action.kind === "new") {
        openEditorImmediate("new", action.preset ?? createEmptyScheduleDraft());
        return;
      }
      const target = items.find((x) => x.id === action.id);
      if (target) openEditorImmediate(target.id, draftFromItem(target), action.stepIndex ?? null);
    },
    [items, openEditorImmediate],
  );

  // Esc closes the editor (with unsaved-changes guard when dirty).
  useEffect(() => {
    if (editingId === null) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      // Let nested popovers/dropdowns consume Escape first if they call preventDefault.
      if (e.defaultPrevented) return;
      if (confirmDeleteId) {
        setConfirmDeleteId(null);
        return;
      }
      if (pendingSwitch) {
        setPendingSwitch(null);
        return;
      }
      requestClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [editingId, confirmDeleteId, pendingSwitch, requestClose]);

  const toggleEnabled = async (item: Automation, on: boolean) => {
    if (isAutomationUnsupported(item) || findMissingAppStep(item, appIds)) return;
    setBusyId(item.id);
    setLocalError(null);
    try {
      const saved = await transport.upsert({ ...draftFromItem(item), on });
      setItems((prev) => prev.map((x) => (x.id === saved.id ? saved : x)));
      if (editingId === saved.id) {
        setDraft((cur) => (cur ? { ...cur, on: saved.on } : cur));
        setBaseline((cur) => (cur ? { ...cur, on: saved.on } : cur));
      }
    } catch (e) {
      reportError(e);
    } finally {
      setBusyId(null);
    }
  };

  const runNow = async (id: string) => {
    setRunningId(id);
    setLocalError(null);
    try {
      const updated = await transport.runNow(id);
      setItems((prev) => prev.map((x) => (x.id === updated.id ? updated : x)));
    } catch (e) {
      reportError(e);
    } finally {
      setRunningId(null);
    }
  };

  const deleteItem = async (id: string) => {
    setBusyId(id);
    setLocalError(null);
    try {
      await transport.remove(id);
      setItems((prev) => prev.filter((x) => x.id !== id));
      setConfirmDeleteId(null);
      if (editingId === id) {
        setEditingId(null);
        setDraft(null);
        setBaseline(null);
      }
    } catch (e) {
      reportError(e);
    } finally {
      setBusyId(null);
    }
  };

  const updateTrigger = (next: AutomationTrigger) => {
    setValidationErrors([]);
    setDraft((cur) => (cur ? { ...cur, trigger: next } : cur));
  };

  const setTriggerKind = (kind: AutomationTrigger["type"]) => {
    if (kind === "time") {
      updateTrigger(createEmptyScheduleDraft().trigger);
    } else if (kind === "audio") {
      const first = audioDevices[0];
      updateTrigger({ type: "audio", deviceId: first?.id ?? "", deviceName: first?.name ?? "" });
    } else {
      updateTrigger({ type: "calendar", edge: "end", offsetMin: 0 });
    }
  };

  const toggleDay = (day: number) => {
    if (!draft || draft.trigger.type !== "time") return;
    const set = new Set(draft.trigger.days);
    if (set.has(day)) set.delete(day);
    else set.add(day);
    updateTrigger({ ...draft.trigger, days: normalizeDays([...set]) });
  };

  const updateStep = (idx: number, next: AutomationStep) => {
    setValidationErrors([]);
    setDraft((cur) => {
      if (!cur) return cur;
      const steps = cur.steps.slice();
      steps[idx] = next;
      return { ...cur, steps };
    });
  };

  const addStep = () => {
    setValidationErrors([]);
    setDraft((cur) => {
      if (!cur || cur.steps.length >= MAX_AUTOMATION_STEPS) return cur;
      return { ...cur, steps: [...cur.steps, defaultStep("say", apps, modes)] };
    });
  };

  const removeStep = (idx: number) => {
    setValidationErrors([]);
    setDraft((cur) => {
      if (!cur || cur.steps.length <= 1) return cur;
      return { ...cur, steps: cur.steps.filter((_, i) => i !== idx) };
    });
  };

  const moveStep = (idx: number, delta: -1 | 1) => {
    setDraft((cur) => {
      if (!cur) return cur;
      const target = idx + delta;
      if (target < 0 || target >= cur.steps.length) return cur;
      const steps = cur.steps.slice();
      const [item] = steps.splice(idx, 1);
      steps.splice(target, 0, item!);
      return { ...cur, steps };
    });
  };

  const renderLastResult = (item: Automation, missingApp: { index: number; app: string } | null) => {
    if (isAutomationUnsupported(item) || missingApp) return null;
    if (!item.on) {
      return <span className="sched-last">{t("sched.off")}</span>;
    }
    if (!item.last) {
      return <span className="sched-last">{t("sched.never_run")}</span>;
    }
    if (item.last.result === "failed") {
      const stepNum = item.last.step;
      const failedStep =
        typeof stepNum === "number" && Number.isInteger(stepNum) && stepNum >= 1 && stepNum <= item.steps.length
          ? item.steps[stepNum - 1]
          : undefined;
      const label = failedStep
        ? t("sched.failed_step", { step: formatStepPhrase(failedStep, { appName, modeName }) })
        : t("sched.failed");
      return (
        <span className="sched-last sched-last-failed" title={label}>
          <span className="talk-status-dot" aria-hidden="true" />
          <span className="sched-last-text">{label}</span>
        </span>
      );
    }
    // Owner correction #2: "Missed: PC was off" only applies to time and calendar triggers, never headphones.
    if (item.last.result === "missed") {
      if (!canShowMissedResult(item.trigger)) {
        return <span className="sched-last">{t("sched.never_run")}</span>;
      }
      return <span className="sched-last">{t("sched.missed_pc_off")}</span>;
    }
    return <span className="sched-last">{formatLastRunLabel(item.last.at, now)}</span>;
  };

  const renderInlineNote = (item: Automation, missingApp: { index: number; app: string } | null) => {
    if (isAutomationUnsupported(item)) {
      return (
        <span className="sched-meta">
          <span className="talk-status-dot" aria-hidden="true" />
          <span>{t("sched.unsupported_item")}</span>
        </span>
      );
    }
    if (missingApp) {
      return (
        <span className="sched-meta">
          <span className="talk-status-dot" aria-hidden="true" />
          <span>{t("sched.app_missing", { app: appName(missingApp.app) })}</span>
        </span>
      );
    }
    if (item.steps.some((s) => s.do === "mode" && modeDeleted(s.modeId))) {
      return (
        <span className="sched-meta">
          <span className="talk-status-dot" aria-hidden="true" />
          <span>{t("sched.mode_deleted")}</span>
        </span>
      );
    }
    if (item.check) {
      return (
        <span className="sched-meta">
          <span className="talk-status-dot" aria-hidden="true" />
          <span>{t("sched.check_restored")}</span>
        </span>
      );
    }
    if (item.trigger.type === "calendar" && !initialCalendarConnected) {
      return (
        <span className="sched-meta">
          <span className="talk-status-dot" aria-hidden="true" />
          <span>{t("sched.cal_not_connected")}</span>
        </span>
      );
    }
    if (item.trigger.type === "audio" && initialAudioDevices) {
      const trig = item.trigger;
      const dev = initialAudioDevices.find((d) => d.id === trig.deviceId);
      if (!dev || !dev.connected) {
        return <span className="sched-meta">{t("sched.audio_disconnected")}</span>;
      }
    }
    return null;
  };

  const renderEditor = (isNew: boolean, currentId: string) => {
    if (!draft) return null;
    const previewPhrase = formatAutomationPhrase(draft, { appName, modeName });
    const isBusy = busyId === currentId;
    const isRunning = runningId === currentId;
    const deleteConfirmOpen = !isNew && confirmDeleteId === currentId;

    const appOptions = apps.map((a) => ({ value: a.id, label: a.name }));
    const modeOptions = modes.map((m) => ({ value: m.id, label: m.name }));
    const audioOptions = audioDevices.map((d) => ({
      value: d.id,
      label: d.connected ? d.name : `${d.name} · ${t("sched.audio_disconnected")}`,
    }));
    const currentAudio =
      draft.trigger.type === "audio"
        ? audioDevices.find((d) => d.id === (draft.trigger as Extract<AutomationTrigger, { type: "audio" }>).deviceId)
        : undefined;

    return (
      <div
        className="sched-editor"
        role="region"
        aria-label={isNew ? t("sched.new") : previewPhrase}
      >
        {/* Live phrase preview only for new items; existing rows update their own header live (no duplicate line). */}
        {isNew && <div className="sched-preview">{previewPhrase}</div>}

        {/* Unsaved changes prompt */}
        {pendingSwitch && (
          <div className="sched-inline-prompt" role="alert">
            <span className="sched-inline-prompt-text">{t("sched.unsaved_title")}</span>
            <div className="sched-inline-prompt-actions">
              <Button variant="primary" onClick={() => void saveDraft().then((ok) => ok && applyPendingAction(pendingSwitch))}>
                {t("common.save")}
              </Button>
              <Button onClick={() => applyPendingAction(pendingSwitch)}>{t("sched.unsaved_discard")}</Button>
              <Button className="sched-text-btn" onClick={() => setPendingSwitch(null)}>
                {t("sched.unsaved_keep")}
              </Button>
            </div>
          </div>
        )}

        {/* Part 1: WHEN */}
        <div className="sched-section">
          <div className="sched-section-label">{t("sched.when")}</div>
          <Segmented
            aria-label={t("sched.when")}
            value={draft.trigger.type}
            options={[
              { value: "time", label: t("sched.when_time") },
              { value: "audio", label: t("sched.when_audio") },
              { value: "calendar", label: t("sched.when_calendar") },
            ]}
            onChange={(v) => setTriggerKind(v as AutomationTrigger["type"])}
          />

          {draft.trigger.type === "time" && (
            <div className="sched-when-row">
              <TimeField
                aria-label={t("sched.time_label")}
                value={draft.trigger.at}
                onChange={(at) => draft.trigger.type === "time" && updateTrigger({ ...draft.trigger, at })}
              />
              <div className="sched-days" role="group" aria-label={t("sched.days_label")}>
                {WEEKDAYS.map((day) => {
                  const active = draft.trigger.type === "time" && draft.trigger.days.includes(day);
                  const shortKey = `sched.day_short.${day}` as Parameters<typeof t>[0];
                  return (
                    <button
                      key={day}
                      type="button"
                      aria-pressed={active}
                      className={`sched-day-btn${active ? " is-active" : ""}`}
                      onClick={() => toggleDay(day)}
                    >
                      {t(shortKey)}
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {draft.trigger.type === "audio" && (
            <div className="sched-when-col">
              <Select
                aria-label={t("sched.audio_device_label")}
                placeholder={t("sched.audio_device_placeholder")}
                value={draft.trigger.deviceId}
                options={
                  audioOptions.length > 0
                    ? audioOptions
                    : draft.trigger.deviceName
                      ? [{ value: draft.trigger.deviceId || draft.trigger.deviceName, label: draft.trigger.deviceName }]
                      : []
                }
                onChange={(deviceId) => {
                  const dev = audioDevices.find((d) => d.id === deviceId);
                  updateTrigger({ type: "audio", deviceId, deviceName: dev?.name ?? deviceId });
                }}
              />
              {initialAudioDevices && draft.trigger.deviceId && (!currentAudio || !currentAudio.connected) && (
                <div className="sched-hint">{t("sched.audio_disconnected")}</div>
              )}
            </div>
          )}

          {draft.trigger.type === "calendar" && (
            <div className="sched-when-col">
              <div className="sched-cal-grid">
                <Select
                  aria-label={t("sched.cal_edge_label")}
                  value={draft.trigger.edge}
                  options={[
                    { value: "start", label: t("sched.cal_edge_start") },
                    { value: "end", label: t("sched.cal_edge_end") },
                  ]}
                  onChange={(edge) =>
                    draft.trigger.type === "calendar" &&
                    updateTrigger({ ...draft.trigger, edge: edge as "start" | "end" })
                  }
                />
                <Select
                  aria-label={t("sched.cal_offset_label")}
                  value={String(draft.trigger.offsetMin)}
                  options={OFFSET_PRESETS.map((m) => ({ value: String(m), label: formatOffsetOption(m) }))}
                  onChange={(val) =>
                    draft.trigger.type === "calendar" &&
                    updateTrigger({
                      ...draft.trigger,
                      offsetMin: Math.max(MIN_CALENDAR_OFFSET, Math.min(MAX_CALENDAR_OFFSET, clampCalendarOffset(Number(val)))),
                    })
                  }
                />
              </div>
              <div className="sched-cal-extra">
                <input
                  type="text"
                  className="sched-input"
                  maxLength={80}
                  aria-label={t("sched.cal_match_label")}
                  placeholder={t("sched.cal_match_placeholder")}
                  value={draft.trigger.match ?? ""}
                  onChange={(e) =>
                    draft.trigger.type === "calendar" && updateTrigger({ ...draft.trigger, match: e.target.value })
                  }
                />
                <label className="sched-once-toggle">
                  <span>{t("sched.cal_once")}</span>
                  <Switch
                    checked={Boolean(draft.trigger.once)}
                    label={t("sched.cal_once")}
                    onChange={(once) =>
                      draft.trigger.type === "calendar" && updateTrigger({ ...draft.trigger, once: once || undefined })
                    }
                  />
                </label>
              </div>
              {!initialCalendarConnected && (
                <div className="sched-meta">
                  <span className="talk-status-dot" aria-hidden="true" />
                  <span>{`${t("sched.cal_not_connected")}. ${t("sched.cal_connect_hint")}`}</span>
                </div>
              )}
            </div>
          )}
        </div>

        {/* Part 2: WHAT TO DO (up to 5 steps) */}
        <div className="sched-section">
          <div className="sched-section-label">{t("sched.what_to_do")}</div>
          <div className="sched-steps">
            {draft.steps.map((step, idx) => {
              const missingThisApp =
                step.do === "open_app" && appIds !== null && step.app.trim() !== "" && !appIds.has(step.app);
              const kindOptions = STEP_KINDS.map((k) => ({
                value: k,
                label: t(`sched.step_kind.${k}` as Parameters<typeof t>[0]),
              }));
              const stepAppOptions =
                step.do === "open_app" && missingThisApp
                  ? [{ value: step.app, label: t("sched.app_missing", { app: step.app }) }, ...appOptions]
                  : appOptions;
              return (
                <div
                  key={idx}
                  className="sched-step-row"
                  ref={(node) => {
                    if (node) stepFocusRefs.current.set(idx, node);
                    else stepFocusRefs.current.delete(idx);
                  }}
                >
                  <span className="sched-step-num" aria-hidden="true">{`${idx + 1}.`}</span>
                  <div className="sched-step-fields">
                    <Select
                      aria-label={t("sched.what_to_do")}
                      value={step.do}
                      options={kindOptions}
                      onChange={(kind) => updateStep(idx, defaultStep(kind as AutomationStep["do"], apps, modes))}
                    />

                    {step.do === "open_app" && (
                      <Select
                        aria-label={t("sched.step_kind.open_app")}
                        placeholder={t("sched.app_placeholder")}
                        value={step.app}
                        options={stepAppOptions}
                        onChange={(app) => updateStep(idx, { do: "open_app", app })}
                      />
                    )}

                    {step.do === "mode" && (
                      <Select
                        aria-label={t("sched.step_kind.mode")}
                        placeholder={t("sched.mode_placeholder")}
                        value={step.modeId}
                        options={
                          !step.modeId || modeOptions.some((o) => o.value === step.modeId)
                            ? modeOptions
                            : [{ value: step.modeId, label: modeDeleted(step.modeId) ? t("sched.mode_deleted") : modeName(step.modeId) }, ...modeOptions]
                        }
                        onChange={(modeId) => updateStep(idx, { do: "mode", modeId })}
                      />
                    )}

                    {step.do === "music_play" && (
                      <span className="sched-hint sched-step-inline-hint">
                        {draft.trigger.type === "audio" ? t("sched.music_hint") : t("sched.music_hint_no_audio")}
                      </span>
                    )}

                    {step.do === "volume" && (
                      <div className="sched-volume-wrap">
                        <input
                          type="range"
                          className="sched-volume-range"
                          min={MIN_AUTOMATION_VOLUME}
                          max={MAX_AUTOMATION_VOLUME}
                          step={5}
                          aria-label={t("sched.step_kind.volume")}
                          value={clampVolume(step.level)}
                          onChange={(e) => updateStep(idx, { do: "volume", level: clampVolume(Number(e.target.value)) })}
                        />
                        <span className="sched-volume-val">{`${clampVolume(step.level)}\u00a0%`}</span>
                      </div>
                    )}

                    {step.do === "say" && (
                      <div className="sched-say-wrap">
                        <Select
                          aria-label={t("sched.step_kind.say")}
                          value={step.what}
                          options={[
                            { value: "weather", label: t("sched.say_kind.weather") },
                            { value: "brief", label: t("sched.say_kind.brief") },
                            { value: "text", label: t("sched.say_kind.text") },
                          ]}
                          onChange={(what) =>
                            updateStep(
                              idx,
                              what === "text"
                                ? { do: "say", what: "text", text: step.text ?? "" }
                                : { do: "say", what: what as "weather" | "brief" },
                            )
                          }
                        />
                        {step.what === "text" && (
                          <div className="sched-text-wrap">
                            <input
                              type="text"
                              className="sched-input"
                              maxLength={MAX_AUTOMATION_TEXT}
                              aria-label={t("sched.say_kind.text")}
                              placeholder={t("sched.text_placeholder")}
                              value={step.text ?? ""}
                              onChange={(e) => updateStep(idx, { do: "say", what: "text", text: e.target.value })}
                            />
                            <span className="sched-counter">{`${(step.text ?? "").length}/${MAX_AUTOMATION_TEXT}`}</span>
                          </div>
                        )}
                      </div>
                    )}

                    {step.do === "remind" && (
                      <div className="sched-text-wrap">
                        <input
                          type="text"
                          className="sched-input"
                          maxLength={MAX_AUTOMATION_TEXT}
                          aria-label={t("sched.step_kind.remind")}
                          placeholder={t("sched.text_placeholder")}
                          value={step.text}
                          onChange={(e) => updateStep(idx, { do: "remind", text: e.target.value })}
                        />
                        <span className="sched-counter">{`${step.text.length}/${MAX_AUTOMATION_TEXT}`}</span>
                      </div>
                    )}
                  </div>

                  <div className="sched-step-tools">
                    {draft.steps.length > 1 && (
                      <>
                        <button
                          type="button"
                          className="sched-icon-btn"
                          disabled={idx === 0}
                          aria-label={t("sched.move_up")}
                          title={t("sched.move_up")}
                          onClick={() => moveStep(idx, -1)}
                        >
                          <PhIcon name="caret-up" size={14} />
                        </button>
                        <button
                          type="button"
                          className="sched-icon-btn"
                          disabled={idx === draft.steps.length - 1}
                          aria-label={t("sched.move_down")}
                          title={t("sched.move_down")}
                          onClick={() => moveStep(idx, 1)}
                        >
                          <PhIcon name="caret-down" size={14} />
                        </button>
                        <button
                          type="button"
                          className="sched-icon-btn"
                          aria-label={t("sched.remove_step")}
                          title={t("sched.remove_step")}
                          onClick={() => removeStep(idx)}
                        >
                          <PhIcon name="x" size={14} />
                        </button>
                      </>
                    )}
                  </div>
                </div>
              );
            })}
          </div>

          <div className="sched-add-step-row">
            {draft.steps.length >= MAX_AUTOMATION_STEPS ? (
              <span className="sched-hint">{t("sched.step_limit")}</span>
            ) : (
              <button
                type="button"
                className="sched-text-btn"
                onClick={addStep}
              >
                <PhIcon name="plus" size={14} />
                <span>{t("sched.add_step")}</span>
              </button>
            )}
          </div>
        </div>

        {validationErrors.length > 0 && (
          <div className="sched-errors" role="alert">
            {validationErrors.map((err, i) => (
              <div key={i} className="sched-meta">
                <span className="talk-status-dot" aria-hidden="true" />
                <span>{errorMessage(err)}</span>
              </div>
            ))}
          </div>
        )}

        {/* Inline delete confirmation inside the row (Owner decision #5) */}
        {deleteConfirmOpen ? (
          <div className="sched-inline-prompt" role="alert">
            <span className="sched-inline-prompt-text">{t("sched.delete_confirm")}</span>
            <div className="sched-inline-prompt-actions">
              <Button variant="danger" disabled={isBusy} onClick={() => void deleteItem(currentId)}>
                {t("common.delete")}
              </Button>
              <Button onClick={() => setConfirmDeleteId(null)}>{t("common.cancel")}</Button>
            </div>
          </div>
        ) : (
          <div className="sched-editor-footer">
            <div className="sched-footer-left">
              {!isNew && (
                <button
                  type="button"
                  className="sched-text-btn"
                  disabled={isBusy}
                  onClick={() => setConfirmDeleteId(currentId)}
                >
                  <PhIcon name="trash" size={14} />
                  <span>{t("common.delete")}</span>
                </button>
              )}
            </div>
            <div className="sched-footer-right">
              {!isNew && (
                <button
                  type="button"
                  className="sched-text-btn"
                  disabled={isBusy || isRunning}
                  onClick={() => void runNow(currentId)}
                >
                  <PhIcon name="play" size={14} />
                  <span>{isRunning ? t("sched.testing") : t("sched.test_now")}</span>
                </button>
              )}
              <button type="button" className="sched-text-btn" disabled={isBusy} onClick={requestClose}>
                {t("common.cancel")}
              </button>
              <Button variant="primary" disabled={isBusy} onClick={() => void saveDraft()}>
                {t("common.save")}
              </Button>
            </div>
          </div>
        )}
      </div>
    );
  };

  const showEmpty = loaded && items.length === 0 && editingId !== "new";

  return (
    <div className="sched-page">
      {localError && <Banner kind="error">{localError}</Banner>}

      <div className="sched-toolbar">
        <Button onClick={() => requestNew()}>
          <PhIcon name="plus" size={14} />
          <span>{t("sched.new")}</span>
        </Button>
      </div>

      {showEmpty && (
        <div className="sched-empty-card">
          <div className="sched-empty-title">{t("sched.empty_title")}</div>
          <p className="sched-empty-subtitle">{t("sched.empty_subtitle")}</p>
          <div className="sched-examples">
            {(["morning", "headphones", "meeting"] as const).map((exId) => (
              <button
                key={exId}
                type="button"
                className="sched-example-row"
                onClick={() => onExampleClick(exId)}
              >
                <span className="sched-example-text">
                  {t(`sched.example_${exId}` as Parameters<typeof t>[0])}
                </span>
                <PhIcon name="plus" size={14} />
              </button>
            ))}
          </div>
        </div>
      )}

      {(items.length > 0 || editingId === "new") && (
        <div className="sched-card" role="list">
          {editingId === "new" && (
            <div className="sched-item is-editing" role="listitem">
              {renderEditor(true, "new")}
            </div>
          )}

          {items.map((item) => {
            const unsupported = isAutomationUnsupported(item);
            const missingApp = unsupported ? null : findMissingAppStep(item, appIds);
            const isEditing = editingId === item.id;
            const phrase = isEditing && draft
              ? formatAutomationPhrase(draft, { appName, modeName })
              : formatAutomationPhrase(item, { appName, modeName });
            const switchOn = !unsupported && !missingApp && item.on;

            return (
              <div
                key={item.id}
                role="listitem"
                className={`sched-item${isEditing ? " is-editing" : ""}${!switchOn ? " is-off" : ""}`}
              >
                <div className="sched-row">
                  <button
                    type="button"
                    className="sched-row-trigger"
                    disabled={unsupported}
                    aria-expanded={unsupported ? undefined : isEditing}
                    onClick={() => requestOpenRow(item)}
                  >
                    <span className="sched-phrase">{phrase}</span>
                    {renderInlineNote(item, missingApp)}
                  </button>

                  <div className="sched-row-right">
                    {missingApp && (
                      <Button onClick={() => requestOpenRow(item, missingApp.index)}>
                        {t("sched.choose")}
                      </Button>
                    )}
                    {renderLastResult(item, missingApp)}
                    <Switch
                      checked={switchOn}
                      disabled={unsupported || Boolean(missingApp) || busyId === item.id}
                      label={phrase}
                      onChange={(next) => void toggleEnabled(item, next)}
                    />
                  </div>
                </div>

                {isEditing && renderEditor(false, item.id)}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
