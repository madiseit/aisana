import { useEffect, useState } from "react";
import { t } from "@aisana/shared";
import Segmented from "../ui/Segmented";
import ActionsTab from "./ActionsTab";
import AppearanceTab from "./AppearanceTab";
import LayoutTab from "./LayoutTab";
import PhoneTab from "./PhoneTab";

export type DeckSubTab = "buttons" | "look" | "phone";
export type DeckButtonsView = "layout" | "actions";

export interface DeckHubTabProps {
  initialSub?: DeckSubTab;
  initialButtonsView?: DeckButtonsView;
}

/** T71.3 (D-61): "Deck" hub — Buttons (Layout + Actions), Look, Phone. */
export default function DeckHubTab({ initialSub = "buttons", initialButtonsView = "layout" }: DeckHubTabProps) {
  const [sub, setSub] = useState<DeckSubTab>(initialSub);
  const [buttonsView, setButtonsView] = useState<DeckButtonsView>(initialButtonsView);

  useEffect(() => {
    setSub(initialSub);
  }, [initialSub]);

  useEffect(() => {
    setButtonsView(initialButtonsView);
  }, [initialButtonsView]);

  return (
    <div className="hub-container">
      <div className="hub-bar">
        <Segmented
          aria-label={t("nav.deck")}
          value={sub}
          options={[
            { value: "buttons", label: t("deck.tab_buttons") },
            { value: "look", label: t("deck.tab_look") },
            { value: "phone", label: t("deck.tab_phone") },
          ]}
          onChange={(val) => setSub(val as DeckSubTab)}
        />
        {sub === "buttons" && (
          <Segmented
            aria-label={t("deck.tab_buttons")}
            value={buttonsView}
            options={[
              { value: "layout", label: t("sidebar.item.keys") },
              { value: "actions", label: t("deck.tab_actions") },
            ]}
            onChange={(val) => setButtonsView(val as DeckButtonsView)}
          />
        )}
      </div>
      <div className="hub-body">
        {sub === "buttons" && (buttonsView === "layout" ? <LayoutTab /> : <ActionsTab />)}
        {sub === "look" && <AppearanceTab />}
        {sub === "phone" && <PhoneTab />}
      </div>
    </div>
  );
}
