import { useEffect, useRef } from "react";
import { t, type VoiceChoices } from "@aisana/shared";
import { choiceLabel, choiceNote, isShortChoicePair, nextChoiceIndex, validChoices } from "./choiceModel";

export interface ChoiceOptionsProps {
  /** Validated choices (`2..5` items); renders nothing when absent or out of range. */
  choices: VoiceChoices | null | undefined;
  /** Optional language override for `item.key` lookups (e.g. Kazakh replies). */
  lang?: string;
  /** Called ONCE per `choices.ask` with the 0-based index only (never names). */
  onChoose: (ask: string, index: number) => void;
  /** Called when the user presses Esc inside the choice list. */
  onCancel?: () => void;
  /** Visual variant: default = Island / Talk full spacing; compact = 320 px tray panel. */
  compact?: boolean;
  /** Show "Say it or tap" hint underneath (default true; hidden in compact tray when tight). */
  showHint?: boolean;
}

/**
 * T76.7 (DESIGN §14.17 Variant B): calm borderless choice buttons (2..5 rows, or 2 equal buttons
 * for short pairs like Morning/Evening). No numbers, no dividers, no colored outlines, no glow.
 * Double-click guard ensures only one `onChoose(ask, index)` fires per `ask`.
 */
export default function ChoiceOptions({
  choices,
  lang,
  onChoose,
  onCancel,
  compact = false,
  showHint = true,
}: ChoiceOptionsProps) {
  const valid = validChoices(choices);
  const chosenAskRef = useRef<string | null>(null);
  const btnRefs = useRef<(HTMLButtonElement | null)[]>([]);

  // Reset the single-send guard whenever a new question (`ask`) arrives.
  useEffect(() => {
    if (chosenAskRef.current !== null && chosenAskRef.current !== valid?.ask) {
      chosenAskRef.current = null;
    }
  }, [valid?.ask]);

  if (!valid) return null;

  const shortPair = isShortChoicePair(valid, lang);

  const pick = (index: number) => {
    if (chosenAskRef.current === valid.ask) return;
    if (index < 0 || index >= valid.items.length) return;
    chosenAskRef.current = valid.ask;
    onChoose(valid.ask, index);
  };

  const handleKeyDown = (index: number, e: React.KeyboardEvent<HTMLButtonElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onCancel?.();
      return;
    }
    const isRtl =
      typeof document !== "undefined" &&
      (document.documentElement.dir === "rtl" || getComputedStyle(e.currentTarget).direction === "rtl");
    const next = nextChoiceIndex(index, e.key, valid.items.length, shortPair, isRtl);
    if (next !== null) {
      e.preventDefault();
      btnRefs.current[next]?.focus();
    }
  };

  return (
    <div className={`choice-options${shortPair ? " is-pair" : " is-list"}${compact ? " is-compact" : ""}`}>
      <div className={`choice-options-group${shortPair ? " is-pair" : " is-list"}`} role="group">
        {valid.items.map((item, idx) => {
          const label = choiceLabel(item, lang);
          const note = !shortPair ? choiceNote(item) : undefined;
          return (
            <button
              key={`${valid.ask}-${idx}`}
              ref={(el) => {
                btnRefs.current[idx] = el;
              }}
              type="button"
              className={`choice-option-btn${shortPair ? " is-pair" : " is-row"}`}
              onClick={() => pick(idx)}
              onKeyDown={(e) => handleKeyDown(idx, e)}
            >
              <span className="choice-option-label">{label}</span>
              {note && <span className="choice-option-note">{note}</span>}
            </button>
          );
        })}
      </div>
      {/* T79.1: "Download" is only pressed; nothing listens for the word. */}
      {showHint && !valid.items.some((item) => item.key === "voice.download_plain") && (
        <div className="choice-options-hint">{t("island.say_or_tap")}</div>
      )}
    </div>
  );
}
