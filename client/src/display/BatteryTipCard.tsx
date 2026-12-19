import { t } from "@aisana/shared";
import ServiceCard from "../ui/ServiceCard";

const BATTERY_TIP_KEY = "decka.battery_tip_seen.v1";

export function loadBatteryTipSeen(): boolean {
  try {
    return typeof localStorage !== "undefined" && localStorage.getItem(BATTERY_TIP_KEY) === "1";
  } catch {
    return true;
  }
}

export function markBatteryTipSeen(): void {
  try {
    if (typeof localStorage !== "undefined") localStorage.setItem(BATTERY_TIP_KEY, "1");
  } catch {}
}

/** One-time charge-limit advice after pairing and from the Phone battery menu item (T44.3b). */
export default function BatteryTipCard({ onClose }: { onClose: () => void }) {
  const lines = t("m44.battery_tip_brands").split("\n").filter(Boolean);
  return (
    <div className="dialog-backdrop" onPointerDown={onClose}>
      <div onPointerDown={(e) => e.stopPropagation()} style={{ width: "min(380px, 92vw)" }}>
        <ServiceCard role="dialog" icon="battery-charging" title={t("m44.battery_tip_title")} text={t("m44.battery_tip_why")}>
          <div style={{ textAlign: "left", fontSize: 13, lineHeight: 1.5, color: "var(--muted)", margin: "2px 0 6px" }}>
            {lines.map((line, i) => (
              <div key={i}>{line}</div>
            ))}
          </div>
          <div className="service-actions">
            <button className="pill-btn primary" type="button" onClick={onClose}>
              {t("m44.battery_tip_ok")}
            </button>
          </div>
        </ServiceCard>
      </div>
    </div>
  );
}
