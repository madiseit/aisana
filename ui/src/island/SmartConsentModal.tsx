import type { KeyboardEvent } from "react";
import { t } from "@aisana/shared";

export interface SmartConsentModalProps {
  theme?: "dark" | "light";
  onEnable?: () => void;
  onCancel?: () => void;
}

/**
 * T80.5: first-time consent dialog before enabling Smart mode (props-only, not yet wired).
 * Labels sit adjacent to their text (left-aligned grid), never pushed to opposite edges.
 */
export default function SmartConsentModal({
  theme = "dark",
  onEnable,
  onCancel,
}: SmartConsentModalProps) {
  const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onCancel?.();
    } else if (e.key === "Enter" && (e.target as HTMLElement | null)?.tagName !== "BUTTON") {
      e.preventDefault();
      onEnable?.();
    }
  };

  return (
    <div
      className="island100-card"
      data-theme={theme}
      role="dialog"
      aria-modal="true"
      aria-labelledby="smart-consent-title"
      onKeyDown={handleKeyDown}
      style={{ display: "flex", flexDirection: "column", gap: 14, maxWidth: 520 }}
    >
      <div id="smart-consent-title" className="island100-title">
        {t("smart.consent_title")}
      </div>

      <dl className="island100-consent-list">
        <div className="island100-consent-item">
          <dt className="island100-consent-term">{t("smart.consent_what_label")}</dt>
          <dd className="island100-consent-desc">{t("smart.consent_what")}</dd>
        </div>
        <div className="island100-consent-item">
          <dt className="island100-consent-term">{t("smart.consent_who_label")}</dt>
          <dd className="island100-consent-desc">{t("smart.consent_who")}</dd>
        </div>
        <div className="island100-consent-item">
          <dt className="island100-consent-term">{t("smart.consent_never_label")}</dt>
          <dd className="island100-consent-desc">{t("smart.consent_never")}</dd>
        </div>
      </dl>

      <div className="island100-footer">
        <div className="island100-footer-actions">
          <button type="button" className="island100-btn" onClick={onCancel}>
            {t("smart.consent_cancel")}
          </button>
          <button type="button" className="island100-btn is-primary" onClick={onEnable}>
            {t("smart.consent_enable")}
          </button>
        </div>
      </div>
    </div>
  );
}
