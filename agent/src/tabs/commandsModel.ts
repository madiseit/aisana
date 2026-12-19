import { t, type TranslationKey } from "@aisana/shared";
import { formatPattern, type VoiceHelpCategory, type VoiceTable } from "./VoiceHelp";

export interface CommandEntry {
  id: string;
  tool: string;
  primary: string;
  variants: string[];
  isInstant: boolean;
}

export interface CommandGroupData {
  id: string;
  titleKey: TranslationKey;
  title: string;
  commands: CommandEntry[];
}

function canonicalArgs(args?: Record<string, unknown>): string {
  if (!args) return "";
  const keys = Object.keys(args).sort();
  if (keys.length === 0) return "";
  const ordered: Record<string, unknown> = {};
  for (const k of keys) ordered[k] = args[k];
  return JSON.stringify(ordered);
}

/** T60.F: the slot of a program as the Commands directory shows it: «{программа}», «{app}» (never a sample name). */
export function appSlotToken(translate: (key: TranslationKey) => string = t): string {
  return `{${translate("commands.slot_app")}}`;
}

/**
 * Formats a single voice pattern for the compact Commands directory,
 * replacing `{n}` with the `{N}` template token and `{app}` with the localized program slot.
 */
export function formatCommandPattern(pattern: string, table: Pick<VoiceTable, "lang" | "verbs">, appToken: string = appSlotToken()): string {
  return formatPattern(pattern, table.lang, table.verbs, "{N}", appToken).replace(/\s+/g, " ").trim();
}

/**
 * Groups voice table intents into compact commands (one command per unique `tool` + `args`),
 * keeping all synonym variants inside each command.
 */
export function buildCommandGroups(
  table: VoiceTable,
  categories: VoiceHelpCategory[],
  paths: Record<string, "fast" | "ai"> = {},
  translate: (key: TranslationKey) => string = t,
): CommandGroupData[] {
  const app = appSlotToken(translate);
  return categories
    .map((cat) => {
      const byAction = new Map<string, { tool: string; variants: string[]; seen: Set<string> }>();
      for (const tool of cat.tools) {
        for (const intent of table.intents) {
          if (intent.tool !== tool) continue;
          const actionKey = `${intent.tool}:${canonicalArgs(intent.args)}`;
          let entry = byAction.get(actionKey);
          if (!entry) {
            entry = { tool: intent.tool, variants: [], seen: new Set<string>() };
            byAction.set(actionKey, entry);
          }
          for (const raw of intent.patterns) {
            const text = formatCommandPattern(raw, table, app);
            if (!text || entry.seen.has(text)) continue;
            entry.seen.add(text);
            entry.variants.push(text);
          }
        }
      }

      const commands: CommandEntry[] = [];
      let index = 0;
      for (const [actionKey, item] of byAction) {
        if (item.variants.length === 0) continue;
        commands.push({
          id: `${cat.id}:${actionKey}:${index++}`,
          tool: item.tool,
          primary: item.variants[0]!,
          variants: item.variants,
          isInstant: paths[item.tool] !== "ai",
        });
      }

      return {
        id: cat.id,
        titleKey: cat.titleKey,
        title: translate(cat.titleKey),
        commands,
      };
    })
    .filter((g) => g.commands.length > 0);
}

/**
 * Filters command groups by selected group id and search query (matching across all variants
 * and group titles).
 */
export function filterCommandGroups(
  groups: CommandGroupData[],
  selectedGroupId: string,
  query: string,
): CommandGroupData[] {
  const q = query.trim().toLowerCase();
  const scoped = selectedGroupId === "all" ? groups : groups.filter((g) => g.id === selectedGroupId);
  if (!q) return scoped;

  return scoped
    .map((g) => {
      const titleMatches = g.title.toLowerCase().includes(q);
      if (titleMatches) return g;
      const matched = g.commands.filter((cmd) =>
        cmd.variants.some((v) => v.toLowerCase().includes(q)),
      );
      return { ...g, commands: matched };
    })
    .filter((g) => g.commands.length > 0);
}

export interface HighlightPart {
  text: string;
  match: boolean;
}

/**
 * Splits text into plain and matched parts for search highlighting.
 * Case-insensitive like filterCommandGroups; joining all parts gives the original text.
 */
export function splitHighlight(text: string, query: string): HighlightPart[] {
  const q = query.trim().toLowerCase();
  if (!q) return [{ text, match: false }];
  const lower = text.toLowerCase();
  const parts: HighlightPart[] = [];
  let pos = 0;
  let idx = lower.indexOf(q, pos);
  while (idx !== -1) {
    if (idx > pos) parts.push({ text: text.slice(pos, idx), match: false });
    parts.push({ text: text.slice(idx, idx + q.length), match: true });
    pos = idx + q.length;
    idx = lower.indexOf(q, pos);
  }
  if (pos < text.length) parts.push({ text: text.slice(pos), match: false });
  return parts;
}

export const COMMAND_GROUP_COLLAPSE_LIMIT = 8;

export interface VisibleGroupCommands {
  commands: CommandEntry[];
  hiddenCount: number;
  canToggle: boolean;
  isExpanded: boolean;
}

/**
 * Truncates long groups to the first 8 commands in "All" mode without search,
 * returning the remaining count for the "N more commands" toggle row.
 */
export function sliceGroupCommands(
  commands: CommandEntry[],
  options: {
    selectedGroupId: string;
    query: string;
    isGroupExpanded: boolean;
  },
): VisibleGroupCommands {
  const canCollapse =
    options.selectedGroupId === "all" &&
    options.query.trim().length === 0 &&
    commands.length > COMMAND_GROUP_COLLAPSE_LIMIT;

  if (!canCollapse) {
    return { commands, hiddenCount: 0, canToggle: false, isExpanded: false };
  }
  if (options.isGroupExpanded) {
    return { commands, hiddenCount: 0, canToggle: true, isExpanded: true };
  }
  return {
    commands: commands.slice(0, COMMAND_GROUP_COLLAPSE_LIMIT),
    hiddenCount: commands.length - COMMAND_GROUP_COLLAPSE_LIMIT,
    canToggle: true,
    isExpanded: false,
  };
}
