import { useEffect, useRef, useState, type PointerEvent, type ReactNode } from "react";
import { getLanguage, LANGUAGES, t, tVoice, type SmartMode, type TaskCard, type TextTool } from "@aisana/shared";
import { RingFace, SmartTaskCard, TextToolPanel, type SmartTaskStatus, type SmartTaskStep, type TextToolAction } from "@aisana/ui";
import { call, listen } from "./ipc";

/** T79.3: the island takes the keyboard while a field of a panel is typed into; `false` gives it back. */
const keyboard = (on: boolean) => void call("island_keyboard", { on }).catch(() => {});

/** The wrapper of a panel: as wide as the screen allows (never bound to the window that follows it). */
function Panel({ children }: { children: ReactNode }) {
  // A click on a field asks for the keyboard: the window never takes it by itself.
  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    const field = (e.target as HTMLElement).closest<HTMLElement>("textarea, input");
    if (!field) return;
    keyboard(true);
    window.setTimeout(() => field.focus(), 60);
  };
  useEffect(() => {
    const away = () => keyboard(false);
    window.addEventListener("blur", away);
    return () => {
      window.removeEventListener("blur", away);
      keyboard(false);
    };
  }, []);
  // The window is often narrower than the wrapper (a line of a task is short): a flex parent centers what overflows on
  // both sides, while `margin: 0 auto` would pin it to the left and push the line out of the window.
  return (
    <div style={{ display: "flex", justifyContent: "center" }}>
      <div onPointerDownCapture={onPointerDown} style={{ flex: "none", width: "min(560px, calc(var(--island-screen-w, 100vw) - 48px))", display: "flex", justifyContent: "center" }}>
        {children}
      </div>
    </div>
  );
}

/** The state of the smart mode: it comes as an event. The cards of the tasks come with the state of the island. */
export function useSmartMode() {
  const [mode, setMode] = useState<SmartMode | null>(null);
  useEffect(() => {
    let live = true;
    let off: (() => void) | undefined;
    call("smart_get").then((m) => live && setMode(m), () => {});
    void listen<SmartMode>("aisana://smart", (e) => live && setMode(e.payload)).then((fn) => (live ? (off = fn) : fn()), () => {});
    return () => {
      live = false;
      off?.();
    };
  }, []);
  return mode;
}

/** The state of the card of PROTOCOL 11 that the smart card of the island draws; `null`: it draws none. */
export function smartStatus(card: TaskCard): SmartTaskStatus | null {
  if (card.state === "working") return "running";
  if (card.state === "paused") return "paused";
  if (card.state === "done") return "done";
  // A question is not drawn by this card: the panel of questions of the island shows it (T80.9).
  if (card.state !== "failed") return null;
  if (card.replyKey?.startsWith("voice.reply.smart_limit")) return "limit";
  return card.replyKey === "voice.reply.smart_short_offline" ? "offline" : "failed";
}

/** What the line of an ended task says; "done" without an answer is a check mark. */
export function smartSummary(card: TaskCard): string {
  if (card.replyKey === "voice.reply.smart_done") return "";
  return tVoice(card.replyKey, card.replyArgs, card.reply) ?? "";
}

/** DESIGN §14 p.20: how long the line of a task that ended stays, in ms; `null`: as long as the task. */
export function lineMs(status: SmartTaskStatus, summary: string): number | null {
  if (status === "done") return !summary ? 1500 : summary.includes("\n") || summary.length > 44 ? 12000 : 5000;
  return status === "failed" || status === "offline" || status === "limit" ? 8000 : null;
}

/** How long after the mouse has left an open card closes (DESIGN §14 p.20). */
const CLOSE_MS = 400;

export function smartSteps(card: TaskCard): SmartTaskStep[] {
  return card.steps.flatMap((step, i) =>
    step.state === "failed" || step.state === "skipped"
      ? []
      : [{ id: String(i), label: tVoice(step.key, step.args, step.label) ?? step.label ?? "", state: step.state === "running" ? ("current" as const) : step.state }],
  );
}

interface SmartTaskProps {
  card: TaskCard;
  mode: SmartMode | null;
  theme: "light" | "dark";
  /** Whether the mouse is over the line, as the agent sees it. */
  pointer: boolean;
  /** The line is closed, or its time is up. */
  onClose: () => void;
}

