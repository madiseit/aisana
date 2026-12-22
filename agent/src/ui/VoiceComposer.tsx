import { useEffect, useRef, useState } from "react";
import { t, type FaceInfo } from "@aisana/shared";
import { RingFace, type RingState } from "@aisana/ui";
import { call, onVoiceDraft, onVoicePill } from "../ipc";
import PhIcon from "./PhIcon";

const HOLD_MS = 400;

export interface VoiceComposerProps {
  theme: "light" | "dark";
  face: FaceInfo | null;
  onSent?: (text: string) => void;
  placeholder?: string;
  /** Puts `text` into the input and focuses it without sending; a new `nonce` re-applies the same text. */
  prefill?: { text: string; nonce: number } | null;
}

/**
 * Shared capsule composer (DESIGN §14.14 & §14.15) used by Talk and Assistant.
 * - Tap orb: `voice_listen({ mode: "send" })`; partial words appear gray in the capsule.
 *   Clicking the text or pressing a key calls `voice_listen_stop({ id })` and keeps the text editable.
 * - Hold orb (>= 400 ms): `voice_listen({ mode: "draft" })`; release ends dictation and populates `draft`.
 * - Escape cancels active listening and clears partial text.
 */
export default function VoiceComposer({
  theme,
  face,
  onSent,
  placeholder,
  prefill,
}: VoiceComposerProps) {
  const [draft, setDraft] = useState("");
  const [sending, setSending] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [listenId, setListenId] = useState<string | null>(null);
  const [listenMode, setListenMode] = useState<"send" | "draft" | null>(null);
  const [partial, setPartial] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);
  const holdTimerRef = useRef<number | null>(null);
  const holdStartedRef = useRef(false);
  const listenIdRef = useRef<string | null>(null);
  const listenModeRef = useRef<"send" | "draft" | null>(null);
  const partialRef = useRef("");

  listenIdRef.current = listenId;
  listenModeRef.current = listenMode;
  partialRef.current = partial;

  useEffect(() => {
    if (!prefill) return;
    setDraft(prefill.text);
    setNotice(null);
    inputRef.current?.focus();
  }, [prefill]);

  useEffect(() => {
    if (!notice) return;
    const id = window.setTimeout(() => setNotice(null), 4000);
    return () => window.clearTimeout(id);
  }, [notice]);

  useEffect(() => {
    let live = true;
    let offPill: (() => void) | undefined;
    let offDraft: (() => void) | undefined;

    void onVoicePill((ev) => {
      if (!live) return;
      const curId = listenIdRef.current;
      if (ev.state === "listening") {
        if (curId && ev.id && ev.id !== curId) return;
        if (!curId && ev.id) {
          setListenId(ev.id);
          setListenMode((m) => m ?? "send");
        }
        if (typeof ev.heard === "string") setPartial(ev.heard);
        return;
      }
      if (curId && (!ev.id || ev.id === curId)) {
        if (listenModeRef.current === "send" && ev.state !== "idle") {
          // Request progressed in send mode (auto-sent after pause) — clear capsule.
          setListenId(null);
          setListenMode(null);
          setPartial("");
        }
      }
    }).then((fn) => (live ? (offPill = fn) : fn()), () => {});

    void onVoiceDraft((ev) => {
      if (!live) return;
      const curId = listenIdRef.current;
      if (curId && ev.id && ev.id !== curId) return;
      setListenId(null);
      setListenMode(null);
      setPartial("");
      if (ev.text.trim().length > 0) {
        setDraft(ev.text);
        inputRef.current?.focus();
      }
    }).then((fn) => (live ? (offDraft = fn) : fn()), () => {});

    return () => {
      live = false;
      offPill?.();
      offDraft?.();
      if (holdTimerRef.current !== null) window.clearTimeout(holdTimerRef.current);
    };
  }, []);

  const isListening = listenId !== null;
  const shownValue = isListening ? partial : draft;
  const typing = !isListening && draft.trim().length > 0;
  const ringState: RingState = isListening ? "listen" : (face?.state ?? "idle");

  const startListening = async (mode: "send" | "draft") => {
    setNotice(null);
    setPartial("");
    try {
      const res = await call("voice_listen", { mode });
      if (res?.id) {
        setListenId(res.id);
        setListenMode(mode);
      }
    } catch (err) {
      const raw = err instanceof Error ? err.message : String(err);
      setNotice(raw.includes("busy") ? t("talk.error_busy") : raw);
    }
  };

  const stopToDraft = () => {
    const id = listenIdRef.current;
    if (!id) return;
    const keepText = partialRef.current.trim();
    setListenId(null);
    setListenMode(null);
    setPartial("");
    if (keepText) setDraft(keepText);
    void call("voice_listen_stop", { id }).catch(() => {});
    inputRef.current?.focus();
  };

  const cancelListening = () => {
    const id = listenIdRef.current;
    if (!id) return;
    setListenId(null);
    setListenMode(null);
    setPartial("");
    void call("voice_listen_stop", { id }).catch(() => {});
  };

  const onOrbPointerDown = () => {
    if (isListening) return;
    holdStartedRef.current = false;
    if (holdTimerRef.current !== null) window.clearTimeout(holdTimerRef.current);
    holdTimerRef.current = window.setTimeout(() => {
      holdTimerRef.current = null;
      holdStartedRef.current = true;
      void startListening("draft");
    }, HOLD_MS);
  };

  const onOrbPointerUp = () => {
    if (holdTimerRef.current !== null) {
      window.clearTimeout(holdTimerRef.current);
      holdTimerRef.current = null;
    }
    if (holdStartedRef.current) {
      holdStartedRef.current = false;
      const id = listenIdRef.current;
      if (id) void call("voice_listen_stop", { id }).catch(() => {});
      return;
    }
    if (isListening) {
      cancelListening();
    } else {
      void startListening("send");
    }
  };

  const onOrbPointerCancel = () => {
    if (holdTimerRef.current !== null) {
      window.clearTimeout(holdTimerRef.current);
      holdTimerRef.current = null;
    }
    if (holdStartedRef.current) {
      holdStartedRef.current = false;
      const id = listenIdRef.current;
      if (id) void call("voice_listen_stop", { id }).catch(() => {});
    }
  };

  const onInputKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (!isListening) return;
    if (e.key === "Escape") {
      e.preventDefault();
      cancelListening();
      return;
    }
    if (e.key.length === 1 || e.key === "Backspace" || e.key === "Delete" || e.key === "Enter") {
      stopToDraft();
    }
  };

  const submitText = async (e: React.FormEvent) => {
    e.preventDefault();
    if (isListening) {
      stopToDraft();
      return;
    }
    const text = draft.trim();
    if (!text || sending) return;
    setSending(true);
    setNotice(null);
    try {
      await call("voice_text", { text });
      setDraft("");
      onSent?.(text);
    } catch (err) {
      const raw = err instanceof Error ? err.message : String(err);
      setNotice(raw.includes("busy") ? t("talk.error_busy") : raw);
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
          className={isListening ? "talk-composer-input is-listening-live" : "talk-composer-input"}
          value={shownValue}
          disabled={sending}
          onClick={() => {
            if (isListening && listenMode === "send") stopToDraft();
          }}
          onKeyDown={onInputKeyDown}
          onChange={(e) => {
            if (isListening) {
              stopToDraft();
              setDraft(e.target.value);
              return;
            }
            setDraft(e.target.value);
            if (notice) setNotice(null);
          }}
          placeholder={isListening ? t("voice.listening") : (placeholder ?? t("talk.input_placeholder"))}
          aria-label={placeholder ?? t("talk.input_placeholder")}
        />
        {isListening && (
          <span className="talk-composer-esc" aria-hidden="true">
            {t("talk.esc_cancel")}
          </span>
        )}
        <div className="talk-composer-slot">
          <button
            type="button"
            className={`talk-composer-orb${typing ? " is-hidden" : ""}`}
            aria-label={t("talk.orb_tooltip")}
            title={t("talk.orb_tooltip")}
            tabIndex={typing ? -1 : 0}
            onPointerDown={onOrbPointerDown}
            onPointerUp={onOrbPointerUp}
            onPointerLeave={onOrbPointerCancel}
            onPointerCancel={onOrbPointerCancel}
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
