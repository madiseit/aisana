import { t, tVoice, type TaskCard } from "@aisana/shared";

const TOOL_NAME_RE =
  /^(read_window|screenshot|click_xy|click|type_text|press_key|scroll|open_app|wait|ask_user)(?:\((.*)\)|\s+(.*))?$/i;

function unquote(raw: string): string {
  const s = raw.trim();
  if (
    s.length >= 2 &&
    ((s.startsWith("«") && s.endsWith("»")) ||
      (s.startsWith("“") && s.endsWith("”")) ||
      (s.startsWith('"') && s.endsWith('"')) ||
      (s.startsWith("'") && s.endsWith("'")))
  ) {
    return s.slice(1, -1).trim();
  }
  return s;
}

/**
 * Translates raw MCP tool names (e.g. `read_window`, `click_xy`, `type_text ...`)
 * into localized human labels. Never returns text typed by `type_text`.
 */
export function translateToolText(raw: string | undefined): string | undefined {
  if (!raw) return undefined;
  const trimmed = raw.trim();
  const match = trimmed.match(TOOL_NAME_RE);
  if (!match) return undefined;
  const tool = match[1]!.toLowerCase();
  const argRaw = match[2] ?? match[3] ?? "";
  const arg = argRaw ? unquote(argRaw) : "";

  switch (tool) {
    case "read_window":
      return t("voice.step.agent_read");
    case "screenshot":
      return t("voice.step.agent_shot");
    case "click":
    case "click_xy": {
      if (arg && !/^\d+[\s,]+\d+$/.test(arg) && !/^snapshot\b/i.test(arg)) {
        return t("voice.step.agent_click_target", { target: arg });
      }
      return t("voice.step.agent_click");
    }
    case "type_text":
      // Never show the text typed by the agent.
      return t("voice.step.agent_type");
    case "press_key":
      return arg ? t("voice.step.agent_key", { key: arg }) : t("voice.step.agent_click");
    case "scroll":
      return t("voice.step.agent_scroll");
    case "open_app":
      return arg ? t("voice.step.agent_open", { name: arg }) : t("voice.step.agent_open", { name: "" }).trim();
    case "wait":
      return t("voice.step.agent_wait");
    case "ask_user":
      return t("voice.step.agent_ask");
    default:
      return undefined;
  }
}

/**
 * Display title for a TaskCard. For an agent's first consent card, uses
 * "Screen access" so the permission question sits cleanly underneath.
 * Also maps raw technical tool names if they ever arrive in `heard`.
 */
export function formatTaskCardTitle(card: TaskCard): string {
  if (card.source === "agent") {
    // T73.7: the title never repeats the name of the agent, "via ..." says it already.
    if (card.confirm?.answer) return t("talk.agent_question_title");
    if (card.confirm?.key === "voice.confirm.agent_screen") {
      return t("talk.agent_screen_access_title");
    }
    const translated = translateToolText(card.heard);
    if (translated) return translated;
    return t("talk.agent_work_title");
  }
  return card.heard;
}

/**
 * Display label for a TaskCard step. Maps `voice.step.agent_*` through `tVoice`,
 * adds target quoting for clicks when provided, strips any typed text for `type_text`,
 * and translates raw technical tool names in `step.label`.
 */
export function formatTaskStepLabel(step: TaskCard["steps"][number]): string {
  if (step.key === "voice.step.agent_type") {
    return t("voice.step.agent_type");
  }
  if (step.key === "voice.step.agent_click") {
    const target = (step.args?.target ?? step.args?.what ?? step.args?.name ?? "").trim();
    if (target) return t("voice.step.agent_click_target", { target });
    const fromLabel = translateToolText(step.label);
    if (fromLabel) return fromLabel;
    return t("voice.step.agent_click");
  }
  const translatedLabel = translateToolText(step.label);
  if (translatedLabel && !step.key) return translatedLabel;
  return tVoice(step.key, step.args, translatedLabel ?? step.label) ?? "";
}
