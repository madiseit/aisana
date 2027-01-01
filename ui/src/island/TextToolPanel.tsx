import { useEffect, useState, type KeyboardEvent, type ReactNode } from "react";
import { t, type TranslationKey } from "@aisana/shared";

export type TextToolAction = "translate" | "fix" | "shorter" | "politer" | "explain";
export type TextToolState = "empty" | "working" | "result" | "error" | "no_smart";

export const TEXT_TOOL_MAX_CHARS = 6000;
/** Show character counter only when approaching the 6000-character limit. */
export const TEXT_TOOL_COUNTER_THRESHOLD = 5400;

export interface TextToolLangOption {
  code: string;
  label: string;
}

export interface TextToolPanelProps {
  /** Session id matching PROTOCOL §11 `TextTool.id`. */
  id?: string;
  source: string;
  onSourceChange?: (next: string) => void;
  action?: TextToolAction;
  onActionChange?: (action: TextToolAction) => void;
  state: TextToolState;
  /** Target language code matching PROTOCOL §11 `TextTool.lang`. */
  targetLang: string;
  /** Language names in the current interface language (no declension needed after colon). */
  langOptions: readonly TextToolLangOption[];
  onTargetLangChange?: (code: string) => void;
  result?: string;
  errorText?: string;
  errorKey?: string;
  /** True only when the text came from an editable field (enables Replace). */
  canReplace?: boolean;
  /** Download size label when `state === "no_smart"` (e.g. "2.6 GB"). */
  downloadSize?: string;
  /** Optional untouched Aisana RingFace slot. */
  ringSlot?: ReactNode;
  theme?: "dark" | "light";
  onCopy?: (result: string) => void;
  onReplace?: (result: string) => void;
  onAnother?: () => void;
  onRetry?: () => void;
  onStop?: () => void;
  onDownloadSmart?: () => void;
  onClose?: () => void;
}

const ACTION_KEYS: { id: TextToolAction; key: TranslationKey }[] = [
  { id: "translate", key: "text.action_translate" },
  { id: "fix", key: "text.action_fix" },
  { id: "shorter", key: "text.action_shorter" },
  { id: "politer", key: "text.action_politer" },
  { id: "explain", key: "text.action_explain" },
];

/**
 * T79.2 Variant A: calm vertical Text panel on the island (props-only, not yet wired).
 * - Action row has only the 5 quiet actions (disabled when source is empty).
 * - Language picker lives on its own row above the result, visible only for Translate.
 * - Indeterminate progress bar while working (duration unknown) + clear >= 32 px Stop button.
 * - Character counter appears only near TEXT_TOOL_MAX_CHARS (6000).
 */
