import { useState } from "react";
import { t, type ListItem } from "@aisana/shared";
import { useDeckEnv } from "../deckEnv";
import Icon from "../Icon";
import { activeGuesses, listRows, NO_GUESS, tapped } from "./listLogic";
import WidgetEmpty from "./WidgetEmpty";

/**
 * One list with tick marks (DATA_MODEL.md 13.7, DESIGN.md 4.16).
 */
export default function ListWidget({ item }: { item: ListItem }) {
  const { lists, onToggleListItem, online } = useDeckEnv();
  const [guess, setGuess] = useState(NO_GUESS);
  const all = lists?.lists ?? [];
  // A widget without a list shows the first one; a deleted list is reported.
  const list = item.listId === undefined ? all[0] : all.find((l) => l.id === item.listId);
  if (list === undefined) {
    return (
      <div className="rem">
        <WidgetEmpty icon="lucide:check" text={item.listId === undefined ? t("lists.empty") : t("lists.not_found")} />
      </div>
    );
  }
  const rows = listRows(list.items, activeGuesses(guess, lists));
  const toggle = (itemId: string, done: boolean) => {
    if (!online || !onToggleListItem) return;
    setGuess(tapped(guess, lists, itemId, done));
    onToggleListItem(list.id, itemId);
  };
  return (
    <div className="rem">
      {rows.length === 0 ? (
        <WidgetEmpty icon="lucide:check" text={t("lists.empty")} />
      ) : (
        rows.slice(0, item.h * 3 - 1).map((r) => (
          <div className={r.done ? "rem-row list-done" : "rem-row"} key={r.id} onClick={() => toggle(r.id, r.done)}>
            <span className="list-mark">{r.done ? <Icon icon="lucide:check" size={14} /> : null}</span>
            <span className="rem-text">{r.text}</span>
          </div>
        ))
      )}
    </div>
  );
}
