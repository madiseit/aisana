import type { Id, VarName } from "./protocol";
import type { Language } from "./languages";

export interface LayoutFile {
  version: 1;
  grid: { cols: number; rows: number }; // cols 3..8, rows 2..5; default 7x4 (M10)
  display: DisplaySettings;
  pages: Page[];                  // 1..10 pages, order = swipe order
}
export interface Page {
  id: Id; name: string; items: LayoutItem[];
  apps?: string[];        // M11: context page - shown automatically while one of these apps is active on the PC (lower-case exe names)
  popup?: boolean;        // M13: a popup group - opens over the current page from a button with `popup`; not part of the swipe (DESIGN.md 4.1)
  time?: { from: string; to: string };  // shown automatically between these times of day ("HH:MM", the phone's clock; from > to crosses midnight) when no app page applies
  stayOpen?: boolean;     // M13: popup pages only: keep the panel open after a key inside it was pressed
}

export interface DisplaySettings {
  dimAfterSec: number;    // 0 = never dim; otherwise 10..3600. Default 60
  dimLevel: number;       // 0.05..1 brightness fraction when dimmed. Default 0.3
  sleepAfterSec: number;  // 0 = no screensaver; otherwise 30..86400 and > dimAfterSec. Default 600
  pixelShift: boolean;    // default true
  night: { enabled: boolean; from: string; to: string }; // "HH:MM", phone local time
  contextPages?: boolean; // M11: switch to context pages automatically; absent = true
  theme?: ThemeId;        // M13: DESIGN.md 1; absent = "amoled"; new installs get "studio"
  accent?: string;        // M13: "#rrggbb", accent of the Material theme and of the settings window; absent = "#7c5cff"
  wallpaper?: WallpaperId; // M13: Glass theme only; absent = "interior"
  keyFace?: KeyFace;       // M14: key style by default, DESIGN.md 2.1; absent = "standard"
  keyLabels?: boolean;     // M14: show the labels of keys by default; absent = true
  language?: LanguageSetting; // M14: interface language, DESIGN.md 6; absent = "auto"
  orientation?: Orientation;  // M14: the phone's orientation, DATA_MODEL.md 3.7; absent = "landscape"
  windowTheme?: WindowTheme;  // DESIGN.md 4.15: "system" | "light" | "dark"; absent = "system"
  windowStyle?: WindowStyle;  // DESIGN.md 11.4: "moon" | "graphite" | "classic"; absent = "moon"
  assistant?: boolean;        // M48 (DESIGN.md 9.2): the voice assistant on the phone; absent = true; false = no voice key, assistant widget, voice/face sections
  faceGlow?: FaceGlow;        // M48 (DESIGN.md 9.3): glow of the face on the phone 1.2 / 0.5 / 0; absent or unknown = "bright"
}
export type FaceGlow = "bright" | "soft" | "off";

/** Numeric glow multiplier for `RingFace` on the phone (`DESIGN.md §9.3`), capped at `soft` (0.5) at night. */
export const FACE_GLOW_VALUES: Record<FaceGlow, number> = { bright: 1.2, soft: 0.5, off: 0 };

/** Maps `display.faceGlow` (default `"bright"`) and night-mode status to a canvas glow factor. */
export function resolveFaceGlow(glow?: FaceGlow | string, nightActive = false): number {
  const base = glow === "off" ? FACE_GLOW_VALUES.off : glow === "soft" ? FACE_GLOW_VALUES.soft : FACE_GLOW_VALUES.bright;
  return nightActive ? Math.min(FACE_GLOW_VALUES.soft, base) : base;
}

export type WindowTheme = "system" | "light" | "dark";
export type WindowStyle = "moon" | "graphite" | "classic";
export type Orientation = "landscape" | "portrait";
export type LanguageSetting = "auto" | Language;
export type KeyFace = "standard" | "full";
export type ThemeId = "amoled" | "studio" | "moon" | "glass";
export type WallpaperId = "interior" | "morning" | "water" | "linen" | "album" | "aurora" | "sunset" | "ocean" | "graphite";

interface ItemBase { id: Id; x: number; y: number; w: number; h: number; }

