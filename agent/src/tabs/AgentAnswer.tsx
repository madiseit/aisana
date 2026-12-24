import { useState } from "react";
import { t } from "@aisana/shared";
import { call } from "../ipc";

/** T73.6: a question of an agent (`ask_user`) is answered here, in its card. There is no "yes": words or a refusal. */
export function AgentAnswer({ id }: { id: string }) {
  const [text, setText] = useState("");
  const send = (e: React.FormEvent) => {
    e.preventDefault();
    const answer = text.trim();
    if (answer) void call("task_answer", { id, text: answer }).catch(() => {});
  };
  return (
    <form className="talk-confirm-actions" onSubmit={send}>
      <input
        className="talk-answer-input"
        value={text}
        maxLength={500}
        placeholder={t("talk.answer_placeholder")}
        aria-label={t("talk.answer_placeholder")}
        onChange={(e) => setText(e.target.value)}
      />
      <button type="submit" className="talk-btn-primary" disabled={!text.trim()}>
        {t("talk.answer_send")}
      </button>
      <button type="button" className="talk-btn-text" onClick={() => void call("voice_confirm", { id, yes: false }).catch(() => {})}>
        {t("talk.answer_decline")}
      </button>
    </form>
  );
}
