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
  return (
    <div onPointerDownCapture={onPointerDown} style={{ width: "min(560px, calc(var(--island-screen-w, 100vw) - 48px))", margin: "0 auto", display: "flex", justifyContent: "center" }}>
      {children}
    </div>
  );
}

/** The state of the smart mode and the cards of the tasks: both come as events. */
export function useSmartTasks() {
  const [mode, setMode] = useState<SmartMode | null>(null);
  const [card, setCard] = useState<TaskCard | null>(null);
  useEffect(() => {
    let live = true;
    const offs: (() => void)[] = [];
    const keep = (off: () => void) => (live ? offs.push(off) : off());
    call("smart_get").then((m) => live && setMode(m), () => {});
    void listen<SmartMode>("aisana://smart", (e) => live && setMode(e.payload)).then(keep, () => {});
    void listen<TaskCard>("task_changed", (e) => {
      if (live && e.payload.smart) setCard(e.payload);
    }).then(keep, () => {});
    return () => {
      live = false;
      offs.forEach((off) => off());
    };
  }, []);
  return { mode, card };
}

/** The state of the card of PROTOCOL 11 that the smart card of the island draws; `null`: it draws none. */
export function smartStatus(card: TaskCard): SmartTaskStatus | null {
  if (card.state === "working") return "running";
  if (card.state === "paused") return "paused";
  if (card.state === "done") return "done";
  if (card.state !== "failed") return null;
  if (card.replyKey?.startsWith("voice.reply.smart_limit")) return "limit";
  return card.replyKey === "voice.reply.smart_offline" ? "offline" : "failed";
}

export function smartSteps(card: TaskCard): SmartTaskStep[] {
  return card.steps.flatMap((step, i) =>
    step.state === "failed" || step.state === "skipped"
      ? []
      : [{ id: String(i), label: tVoice(step.key, step.args, step.label) ?? step.label ?? "", state: step.state === "running" ? ("current" as const) : step.state }],
  );
}

export function IslandSmartTask({ card, mode, theme, onClose }: { card: TaskCard; mode: SmartMode | null; theme: "light" | "dark"; onClose: () => void }) {
  const status = smartStatus(card);
  if (!status) return null;
  return (
    <Panel>
      <SmartTaskCard
        id={card.id}
        request={card.heard}
        status={status}
        steps={smartSteps(card)}
        summary={tVoice(card.replyKey, card.replyArgs, card.reply)}
        provider={mode?.use === "claude" ? "claude" : "chatgpt"}
        limitResetTime={card.replyArgs?.time}
        theme={theme}
        ringSlot={<RingFace state={status === "running" ? "think" : "idle"} variant="mini" size={40} theme={theme} />}
        onStop={() => void call("task_stop", { id: card.id }).catch(() => {})}
        onResume={() => void call("voice_confirm", { id: card.id, yes: true, ask: card.confirm?.ask }).catch(() => {})}
        onRefineSubmit={(text) => {
          // The task goes on in the window it worked in.
          keyboard(false);
          void call("task_refine", { id: card.id, text }).catch(() => {});
        }}
        onRetry={() => void call("voice_text", { text: card.heard }).catch(() => {})}
        onClose={onClose}
      />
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
