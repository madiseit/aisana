import { useEffect, useRef, useState } from "react";
import { t } from "@aisana/shared";
import type { useUpdates } from "../updates";
import Segmented from "../ui/Segmented";
import { useScrolled } from "../ui/useScrolled";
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

/** T71.3 / T71.3a / T71.4c (D-61, §14): "Settings" hub — sticky borderless tabs, no title icon. */
export default function SettingsHubTab({ initialSub = "general", updates, onNavigate }: SettingsHubTabProps) {
  const [sub, setSub] = useState<SettingsSubTab>(initialSub);
  const headRef = useRef<HTMLDivElement>(null);
  const scrolled = useScrolled(headRef);

  useEffect(() => {
    setSub(initialSub);
  }, [initialSub]);

  return (
    <div className="hub-container">
      <div ref={headRef} className={scrolled ? "hub-head is-scrolled" : "hub-head"}>
        <div className="hub-head-inner">
          <h1 className="hub-title">{t("nav.settings")}</h1>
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
