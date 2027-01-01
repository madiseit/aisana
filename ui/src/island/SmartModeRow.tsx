import { useState } from "react";
import { t } from "@aisana/shared";

export type SmartModeUse = "off" | "chatgpt" | "claude";
export type SmartChatgptState = "signed_out" | "signing_in" | "ready" | "sign_again" | "refused";
export type SmartClaudeState = "missing" | "sign_in" | "ready";

const PROVIDER_NAMES = {
  chatgpt: "ChatGPT",
  claude: "Claude Code",
} as const;

export interface SmartModeRowProps {
  /** Active provider matching PROTOCOL §11 `SmartMode.use`. */
  use: SmartModeUse;
  /** ChatGPT connection state matching PROTOCOL §11 `SmartMode.chatgpt`. */
  chatgpt: SmartChatgptState;
  /** Claude Code state matching PROTOCOL §11 `SmartMode.claude`. */
  claude: SmartClaudeState;
  /** Hidden inside collapsed Advanced disclosure — never shown on the main row. */
  modelName?: string;
  effortLabel?: string;
  theme?: "dark" | "light";
  onToggle?: (enabled: boolean) => void;
  onSelectProvider?: (id: "chatgpt" | "claude") => void;
  onSignIn?: () => void;
  onSignInCancel?: () => void;
  onSignOut?: () => void;
}

/**
 * T80.5: calm Smart mode settings card aligned with PROTOCOL §11 `SmartMode`.
 * - Right of "Smart mode": clear on/off toggle switch.
 * - Single row per provider: ChatGPT has Sign in / Signing in… Cancel / Sign out / Sign in again.
 * - Claude Code has NO Sign in / Sign out — only status: Connected / Not installed / Sign in to Claude Code.
 * - Radio selection between connected providers.
 * - Model name and effort stay inside collapsed Advanced disclosure.
 */
export default function SmartModeRow({
  use,
  chatgpt,
  claude,
  modelName,
  effortLabel,
  theme = "dark",
  onToggle,
  onSelectProvider,
  onSignIn,
  onSignInCancel,
  onSignOut,
}: SmartModeRowProps) {
  const [advOpen, setAdvOpen] = useState(false);
  const showAdvanced = Boolean(modelName || effortLabel);
  const isOn = use !== "off";

  return (
    <div className="island100-card" data-theme={theme}>
      <div className="island100-setting-row">
        <div style={{ minWidth: 0 }}>
          <div className="island100-title">{t("smart.mode_title")}</div>
          <div className="island100-muted" style={{ marginTop: 2 }}>{t("smart.mode_desc")}</div>
        </div>
        <button
          type="button"
          role="switch"
          aria-checked={isOn}
          aria-label={t("smart.mode_title")}
          className={`island100-switch${isOn ? " is-on" : ""}`}
          onClick={() => onToggle?.(!isOn)}
        />
      </div>

      {/* ChatGPT row (supports Sign in / Signing in… Cancel / Sign out / Sign in again) */}
      <div className="island100-setting-row">
        <button
          type="button"
          role="radio"
          aria-checked={use === "chatgpt"}
          disabled={chatgpt !== "ready"}
          className={`island100-radio${use === "chatgpt" ? " is-selected" : ""}`}
          onClick={() => onSelectProvider?.("chatgpt")}
        >
          <span className="island100-radio-dot" aria-hidden="true" />
          <span>{PROVIDER_NAMES.chatgpt}</span>
        </button>

        {chatgpt === "signed_out" && (
          <button type="button" className="island100-btn is-soft" onClick={onSignIn}>
            {t("smart.sign_in")}
          </button>
        )}
        {chatgpt === "signing_in" && (
          <div style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
            <span className="island100-muted">{t("smart.chatgpt_signing_in")}</span>
            <button type="button" className="island100-btn" onClick={onSignInCancel}>
              {t("smart.consent_cancel")}
            </button>
          </div>
        )}
        {chatgpt === "ready" && (
          <div style={{ display: "inline-flex", alignItems: "center", gap: 10 }}>
            <span className="island100-muted" style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
              <span className={`island100-status-dot${use === "chatgpt" ? " is-accent" : ""}`} aria-hidden="true" />
              {t("smart.state_connected")}
            </span>
            <button type="button" className="island100-btn" onClick={onSignOut}>
              {t("smart.sign_out")}
            </button>
          </div>
        )}
        {chatgpt === "sign_again" && (
          <div style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
            <span className="island100-muted">{t("smart.chatgpt_sign_again")}</span>
            <button type="button" className="island100-btn is-soft" onClick={onSignIn}>
              {t("smart.sign_in")}
            </button>
          </div>
        )}
        {chatgpt === "refused" && (
          <div style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
            <span className="island100-muted">{t("smart.chatgpt_refused")}</span>
            <button type="button" className="island100-btn is-soft" onClick={onSignIn}>
              {t("smart.sign_in")}
            </button>
          </div>
        )}
      </div>

      {/* Claude Code row (status only — Aisana does not sign in or out of Claude Code) */}
      <div className="island100-setting-row">
        <button
          type="button"
          role="radio"
          aria-checked={use === "claude"}
          disabled={claude !== "ready"}
          className={`island100-radio${use === "claude" ? " is-selected" : ""}`}
          onClick={() => onSelectProvider?.("claude")}
        >
          <span className="island100-radio-dot" aria-hidden="true" />
          <span>{PROVIDER_NAMES.claude}</span>
        </button>

        <span className="island100-muted" style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
          {claude === "ready" && (
            <>
              <span className={`island100-status-dot${use === "claude" ? " is-accent" : ""}`} aria-hidden="true" />
              <span>{t("smart.state_connected")}</span>
            </>
          )}
          {claude === "missing" && <span>{t("smart.claude_missing")}</span>}
          {claude === "sign_in" && <span>{t("smart.claude_sign_in")}</span>}
        </span>
      </div>

      {showAdvanced && (
        <div className="island100-setting-row" style={{ flexDirection: "column", alignItems: "stretch", gap: 8 }}>
          <button
            type="button"
            className="island100-adv-trigger"
            aria-expanded={advOpen}
            onClick={() => setAdvOpen((v) => !v)}
          >
            <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" style={{ transform: advOpen ? "rotate(90deg)" : undefined }} aria-hidden="true">
              <polyline points="9 18 15 12 9 6" />
            </svg>
            <span>{t("smart.advanced_title")}</span>
          </button>
          {advOpen && (
            <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
              {modelName && (
                <div className="island100-setting-row" style={{ borderTop: 0, padding: "4px 0" }}>
                  <span className="island100-muted">{t("smart.model_label")}</span>
                  <span className="island100-muted" style={{ color: "var(--island-text)" }}>{modelName}</span>
                </div>
              )}
              {effortLabel && (
                <div className="island100-setting-row" style={{ padding: "4px 0" }}>
                  <span className="island100-muted">{t("smart.effort_label")}</span>
                  <span className="island100-muted" style={{ color: "var(--island-text)" }}>{effortLabel}</span>
                </div>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