export function IslandSmartTask({ card, mode, theme, pointer, onClose }: SmartTaskProps) {
  const status = smartStatus(card);
  const summary = smartSummary(card);
  const [expanded, setExpanded] = useState(false);
  const [typing, setTyping] = useState(false);
  const close = useRef(onClose);
  close.current = onClose;
  const held = pointer || expanded || typing;

  // The mouse that leaves through a see-through part of the window is not told to the page: the agent says it.
  const was = useRef(pointer);
  useEffect(() => {
    const left = was.current && !pointer;
    was.current = pointer;
    if (!left || typing) return;
    const timer = window.setTimeout(() => setExpanded(false), CLOSE_MS);
    return () => window.clearTimeout(timer);
  }, [pointer, typing]);

  // The line of a task that ended goes by itself; the mouse over it and an open card hold it.
  useEffect(() => {
    const ms = status && lineMs(status, summary);
    if (!ms || held) return;
    const timer = window.setTimeout(() => close.current(), ms);
    return () => window.clearTimeout(timer);
  }, [card.id, status, summary, held]);

  if (!status) return null;
  const field = (target: EventTarget) => (target as HTMLElement).matches?.("input, textarea");
  return (
    <Panel>
      <div style={{ display: "contents" }} onFocus={(e) => field(e.target) && setTyping(true)} onBlur={(e) => field(e.target) && setTyping(false)}>
      <SmartTaskCard
        id={card.id}
        request={card.heard}
        status={status}
        steps={smartSteps(card)}
        summary={summary}
        doneSummary={card.done}
        canRetry={!!card.retry}
        expanded={expanded}
        onExpandedChange={setExpanded}
        provider={mode?.use === "claude" ? "claude" : "chatgpt"}
        limitResetTime={card.replyArgs?.time}
        theme={theme}
        ringSlot={<RingFace state={status === "running" ? "think" : "idle"} variant="mini" size={expanded ? 40 : 28} theme={theme} />}
        onStop={() => void call("task_stop", { id: card.id }).catch(() => {})}
        onResume={() => void call("voice_confirm", { id: card.id, yes: true, ask: card.confirm?.ask }).catch(() => {})}
        onRefineSubmit={(text) => {
          // The task goes on in the window it worked in.
          keyboard(false);
          void call("task_refine", { id: card.id, text }).catch(() => {});
        }}
        onRetry={() => void call("voice_text", { text: card.heard }).catch(() => {})}
        onClose={() => {
          keyboard(false);
          onClose();
        }}
      />
      </div>
    </Panel>
  );
}

/** The "Text" window as the agent holds it; `null`: closed. Asking for it also tells the agent that the island shows it. */
export function useTextTool() {
  const [tool, setTool] = useState<TextTool | null>(null);
  useEffect(() => {
    let live = true;
    let off: (() => void) | undefined;
    let told = false;
    void listen<TextTool | null>("aisana://text_tool", (e) => {
      told = true;
      if (live) setTool(e.payload);
    }).then((fn) => {
      if (live) off = fn;
      else fn();
    }, () => {});
    call("text_tool_get").then((now) => live && !told && setTool(now), () => {});
    return () => {
      live = false;
      off?.();
    };
  }, []);
  return tool;
}

export function IslandTextTool({ tool, theme }: { tool: TextTool; theme: "light" | "dark" }) {
  const [source, setSource] = useState(tool.source);
  const [downloadGb, setDownloadGb] = useState<number | null>(null);
  const edited = useRef(false);
  useEffect(() => {
    setSource(tool.source);
    edited.current = false;
  }, [tool.id, tool.source]);
  // A window that has just opened takes the keyboard: Esc closes it, and the focus goes back where it was.
  useEffect(() => keyboard(true), [tool.id]);
  useEffect(() => {
    if (tool.state !== "no_smart") return;
    call("voice_status").then((s) => setDownloadGb(s.smart.leftBytes / 1e9), () => {});
  }, [tool.state]);

  const ui = getLanguage();
  const names = new Intl.DisplayNames([ui], { type: "language" });
  const langOptions = LANGUAGES.map((code) => ({ code, label: names.of(code) ?? code }));
  const run = (action: TextToolAction, lang?: string) =>
    void call("text_tool_run", {
      id: tool.id,
      action,
      lang: action === "translate" ? lang : undefined,
      source: edited.current ? source : undefined,
    }).catch(() => {});
  const again = () => tool.action && run(tool.action, tool.lang);

  return (
    <Panel>
      <TextToolPanel
        id={tool.id}
        source={source}
        onSourceChange={(next) => {
          edited.current = true;
          setSource(next);
        }}
        action={tool.action}
        onActionChange={(action) => run(action, tool.lang)}
        state={tool.state}
        targetLang={tool.lang ?? ui}
        langOptions={langOptions}
        onTargetLangChange={(code) => run("translate", code)}
        result={tool.result}
        errorText={tool.errorKey ? tVoice(tool.errorKey, undefined, undefined) : undefined}
        canReplace={tool.canReplace}
        downloadSize={downloadGb ? `${downloadGb.toFixed(1)} GB` : undefined}
        theme={theme}
        ringSlot={<RingFace state={tool.state === "working" ? "think" : "idle"} variant="mini" size={40} theme={theme} />}
        onCopy={() => void call("text_tool_copy", { id: tool.id }).catch(() => {})}
        onReplace={() => void call("text_tool_replace", { id: tool.id }).catch(() => {})}
        onAnother={again}
        onRetry={again}
        onStop={() => void call("text_tool_stop", { id: tool.id }).catch(() => {})}
        onDownloadSmart={() => void call("voice_smart_download").catch(() => {})}
        onClose={() => {
          void call("text_tool_close", { id: tool.id }).catch(() => {});
          keyboard(false);
        }}
      />
    </Panel>
  );
}
