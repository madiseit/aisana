import { useEffect, useState } from "react";
import { t } from "@aisana/shared";
import PhIcon from "../ui/PhIcon";
import Segmented from "../ui/Segmented";
import ActionsTab from "./ActionsTab";
import AppearanceTab from "./AppearanceTab";
import LayoutTab from "./LayoutTab";
import PhoneTab from "./PhoneTab";

export type DeckSubTab = "buttons" | "actions" | "look" | "phone";

export interface DeckHubTabProps {
  initialSub?: DeckSubTab;
}

/** T71.3 / T71.3a (D-61): "Deck" hub — single row of tabs: Buttons, Actions, Look, Phone. */
export default function DeckHubTab({ initialSub = "buttons" }: DeckHubTabProps) {
  const [sub, setSub] = useState<DeckSubTab>(initialSub);

  useEffect(() => {
    setSub(initialSub);
  }, [initialSub]);

  return (
    <div className="hub-container">
      <div className="hub-head">
        <div className="hub-title-row">
          <PhIcon name="squares-four" size={24} className="settings-page-header-icon" />
          <h1 className="settings-page-title">{t("nav.deck")}</h1>
        </div>
        <div className="hub-bar">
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
        </div>
      </div>
      <div className="hub-body">
        {sub === "buttons" && <LayoutTab embedded />}
        {sub === "actions" && <ActionsTab />}
        {sub === "look" && <AppearanceTab />}
        {sub === "phone" && <PhoneTab />}
      </div>
    </div>
  );
}
