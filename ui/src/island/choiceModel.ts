import { gbNumber, tVoice, type VoiceChoiceItem, type VoiceChoices } from "@aisana/shared";

/** Valid PC-local choices (2..5 items); `null` when absent or outside the PROTOCOL §11 bounds. */
export function validChoices(choices: VoiceChoices | null | undefined): VoiceChoices | null {
  if (!choices || !choices.ask || !Array.isArray(choices.items)) return null;
  if (choices.items.length < 2 || choices.items.length > 5) return null;
  return choices;
}

/** Display label of one choice option: i18n key when provided, else raw text verbatim. */
export function choiceLabel(item: VoiceChoiceItem, lang?: string): string {
  // T79.1: "Download" says how much: its note is the bytes to fetch.
  const bytes = item.key === "voice.download_plain" ? Number(item.note) : 0;
  if (bytes > 0) {
    const size = tVoice("size.gb", { n: gbNumber(bytes) }, undefined, lang) ?? "";
    return tVoice("voice.smart_download_btn", { size }, undefined, lang) ?? "";
  }
  if (item.key) {
    return tVoice(item.key, undefined, item.text, lang) ?? item.text ?? "";
  }
  return item.text ?? "";
}

/** The note shown beside a label; that of "Download" is its size, already part of the label. */
export function choiceNote(item: VoiceChoiceItem): string | undefined {
  return item.key === "voice.download_plain" ? undefined : item.note?.trim() ? item.note : undefined;
}

/** True for short two-option pairs with no program note (e.g. "Morning" / "Evening"). */
export function isShortChoicePair(choices: VoiceChoices | null | undefined, lang?: string): boolean {
  const valid = validChoices(choices);
  if (!valid || valid.items.length !== 2) return false;
  return valid.items.every((item) => {
    if (choiceNote(item)) return false;
    const label = choiceLabel(item, lang).trim();
    return label.length > 0 && label.length <= 18 && !label.includes("\n");
  });
}

/** True when `replyKey` is the partial-command reply ("Opened …. Didn't understand the rest"). */
export function isPartialRestKey(replyKey?: string): boolean {
  return replyKey === "voice.reply.rest_lost_open" || replyKey === "voice.reply.rest_lost";
}

/** True when a capsule action row ("You have the mouse, waiting" / partial rest) fits in one 560 px line. */
export function fitsActionCapsule(text: string | undefined, maxChars = 44): boolean {
  if (!text) return false;
  return !text.includes("\n") && text.length <= maxChars;
}

/** Next focused index for Arrow keys inside a choice list or short two-button row; `null` if unhandled. */
export function nextChoiceIndex(
  current: number,
  key: string,
  count: number,
  shortPair: boolean,
  isRtl = false,
): number | null {
  if (count <= 1) return null;
  if (shortPair) {
    if (key === "ArrowRight") return (current + (isRtl ? count - 1 : 1)) % count;
    if (key === "ArrowLeft") return (current + (isRtl ? 1 : count - 1)) % count;
  }
  if (key === "ArrowDown") return (current + 1) % count;
  if (key === "ArrowUp") return (current + count - 1) % count;
  return null;
}