export interface ButtonLook { label?: string; icon?: string; color?: string; }
export interface ButtonItem extends ItemBase, ButtonLook {
  kind: "button";
  actionId?: Id;          // M13: allowed combinations: actionId | navigate | popup | actionId + popup
  navigate?: Id | typeof BACK_PAGE; // id of a normal (not popup) page; M15: "$back" = the page visited before (DATA_MODEL.md 3.8)
  popup?: Id;             // M13: id of a popup page (`popup: true`)
  confirm?: boolean;      // true = press by holding 800 ms
  doubleActionId?: Id;    // M44: double tap (280 ms window; only such a key waits that long for a single tap)
  holdActionId?: Id;      // M44: hold 500 ms; not allowed with confirm: true
  bind?: { var: VarName; states: Record<string, ButtonLook> }; // key = String(variable value)
  catalogId?: string;     // T31.R: the catalog item it was made from; the caption follows the phone's language until renamed
  face?: KeyFace;         // M14: overrides display.keyFace for this key
  showLabel?: boolean;    // M14: overrides display.keyLabels; the label shows when it is not empty and (showLabel ?? display.keyLabels ?? true)
}
export interface ClockItem    extends ItemBase { kind: "clock"; seconds?: boolean; }
export interface SysItem      extends ItemBase { kind: "sys"; graph?: boolean; }   // M15: graph = the last 2 minutes (DATA_MODEL.md 6.5)
export interface StatusesItem extends ItemBase { kind: "statuses"; group?: string; title?: string; }
export interface StatusItemTile extends ItemBase { kind: "status"; statusId: Id; }
export interface NotificationsItem extends ItemBase { kind: "notifications"; }

export interface MediaItem extends ItemBase {   // M11: "Now playing"
  kind: "media";
  prevAction?: Id; playAction?: Id; nextAction?: Id;  // actions of the widget's keys; absent = no key
}

// M15 (DATA_MODEL.md 6.3-6.7)
export interface VolumeItem  extends ItemBase { kind: "volume"; upAction?: Id; downAction?: Id; muteAction?: Id; } // default vol-up / vol-down / vol-mute when they exist
export interface TimerItem   extends ItemBase { kind: "timer"; presets?: number[]; }   // minutes, 1..180, 1..4 values; default [25, 5]
export interface WeatherItem extends ItemBase { kind: "weather"; }
export interface ObsItem     extends ItemBase { kind: "obs"; }
/** M16 (DATA_MODEL.md 6.8): the limits of Claude Code / Codex; sizes 2x1, 2x2, 3x2, 4x2. */
export interface AiItem      extends ItemBase { kind: "ai"; show?: "both" | "claude" | "codex"; }   // default "both"
/** The Twitch numbers (live, viewers, followers); sizes 2x1..4x2. */
export interface TwitchItem  extends ItemBase { kind: "twitch"; }
/** The YouTube numbers (live, viewers, subscribers); sizes 2x1..4x2. */
export interface YoutubeItem extends ItemBase { kind: "youtube"; }
/** M17 (DATA_MODEL.md 10.6): the charge of the PC and of Bluetooth devices; sizes 1x1, 2x1, 2x2, 3x1. */
export interface BatteryItem extends ItemBase { kind: "battery"; }
/** M17 (DATA_MODEL.md 10.7): unread mail; sizes 1x1, 2x1, 2x2. */
export interface MailItem    extends ItemBase { kind: "mail"; }
/** M32 (T32.2): the next events of the calendar; sizes 1x1, 2x1, 2x2. */
export interface CalendarItem extends ItemBase { kind: "calendar"; }

/**
 * The keys of the page of the PC app in front (the page whose `apps` has it), laid out in the widget's cells in reading order.
 * Sizes 2x1 up to the whole grid; shows a hint when the app has no page.
 */
export interface ContextItem extends ItemBase { kind: "context"; }

/** M21: 1x1 voice button in the grid with a microphone. */
export interface VoiceItem extends ItemBase { kind: "voice"; label?: string; }

/** M22 (DATA_MODEL.md 13.7): the next reminders; sizes 2x1 and up, 2x2 by default. */
export interface RemindersItem extends ItemBase { kind: "reminders"; }
/** M22 (DATA_MODEL.md 13.7): one list with tick marks; `listId` is the id of a list of the PC (16 hex characters). */
export interface ListItem extends ItemBase { kind: "list"; listId?: string; }

/** M48 (DESIGN.md 9.1): the ring face with text; sizes 2x3, 2x4, 3x2, 4x2; one per page, not in a popup group. */
export interface AssistantItem extends ItemBase { kind: "assistant"; }

export type LayoutItem = ButtonItem | ClockItem | SysItem | StatusesItem | StatusItemTile | NotificationsItem | MediaItem
  | VolumeItem | TimerItem | WeatherItem | ObsItem | AiItem | TwitchItem | YoutubeItem | BatteryItem | MailItem | CalendarItem | ContextItem | VoiceItem | RemindersItem | ListItem
  | AssistantItem;

/** `navigate` value of a button that goes back to the page the user came from (DATA_MODEL.md 3.8). */
export const BACK_PAGE = "$back";

// What is sent to the phone in the "layout" section: LayoutFile without "version".
export type ClientLayout = Omit<LayoutFile, "version">;
