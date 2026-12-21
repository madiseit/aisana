import { useEffect, useRef, useState } from "react";
import { t, type FaceInfo } from "@aisana/shared";
import { RingFace, type RingState } from "@aisana/ui";
import { call } from "../ipc";
import PhIcon from "./PhIcon";

export interface VoiceComposerProps {
  theme: "light" | "dark";
  face: FaceInfo | null;
  onSent?: (text: string) => void;
  /** Optional hook for orb click (replaced with live dictation in T72.7). */
  onOrbClick?: () => void;
  placeholder?: string;
}

/**
 * Shared capsule composer (DESIGN §14.14) used by Talk and Assistant.
 * Height 52 px, radius 26 px, no nested border; orb smoothly swaps to Send when typing.
 */
export default function VoiceComposer({
  theme,
  face,
  onSent,
  onOrbClick,
  placeholder,
}: VoiceComposerProps) {
  const [draft, setDraft] = useState("");
  const [sending, setSending] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!notice) return;
    const id = window.setTimeout(() => setNotice(null), 4000);
    return () => window.clearTimeout(id);
  }, [notice]);

  const typing = draft.trim().length > 0;
  const ringState: RingState = face?.state ?? "idle";

  const triggerSpeak = async () => {
    if (onOrbClick) {
      onOrbClick();
      return;
    }
    setNotice(null);
    try {
      await call("voice_listen");
    } catch (err) {
      setNotice(err instanceof Error ? err.message : String(err));
    }
  };

  const submitText = async (e: React.FormEvent) => {
    e.preventDefault();
    const text = draft.trim();
    if (!text || sending) return;
    setSending(true);
    setNotice(null);
    try {
      await call("voice_text", { text });
      setDraft("");
      onSent?.(text);
    } catch (err) {
      setNotice(err instanceof Error ? err.message : String(err));
    } finally {
      setSending(false);
      inputRef.current?.focus();
    }
  };

  return (
    <div className="talk-composer-wrap">
      <form className="talk-composer" onSubmit={(e) => void submitText(e)}>
        <input
          ref={inputRef}
          type="text"
          className="talk-composer-input"
          value={draft}
          disabled={sending}
          onChange={(e) => {
            setDraft(e.target.value);
            if (notice) setNotice(null);
          }}
          placeholder={placeholder ?? t("talk.input_placeholder")}
          aria-label={placeholder ?? t("talk.input_placeholder")}
        />
        <div className="talk-composer-slot">
          <button
            type="button"
            className={`talk-composer-orb${typing ? " is-hidden" : ""}`}
            aria-label={t("talk.orb_tooltip")}
            title={t("talk.orb_tooltip")}
            tabIndex={typing ? -1 : 0}
            onClick={() => void triggerSpeak()}
          >
            <RingFace
              state={ringState}
              variant="mini"
              theme={theme}
              size={32}
              progress={face?.progress}
              level={face?.level}
            />
          </button>
          <button
            type="submit"
            className={`talk-composer-send${typing ? " is-visible" : ""}`}
            aria-label={t("talk.btn_send")}
            title={t("talk.btn_send")}
            disabled={sending}
            tabIndex={typing ? 0 : -1}
          >
            <PhIcon name="arrow-up" size={16} />
          </button>
        </div>
      </form>
      {notice && (
        <p className="talk-composer-notice" role="status">
          {notice}
        </p>
      )}
    </div>
  );
}
