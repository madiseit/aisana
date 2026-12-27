import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Automation, AutomationDraft, AutomationOptions } from "@aisana/shared";

/** DATA_MODEL.md §25 command names; the handlers are in `commands.rs` (T75.4). */
export const AUTOMATION_COMMANDS = {
  get: "automations_get",
  upsert: "automation_upsert",
  delete: "automation_delete",
  runNow: "automation_run_now",
  options: "automation_options",
} as const;

export const SCHEDULES_ENABLED = true;

/** What the lists of the editor offer on this PC. */
export const loadScheduleOptions = () => invoke<AutomationOptions>(AUTOMATION_COMMANDS.options);

export interface SchedulesTransport {
  get(): Promise<Automation[]>;
  upsert(automation: AutomationDraft): Promise<Automation>;
  remove(id: string): Promise<void>;
  runNow(id: string): Promise<Automation>;
  /** Calls `listener` when the list changed on this PC; returns the way to stop. */
  onChanged?(listener: () => void): () => void;
}

/** Real Tauri transport speaking the exact §25 command contract. */
export const tauriSchedulesTransport: SchedulesTransport = {
  get: () => invoke<Automation[]>(AUTOMATION_COMMANDS.get),
  upsert: (automation) => invoke<Automation>(AUTOMATION_COMMANDS.upsert, { automation }),
  remove: (id) => invoke<void>(AUTOMATION_COMMANDS.delete, { id }),
  runNow: (id) => invoke<Automation>(AUTOMATION_COMMANDS.runNow, { id }),
  onChanged: (listener) => {
    let off: (() => void) | undefined;
    let over = false;
    void listen("automations_changed", listener).then((stop) => (over ? stop() : void (off = stop)), () => {});
    return () => {
      over = true;
      off?.();
    };
  },
};

/** Helper to build an in-memory transport for tests and headless screenshots. */
export function createMemorySchedulesTransport(
  initial: readonly Automation[] = [],
  opts?: { onRunNow?: (item: Automation) => Automation },
): SchedulesTransport {
  let items = initial.map((x) => structuredClone(x));
  let seq = 1;
  return {
    async get() {
      return items.map((x) => structuredClone(x));
    },
    async upsert(draft) {
      const nowIso = new Date().toISOString();
      if (draft.id) {
        const idx = items.findIndex((x) => x.id === draft.id);
        if (idx >= 0) {
          const updated: Automation = { ...items[idx]!, ...structuredClone(draft), id: draft.id };
          items = [...items.slice(0, idx), updated, ...items.slice(idx + 1)];
          return structuredClone(updated);
        }
      }
      const created: Automation = {
        ...structuredClone(draft),
        id: draft.id ?? `sched-mem-${seq++}`,
        createdAt: nowIso,
      };
      items = [created, ...items];
      return structuredClone(created);
    },
    async remove(id) {
      items = items.filter((x) => x.id !== id);
    },
    async runNow(id) {
      const idx = items.findIndex((x) => x.id === id);
      if (idx < 0) throw new Error("not_found");
      const current = items[idx]!;
      const next = opts?.onRunNow
        ? opts.onRunNow(structuredClone(current))
        : {
            ...current,
            last: { key: `run-${Date.now()}`, at: new Date().toISOString(), result: "done" as const },
          };
      items = [...items.slice(0, idx), next, ...items.slice(idx + 1)];
      return structuredClone(next);
    },
  };
}