export default function TextToolPanel({
  source,
  onSourceChange,
  action,
  onActionChange,
  state,
  targetLang,
  langOptions,
  onTargetLangChange,
  result = "",
  errorText,
  canReplace = false,
  downloadSize = "2.6 GB",
  ringSlot,
  theme = "dark",
  onCopy,
  onReplace,
  onAnother,
  onRetry,
  onStop,
  onDownloadSmart,
  onClose,
}: TextToolPanelProps) {
  const [sourceExpanded, setSourceExpanded] = useState(false);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    setCopied(false);
  }, [result, state]);

  // The PC says `empty` while there is no result yet, also with the selected text in the field.
  const isEmpty = source.trim().length === 0;
  const showCounter = source.length >= TEXT_TOOL_COUNTER_THRESHOLD;
  const activeLangLabel = langOptions.find((l) => l.code === targetLang)?.label ?? targetLang;

  const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      if (state === "working" && onStop) onStop();
      else onClose?.();
    }
  };

  const handleCopy = () => {
    if (!result) return;
    onCopy?.(result);
    setCopied(true);
  };

  return (
    <div
      className="island100-panel"
      data-theme={theme}
      role="region"
      aria-label={t("text.source_label")}
      onKeyDown={handleKeyDown}
    >
      <div className="island100-row">
        {ringSlot && <div className="island100-ring-slot" aria-hidden="true">{ringSlot}</div>}
        <div className="island100-col">
          {state === "no_smart" ? (
            <>
              <div>
                <div className="island100-title">{t("text.no_smart_title")}</div>
                <div className="island100-muted" style={{ marginTop: 4 }}>{t("text.no_smart_sub")}</div>
              </div>
              <div className="island100-footer">
                <span className="island100-muted">{t("text.esc_close")}</span>
                <div className="island100-footer-actions">
                  <button type="button" className="island100-btn is-primary" onClick={onDownloadSmart}>
                    {t("text.download", { size: downloadSize })}
                  </button>
                </div>
              </div>
            </>
          ) : (
            <>
              <div className="island100-source-wrap">
                <textarea
                  className={`island100-source-input${isEmpty ? " is-empty" : ""}`}
                  style={sourceExpanded ? undefined : { overflow: "hidden" }}
                  rows={isEmpty ? 2 : sourceExpanded ? 6 : 2}
                  maxLength={TEXT_TOOL_MAX_CHARS}
                  value={source}
                  placeholder={t("text.empty_hint")}
                  aria-label={t("text.source_label")}
                  onChange={(e) => onSourceChange?.(e.target.value)}
                />
                {!isEmpty && source.length > 120 && (
                  <button
                    type="button"
                    className="island100-stop-btn"
                    style={{ background: "transparent", color: "var(--island-muted)" }}
                    aria-expanded={sourceExpanded}
                    aria-label={t(sourceExpanded ? "text.collapse_source" : "text.expand_source")}
                    title={t(sourceExpanded ? "text.collapse_source" : "text.expand_source")}
                    onClick={() => setSourceExpanded((v) => !v)}
                  >
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" style={{ transform: sourceExpanded ? "rotate(180deg)" : undefined }} aria-hidden="true">
                      <polyline points="6 9 12 15 18 9" />
                    </svg>
                  </button>
                )}
              </div>

              <div className="island100-actions" role="tablist" aria-label={t("text.result_label")}>
                {ACTION_KEYS.map(({ id, key }) => {
                  const active = action === id && !isEmpty;
                  return (
                    <button
                      key={id}
                      type="button"
                      role="tab"
                      aria-selected={active}
                      disabled={isEmpty}
                      className={`island100-action${active ? " is-active" : ""}`}
                      onClick={() => onActionChange?.(id)}
                    >
                      {t(key)}
                    </button>
                  );
                })}
              </div>

              {action === "translate" && !isEmpty && (
                <div className="island100-lang-row">
                  <select
                    className="island100-lang-select"
                    aria-label={t("text.translate_to", { lang: activeLangLabel })}
                    value={targetLang}
                    disabled={state === "working"}
                    onChange={(e) => onTargetLangChange?.(e.target.value)}
                  >
                    {langOptions.map((opt) => (
                      <option key={opt.code} value={opt.code}>
                        {t("text.translate_to", { lang: opt.label })}
                      </option>
                    ))}
                  </select>
                </div>
              )}

              {state === "working" && (
                <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                  <div className="island100-footer">
                    <span className="island100-result">{t("text.working")}</span>
                    <button
                      type="button"
                      className="island100-stop-btn"
                      aria-label={t("text.stop")}
                      title={t("text.stop")}
                      onClick={onStop}
                    >
                      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
                        <rect x="6" y="6" width="12" height="12" rx="2" />
                      </svg>
                      <span>{t("text.stop")}</span>
                    </button>
                  </div>
                  <div className="island100-progress" role="progressbar" aria-valuetext={t("text.working")}>
                    <div className="island100-progress-bar" />
                  </div>
                </div>
              )}

              {state === "result" && (
                <>
                  <div className="island100-result" aria-live="polite">{result}</div>
                  <div className="island100-footer">
                    <span className="island100-muted">
                      {showCounter ? `${source.length} / ${TEXT_TOOL_MAX_CHARS}` : t("text.esc_close")}
                    </span>
                    <div className="island100-footer-actions">
                      <button type="button" className="island100-btn" onClick={onAnother}>
                        {t("text.another")}
                      </button>
                      {canReplace && (
                        <button type="button" className="island100-btn is-soft" onClick={() => onReplace?.(result)}>
                          {t("text.replace")}
                        </button>
                      )}
                      <button type="button" className="island100-btn is-primary" onClick={handleCopy}>
                        {t(copied ? "text.copied" : "text.copy")}
                      </button>
                    </div>
                  </div>
                </>
              )}

              {state === "error" && (
                <>
                  <div className="island100-result" style={{ fontSize: 13 }} role="alert">
                    {errorText ?? t("text.error_generic")}
                  </div>
                  <div className="island100-footer">
                    <span className="island100-muted">
                      {showCounter ? `${source.length} / ${TEXT_TOOL_MAX_CHARS}` : t("text.esc_close")}
                    </span>
                    <div className="island100-footer-actions">
                      <button type="button" className="island100-btn is-soft" onClick={onRetry}>
                        {t("text.retry")}
                      </button>
                    </div>
                  </div>
                </>
              )}

              {isEmpty && (
                <div className="island100-footer">
                  <span className="island100-muted">{t("text.esc_close")}</span>
                  {showCounter && (
                    <span className="island100-counter">{source.length} / {TEXT_TOOL_MAX_CHARS}</span>
                  )}
                </div>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
