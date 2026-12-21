import { useEffect, useState } from "react";
import { t } from "@aisana/shared";
import type { useUpdates } from "../updates";
import HubHeader from "../ui/HubHeader";
import Segmented from "../ui/Segmented";
import AssistantTab from "./AssistantTab";
import IntegrationsTab from "./IntegrationsTab";
import { About } from "./MoreTab";
import SettingsTab from "./SettingsTab";
import VoiceSection from "./VoiceSection";

export type SettingsSubTab = "voice" | "links" | "assistant" | "general" | "about";

export interface SettingsHubTabProps {
  initialSub?: SettingsSubTab;
  updates: ReturnType<typeof useUpdates>;
  onNavigate?: (target: string) => void;
}

/** T71.3 / T71.3a / T71.4c / DESIGN §14.16: "Settings" hub — title scrolls away, 48 px tab bar sticks. */
export default function SettingsHubTab({ initialSub = "general", updates, onNavigate }: SettingsHubTabProps) {
  const [sub, setSub] = useState<SettingsSubTab>(initialSub);

  useEffect(() => {
    setSub(initialSub);
  }, [initialSub]);

  return (
    <div className="hub-container">
      <HubHeader title={t("nav.settings")}>
        <Segmented
          aria-label={t("nav.settings")}
          value={sub}
          options={[
            { value: "voice", label: t("settings.tab_voice") },
            { value: "links", label: t("settings.tab_links") },
            { value: "assistant", label: t("settings.tab_assistant") },
            { value: "general", label: t("settings.tab_general") },
            { value: "about", label: t("settings.tab_about") },
          ]}
          onChange={(val) => setSub(val as SettingsSubTab)}
        />
      </HubHeader>
      <div className="hub-body">
        {sub === "voice" && <VoiceSection />}
        {sub === "links" && <IntegrationsTab />}
        {sub === "assistant" && <AssistantTab />}
        {sub === "general" && <SettingsTab embedded />}
        {sub === "about" && <About updates={updates} onNavigate={onNavigate} />}
      </div>
    </div>
  );
}
