import { useEffect, useRef, useState } from "react";
import { t } from "@aisana/shared";
import Segmented from "../ui/Segmented";
import { useScrolled } from "../ui/useScrolled";
import ActionsTab from "./ActionsTab";
import AppearanceTab from "./AppearanceTab";
import LayoutTab from "./LayoutTab";
import PhoneTab from "./PhoneTab";
import TrayFavoritesSection from "./TrayFavoritesSection";

export type DeckSubTab = "buttons" | "actions" | "look" | "phone";

export interface DeckHubTabProps {
  initialSub?: DeckSubTab;
}

/** T71.3 / T71.3a / T71.4c (D-61, §14): "Deck" hub — uniform 760px grid, no header icon, borderless tabs. */
export default function DeckHubTab({ initialSub = "buttons" }: DeckHubTabProps) {
  const [sub, setSub] = useState<DeckSubTab>(initialSub);
  const headRef = useRef<HTMLDivElement>(null);
  const scrolled = useScrolled(headRef);

  useEffect(() => {
    setSub(initialSub);
  }, [initialSub]);

  return (
    <div className="hub-container">
      <div ref={headRef} className={scrolled ? "hub-head is-scrolled" : "hub-head"}>
        <div className="hub-head-inner">
          <h1 className="hub-title">{t("nav.deck")}</h1>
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
      </div>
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
