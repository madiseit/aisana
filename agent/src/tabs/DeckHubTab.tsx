import { useEffect, useState } from "react";
import { t } from "@aisana/shared";
import HubHeader from "../ui/HubHeader";
import Segmented from "../ui/Segmented";
import ActionsTab from "./ActionsTab";
import AppearanceTab from "./AppearanceTab";
import LayoutTab from "./LayoutTab";
import PhoneTab from "./PhoneTab";
import TrayFavoritesSection from "./TrayFavoritesSection";

export type DeckSubTab = "buttons" | "actions" | "look" | "phone";

export interface DeckHubTabProps {
  initialSub?: DeckSubTab;
}

/** T71.3 / T71.3a / T71.4c / DESIGN §14.16: "Deck" hub — title scrolls away, 48 px tab bar sticks. */
export default function DeckHubTab({ initialSub = "buttons" }: DeckHubTabProps) {
  const [sub, setSub] = useState<DeckSubTab>(initialSub);

  useEffect(() => {
    setSub(initialSub);
  }, [initialSub]);

  return (
    <div className="hub-container">
      <HubHeader title={t("nav.deck")}>
        <Segmented
          aria-label={t("nav.deck")}
          value={sub}
          options={[
            { value: "buttons", label: t("deck.tab_buttons") },
            { value: "actions", label: t("deck.tab_actions") },
            { value: "look", label: t("deck.tab_look") },
            { value: "phone", label: t("deck.tab_phone") },
          ]}
          onChange={(val) => setSub(val as DeckSubTab)}
        />
      </HubHeader>
      <div className="hub-body">
        {sub === "buttons" && (
          <div className="page-container">
            <LayoutTab embedded />
            <TrayFavoritesSection />
          </div>
        )}
        {sub === "actions" && <ActionsTab />}
        {sub === "look" && <AppearanceTab />}
        {sub === "phone" && <PhoneTab />}
      </div>
    </div>
  );
}
