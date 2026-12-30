import { useState } from "react";
import { t } from "@aisana/shared";

export type SmartProviderId = "off" | "chatgpt" | "claude";

const PROVIDER_NAMES: Record<Exclude<SmartProviderId, "off">, string> = {
  chatgpt: "ChatGPT",
  claude: "Claude Code",
};

export interface SmartProviderState {
  id: Exclude<SmartProviderId, "off">;
  connected: boolean;
}

export interface SmartModeRowProps {
  active: SmartProviderId;
  providers: readonly SmartProviderState[];
  /** Hidden inside collapsed Advanced disclosure — never shown on the main row. */
  modelName?: string;
  effortLabel?: string;
  theme?: "dark" | "light";
  onSelectProvider?: (id: SmartProviderId) => void;
  onSignIn?: (id: Exclude<SmartProviderId, "off">) => void;
  onSignOut?: (id: Exclude<SmartProviderId, "off">) => void;
}

/**
 * T80.5: calm Smart mode settings card (props-only, not yet wired).
 * - One row per provider: name on the left, status or Sign in button on the right (no repetition).
 * - Model name and effort live only inside the collapsed Advanced disclosure.
 */
export default function SmartModeRow({
  active,
  providers,
  modelName,
  effortLabel,
  theme = "dark",
  onSelectProvider,
  onSignIn,
  onSignOut,
}: SmartModeRowProps) {
  const [advOpen, setAdvOpen] = useState(false);
  const showAdvanced = Boolean(modelName || effortLabel);

  return (
    <div className="island100-card" data-theme={theme}>
      <div className="island100-setting-row">
        <div style={{ minWidth: 0 }}>
          <div className="island100-title">{t("smart.mode_title")}</div>
          <div className="island100-muted" style={{ marginTop: 2 }}>{t("smart.mode_desc")}</div>
        </div>
        <div style={{ display: "inline-flex", alignItems: "center", gap: 6, flex: "none" }}>
          <span className={`island100-status-dot${active !== "off" ? " is-accent" : ""}`} aria-hidden="true" />
          <span className="island100-muted">
            {active === "off"
              ? t("smart.state_off")
              : PROVIDER_NAMES[active]}
          </span>
        </div>
      </div>

      {providers.map((p) => {
        const name = PROVIDER_NAMES[p.id];
        const isCurrent = active === p.id;
        return (
          <div key={p.id} className="island100-setting-row">
            <button
              type="button"
              className="island100-btn"
              style={{
                padding: "0 4px",
                color: isCurrent ? "var(--island-text)" : "var(--island-muted)",
                fontWeight: isCurrent ? 600 : 400,
              }}
              aria-pressed={isCurrent}
              onClick={() => onSelectProvider?.(isCurrent ? "off" : p.id)}
            >
              {name}
            </button>
            {p.connected ? (
              <div style={{ display: "inline-flex", alignItems: "center", gap: 10 }}>
                <span className="island100-muted" style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                  <span className={`island100-status-dot${isCurrent ? " is-accent" : ""}`} aria-hidden="true" />
                  {t("smart.state_connected")}
                </span>
                <button type="button" className="island100-btn" onClick={() => onSignOut?.(p.id)}>
                  {t("smart.sign_out")}
                </button>
              </div>
            ) : (
              <button type="button" className="island100-btn is-soft" onClick={() => onSignIn?.(p.id)}>
                {t("smart.sign_in")}
              </button>
            )}
          </div>
        );
      })}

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
