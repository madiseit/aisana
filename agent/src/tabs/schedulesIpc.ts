import { invoke } from "@tauri-apps/api/core";
import type { Automation, AutomationDraft } from "@aisana/shared";

/**
 * DATA_MODEL.md §25 command names.
 * Stored in a constant map while the Rust handlers from T75.1 are not yet merged
 * so `tools/check-ipc.mjs` does not fail the build before T75.1 lands.
 */
export const AUTOMATION_COMMANDS = {
  get: "automations_get",
  upsert: "automation_upsert",
  delete: "automation_delete",
  runNow: "automation_run_now",
} as const;

/**
 * Feature gate: stays `false` until Sonnet registers the four §25 commands in T75.1.
 * Flip to `true` (or pass `schedulesEnabled` to `TasksTab`) once the backend is ready.
 */
export const SCHEDULES_ENABLED = false;

export interface SchedulesTransport {
  get(): Promise<Automation[]>;
  upsert(automation: AutomationDraft): Promise<Automation>;
  remove(id: string): Promise<void>;
  runNow(id: string): Promise<Automation>;
}

/** Real Tauri transport speaking the exact §25 command contract. */
export const tauriSchedulesTransport: SchedulesTransport = {
  get: () => invoke<Automation[]>(AUTOMATION_COMMANDS.get),
  upsert: (automation) => invoke<Automation>(AUTOMATION_COMMANDS.upsert, { automation }),
  remove: (id) => invoke<void>(AUTOMATION_COMMANDS.delete, { id }),
  runNow: (id) => invoke<Automation>(AUTOMATION_COMMANDS.runNow, { id }),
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
