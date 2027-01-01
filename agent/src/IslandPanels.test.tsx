import { describe, expect, test } from "vitest";
import { renderToString } from "react-dom/server";
import { t, type TaskCard } from "@aisana/shared";
import { IslandSmartTask, lineMs, smartStatus, smartSummary } from "./IslandPanels";

const card = (more: Partial<TaskCard>): TaskCard => ({ id: "1", source: "voice", heard: "fill the form", state: "working", steps: [], smart: true, startedAt: 0, ...more });
const drawn = (c: TaskCard) => renderToString(<IslandSmartTask card={c} mode={null} theme="dark" pointer={false} onClose={() => {}} />);

describe("the line of a smart task (T80.9)", () => {
  test("a question stays in the panel of questions: the line draws nothing, and no 'Send' of its own", () => {
    for (const key of ["voice.confirm.screen_enter_form", "voice.confirm.screen_press", "voice.confirm.chat_send"]) {
      const asks = card({ state: "confirm", confirm: { ask: "a", key, physicalOnly: true } });
      expect(smartStatus(asks)).toBeNull();
      expect(drawn(asks)).toBe("");
    }
  });

  test("'Retry' only when the agent says a repeat is safe", () => {
    const failed = card({ state: "failed", replyKey: "voice.reply.smart_short_failed", reply: "It did not work", done: "Typed the name." });
    expect(drawn(failed)).not.toContain(`aria-label="${t("text.retry")}"`);
    expect(drawn({ ...failed, retry: true })).toContain(`aria-label="${t("text.retry")}"`);
  });

  test("the line is centered in a window narrower than its wrapper, not pushed out of it", () => {
    const done = card({ state: "done", replyKey: "voice.reply.smart_say", replyArgs: { text: "391" }, reply: "391" });
    expect(drawn(done)).toMatch(/^<div style="display:flex;justify-content:center"><div style="flex:none;width:min\(560px/);
  });

  test("the times of DESIGN §14 p.20", () => {
    expect(lineMs("done", "")).toBe(1500);
    expect(lineMs("done", "391")).toBe(5000);
    expect(lineMs("done", "one line\nand another")).toBe(12000);
    expect(lineMs("failed", "It did not work")).toBe(8000);
    for (const status of ["running", "paused"] as const) expect(lineMs(status, "")).toBeNull();
    // Done without an answer is a check mark, not a word.
    expect(smartSummary(card({ state: "done", replyKey: "voice.reply.smart_done", reply: "Done" }))).toBe("");
    expect(smartSummary(card({ state: "done", replyKey: "voice.reply.smart_say", replyArgs: { text: "391" }, reply: "391" }))).toBe("391");
  });

  test("no internet keeps its own look", () => {
    expect(smartStatus(card({ state: "failed", replyKey: "voice.reply.smart_short_offline" }))).toBe("offline");
    expect(smartStatus(card({ state: "failed", replyKey: "voice.reply.smart_limit_until" }))).toBe("limit");
  });
});
