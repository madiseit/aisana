import { useEffect, useState } from "react";
import { t } from "@aisana/shared";
import type { useUpdates } from "../updates";
import PhIcon from "../ui/PhIcon";
import Segmented from "../ui/Segmented";
import IntegrationsTab from "./IntegrationsTab";
import { About } from "./MoreTab";
import SettingsTab from "./SettingsTab";
import VoiceSection from "./VoiceSection";

export type SettingsSubTab = "voice" | "links" | "general" | "about";

export interface SettingsHubTabProps {
  initialSub?: SettingsSubTab;
  updates: ReturnType<typeof useUpdates>;
  onNavigate?: (target: string) => void;
}

/** T71.3 / T71.3a (D-61): "Settings" hub — title above tabs: Voice, Links, General, About. */
export default function SettingsHubTab({ initialSub = "general", updates, onNavigate }: SettingsHubTabProps) {
  const [sub, setSub] = useState<SettingsSubTab>(initialSub);

  useEffect(() => {
    setSub(initialSub);
  }, [initialSub]);

  return (
    <div className="hub-container">
      <div className="hub-head">
        <div className="hub-title-row">
          <PhIcon name="gear-six" size={24} className="settings-page-header-icon" />
          <h1 className="settings-page-title">{t("nav.settings")}</h1>
        </div>
        <div className="hub-bar">
          <Segmented
            aria-label={t("nav.settings")}
            value={sub}
            options={[
              { value: "voice", label: t("settings.tab_voice") },
              { value: "links", label: t("settings.tab_links") },
              { value: "general", label: t("settings.tab_general") },
              { value: "about", label: t("settings.tab_about") },
            ]}
            onChange={(val) => setSub(val as SettingsSubTab)}
          />
        </div>
      </div>
      <div className="hub-body">
        {sub === "voice" && <VoiceSection />}
        {sub === "links" && <IntegrationsTab />}
        {sub === "general" && <SettingsTab embedded />}
        {sub === "about" && <About updates={updates} onNavigate={onNavigate} />}
      </div>
    </div>
  );
}
