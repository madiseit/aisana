import { useState } from "react";
import { t } from "@aisana/shared";
import { call } from "../ipc";

/**
 * T73.6: a question of an agent (`ask_user`) is answered here, in its card.
 * Enter sends, Shift+Enter inserts a new line. Never auto-focuses.
 * There is no "yes": words (1-500 chars) or a refusal.
 */
export function AgentAnswer({ id, ask }: { id: string; ask?: string }) {
  const [text, setText] = useState("");
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submitAnswer = () => {
    const answer = text.trim();
    if (!answer || answer.length > 500 || sending) return;
    setSending(true);
    setError(null);
    void call("task_answer", { id, text: answer, ask }).then(
      () => {
        setText("");
      },
      (err) => {
        setError(err instanceof Error ? err.message : String(err));
      },
    ).finally(() => {
      setSending(false);
    });
  };

  const onSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    submitAnswer();
  };

  const onKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      submitAnswer();
    }
  };

  const decline = () => {
    setError(null);
    void call("voice_confirm", { id, yes: false, ask }).catch((err) => {
      setError(err instanceof Error ? err.message : String(err));
    });
  };

  return (
    <form className="talk-answer-form" onSubmit={onSubmit}>
      <textarea
        className="talk-answer-input"
        rows={2}
        value={text}
        maxLength={500}
        placeholder={t("talk.answer_placeholder")}
        aria-label={t("talk.answer_placeholder")}
        onChange={(e) => {
          setText(e.target.value);
          if (error) setError(null);
        }}
        onKeyDown={onKeyDown}
        disabled={sending}
      />
      <div className="talk-confirm-actions">
        <button type="submit" className="talk-btn-primary" disabled={!text.trim() || sending}>
          {t("talk.answer_send")}
        </button>
        <button type="button" className="talk-btn-text" disabled={sending} onClick={decline}>
          {t("talk.answer_decline")}
        </button>
      </div>
      {error && (
        <div className="talk-answer-error" role="alert">
          {error}
        </div>
      )}
    </form>
  );
}
