import type { CalendarEvent, CalendarInfo, FaceInfo, Id, MediaInfo, WeatherInfo } from "./protocol";
import type { ActionsFile } from "./actions";
import type { LayoutFile } from "./layout";
import type { ConfigFile, DeviceInfo } from "./config";
import type { PageTemplate } from "./templates";
import type { SavedGuide, VoiceModelTier, WorkMode } from "./m27";
import type { IslandSettings, VoiceChoices } from "./island";
import type { Automation, AutomationDraft, AutomationOptions } from "./automations";

/** T29.13b: the Screen help package on this PC. */
export interface VisionPack {
  installed: boolean;
  /** Bytes. */
  size: number;
  /** A download that runs now, in percent. */
  percent: number | null;
}

/** One line of the connection check (`diag.rs`); `id` and `status` pick the sentence, `detail` fills it. */
export interface DiagCheck {
  id: "server" | "bind" | "address" | "reach" | "firewall" | "clients";
  status: "ok" | "warn" | "fail" | "unknown";
  detail: string;
}

export interface AgentStatus {
  version: string;
  focusApp: string | null;                            // M11: the active app on the PC (Status tab)
  userName?: string;                                  // Windows display name for Home greeting
  listening: { bind: string; port: number } | null;   // null = port busy / server did not start
  listenError?: string;
  listenBusy?: { port: number; app?: string };         // T21.16: another program holds the port
  lanIps: string[];
  clients: { deviceId: Id; name: string; remote: string; connectedAt: number }[];
  usb: { enabled: boolean; adbFound: boolean; devices: { serial: string; reversed: boolean }[]; lastError?: string };
  configDir: string;
  /**
   * T77.8: `layout.json`, `actions.json`, `config.json` that another program held at the start and that have not been
   * read since. They are not written; absent when every file has been read.
   */
  busyFiles?: string[];
}
/** A Start menu shortcut to a program (M12, DATA_MODEL.md 8.3). */
export interface InstalledApp {
  name: string;          // shortcut name without .lnk
  program: string;       // full path of the .exe
  args: string[];        // shortcut arguments, split by the Windows command-line rules
  cwd?: string;          // working folder of the shortcut
  icon?: string;         // 32 px data URL for the list (may be absent)
}
/** M14, ARCHITECTURE.md 8a: the answer of the last check for a newer release. */
export interface UpdateStatus {
  available: { version: string; url: string; publishedAt: string } | null;  // a newer release, when the last check found one
  checkedAt: number | null;                                                   // ms since the epoch; null before the first check
  failed: boolean;                                                            // the last check could not reach GitHub
}
export interface PairingInfo { code: string; url: string; qrSvg: string; expiresAt: number; }
// path = JSON pointer. `code` and `arg` (T77.4) let the window say it in its own language; `message` is for the log.
export interface ValidationIssue { path: string; message: string; code?: string; arg?: string; }
export type SaveResult = { ok: true } | { ok: false; issues: ValidationIssue[] };

/** M16: Claude Code and Codex as the settings window sees them (PROTOCOL.md 9). */
export interface CcStatus {
  installed: boolean;              // our status line and hook are in ~/.claude/settings.json
  statusLineConflict: boolean;     // the status line belongs to another tool: only approvals work
  lastSeenAt?: number;             // the last status line or hook call
  codexFound: boolean;             // %USERPROFILE%\.codex\sessions exists
  codexHook: boolean;              // our hook is in %USERPROFILE%\.codex\hooks.json (Codex asks to trust it with /hooks)
}

/** Twitch as the settings window sees it. */
export interface TwitchStatus {
  enabled: boolean;
  signedIn: boolean;
  login?: string;
  error?: string;                  // of the sign-in, or of the last look at the channel
  pending?: { userCode: string; verificationUri: string; expiresAt: number };   // a sign-in in progress: type the code on twitch.tv/activate
}

/** YouTube as the settings window sees it. */
/** `access`: `allowed`, `denied` (blocked in Windows Settings в†’ Privacy в†’ Notifications) or `unknown`. */
/** T31.2: why a mailbox could not be read. The phone still gets only `auth` or `network`. */
export type MailReason = "auth" | "tls" | "host" | "timeout" | "app_password_required" | "oauth_unsupported";
export type MailStepId = "dns" | "tcp" | "tls" | "login" | "folder";
/** `detail` is the server's or Windows' own words without the user name and the password. */
export interface MailTestStep { id: MailStepId; state: "ok" | "error" | "skipped"; durationMs: number; reason?: MailReason; detail?: string; }
export interface MailTestResult { steps: MailTestStep[]; unread: number | null; noPassword: boolean; }
export interface MailAccountStatus { accountId: Id; reason?: MailReason; step?: MailStepId; detail?: string; noPassword: boolean; }

/** T31.4: a secret of the backup that this PC does not have; `name` is the mailbox, the address or the button. */
export interface BackupSecret { kind: "obs" | "mail" | "ha" | "twitch" | "youtube" | "webhook"; name?: string; }
export interface BackupChanges { added: string[]; removed: string[]; changed: string[]; }
/** T78.9: what `backup_apply` replaces as a whole: how many are in the backup and how many there are now. `off`: schedules of another PC, restored switched off. */
export interface BackupData { kind: "reminders" | "lists" | "schedules" | "alarms" | "timers" | "memory"; count: number; now: number; off?: true; }
/** `digest` names the checked file; `runs` are the programs and addresses new in the backup. */
export interface BackupPreview {
  digest: string; made: string; deckaVersion: string;
  actions: BackupChanges; pages: BackupChanges; modes: BackupChanges; guides: BackupChanges;
  settings: string[]; runs: string[]; secrets: BackupSecret[]; data: BackupData[];
}
export interface BackupRestored { safetyCopy: string; secrets: BackupSecret[]; voiceError?: string; }

/** M18 (DATA_MODEL.md 11.2): the kind of network the phones use now and the switch `Allow phones on public networks`. */
export interface NetworkStatus { kind: "usb" | "private" | "public"; allowPublic: boolean; }
export interface WindowsNotificationsStatus { enabled: boolean; access: "allowed" | "denied" | "unknown"; apps: string[]; }

export interface YoutubeStatus {
  enabled: boolean;
  signedIn: boolean;
  secretSet: boolean;              // the client secret is stored (its value never leaves the agent)
  channel?: string;
  error?: string;                  // of the sign-in, or of the last look at the channel
  pending?: { userCode: string; verificationUri: string; expiresAt: number };   // a sign-in in progress: type the code on google.com/device
}

/** T54.1 (DATA_MODEL.md 12.2 "С 0.81.0"): `ai` — the model answers; `commands` — tables only, no `llama-server`. */
export type VoiceMode = "ai" | "commands";

/** M21: the voice package as the settings window sees it (DATA_MODEL.md 12.7). Window event `voice-status` carries it on every change. */
/** T72.6: the two switches of the screen helper (PROTOCOL §9). */
export interface AssistInfo {
  showOnly: boolean;
  /** Only what the owner added (T72.8). */
  blockedApps: string[];
  /** Always protected, read-only (T72.8): exe and a readable name. */
  protectedApps: { exe: string; name: string }[];
}

/** T80 (PROTOCOL.md 11): the smart mode, also the event `aisana://smart`; no token, name or address of the account. */
export interface SmartMode {
  use: "off" | "chatgpt" | "claude";
  consent: boolean;
  chatgpt: "signed_out" | "signing_in" | "ready" | "sign_again" | "refused";
  claude: "missing" | "sign_in" | "ready";
  /** Milliseconds from 1970, while the plan is used up and the server told until when. */
  limitUntil?: number;
  model: string;
  effort: "low" | "medium" | "high";
}

/** T79.3 (PROTOCOL.md 11): the "Text" window of the island, also the event `aisana://text_tool` (`null`: closed). */
export interface TextTool {
  id: string;
  source: string;
  action?: "translate" | "fix" | "shorter" | "politer" | "explain";
  lang?: string;
  state: "empty" | "working" | "result" | "error" | "no_smart";
  result?: string;
  errorKey?: string;
  canReplace: boolean;
}

/** T73.1: the MCP server "aisana-screen" (PROTOCOL.md 11); also the event `mcp_changed`. `failed`: the last attempt got 401 or 403. */
export interface McpInfo {
  on: boolean;
  state: "off" | "waiting" | "connected" | "failed";
  client?: string;
  lastSeenAt?: number;
}

/** How an agent is connected by hand; dots stand for the token in the shown fields. An empty `copy`: this agent has only the file. */
export interface McpCommand {
  shown: string;
  copy: string;
  configShown: string;
  configCopy: string;
}

/** T72.7: the event `voice_draft` — the words of a `draft` listening; `text` is empty when nothing was said (PROTOCOL.md 9). */
export interface VoiceDraft {
  id: string;
  text: string;
}

/** T78.1: a timer set by voice (PROTOCOL.md 11); `endsAt` is Unix ms, `done` stays for a minute after the end. */
export interface VoiceTimer {
  id: string;
  label?: string;
  endsAt: number;
  totalSec: number;
  done?: true;
}

/** T78.6a (`island_state.timer`): why the island is open for a timer now - one was set or changed (4 s), one ends within
 *  10 s, one has ended (until `dismiss` or 60 s). The timers themselves come from `voice_timers_get` / `aisana://voice_timers`. */
export type IslandTimer = "set" | "last" | "done";

/** T71.3s: one card of the Talk screen (PROTOCOL.md 9). */
export interface TaskCard {
  id: string;
  source: "voice" | "text" | "phone" | "agent";
  /** T73.1, with `source: "agent"`: the name the agent gave itself; plain text, never markup. */
  agent?: string;
  heard: string;
  state: "working" | "confirm" | "done" | "failed" | "not_understood" | "cancelled" | "paused";
  reply?: string;
  replyKey?: string;
  replyArgs?: Record<string, string>;
  confirm?: { text?: string; key?: string; args?: Record<string, string>; physicalOnly: boolean; answer?: boolean; ask?: string; voice?: boolean };  // T73.10: ask = the number of this question
  /** T76.6 / T76.7: 2..5 button choices for PC-local windows only (never sent to phone). */
  choices?: VoiceChoices;
  steps: { label?: string; key?: string; args?: Record<string, string>; state: "pending" | "running" | "done" | "failed" | "skipped" }[];
  /** T80: a task of the smart mode. Its steps come as the plan does, with no total; eply holds how it ended. */
  smart?: boolean;
  /** T80.9: a smart task that did not finish: what was done before it stopped. */
  done?: string;
  /** T80.9: asking again is safe and may help; absent = no "Retry". */
  retry?: boolean;
  startedAt: number;
  endedAt?: number;
}
export interface VoiceStatus {
  state: "off" | "downloading" | "ready" | "loading" | "error";
  progress?: { done: number; total: number; /** The languages of speech the download is for. */ langs?: string[] };
  hardware: { gpu?: string; vramGb?: number; ramGb: number };
  model: VoiceModelTier;
  downloadGb: number;
  remainingBytes?: number;         // T38.4: still to download, only while "off" with a part on the disk
  /** T78.14 (PROTOCOL.md 11): the model of the smart answers and its program. `ready`: both are on the disk; `leftBytes`:
   *  what is still to download; `progress`: only while this download runs (`state` stays what it was). */
  smart: {
    ready: boolean;
    leftBytes: number;
    /** T78.20: the button continues a download (paused, or a part is on the disk; `leftBytes` 0 when only the check is left). */
    paused?: boolean;
    progress?: { done: number; total: number };
  };
  hotkey: string[];
  keepLoaded: boolean;
  unloadAfterMin: number;          // T29.A: minutes without voice before the model leaves the memory; 0 = never
  speak: boolean;
  followUpSec?: number;            // T43.2: seconds a continuation is waited for after an answer: 0 = off, else 2..10 (default 4)
  startSound?: boolean;            // T43.3: a short soft signal when Aisana starts to listen (on by default)
  speechPercent: number;           // T33.2: speed of speech, percent of the normal one (80..130, default 105)
  phoneButton: boolean;
  mic?: string;
  mics: string[];
  error?: string;
  reason?: VoiceErrorReason;       // T28.2: why a local server does not work; `error` is its English phrase (the line of the server is in the log)
  exitCode?: number;               // of the process that stopped
  suggestLight?: boolean;          // T28.1: the 4B model on a PC with little memory; the user switches, never the agent
  lightStt?: boolean;              // T29.P: the small recognition model (about 0.5 GB of RAM)
  suggestLightStt?: boolean;       // T29.P: offered on a PC with 8 GB of RAM or less
  autoLightStt?: boolean;          // T29.P2: on by itself: recognition runs on the processor on this PC
  accurateStt?: boolean;           // T47.3: the larger recognition model is in use
  accurateSttOk?: boolean;         // T47.3: the recognition runs on a video card with enough memory for it
  lighterStt?: boolean;            // M54: "Lighter" in "commands": stt-base instead of stt-small
  weakPc?: boolean;                // M49: no 4 GB video card and less than 16 GB of RAM (DATA_MODEL.md 12.2)
  smartAnswers?: boolean;          // M49: the model answers; off only on a weak PC
  commandsOnly?: boolean;          // M49: the model is neither downloaded nor started, phrases go to the tables
  mode?: VoiceMode;                // T54.1: the mode in force on this PC (commandsOnly = mode "commands")
  sttKeepLoaded?: boolean;         // T54.2: off in "commands" by default: the recognition leaves after 60 s without speech
  hotkeyHold?: boolean;            // T54.6: hold the voice chord to talk, release to end the recording
  speechLangs?: string[];          // M51, D-60: the main language of speech, then at most one more; empty: the interface language
  speechNotice?: boolean;          // D-60: show "voice.speech_langs_notice" until voice_set({ speechNoticeSeen: true })
  speechUpdateBytes?: number;      // M56: still to download for these languages while voice control works with earlier files
  recognitionUpgradeBytes?: number; // T80.19: only the better recognition of Russian is missing: offered, never fetched by itself
  recognitionUpgradeProgress?: VoiceStatus["progress"]; // T80.19: that download runs; `state` stays as it is
  speechFiles?: Record<string, number>; // T58.1: chosen languages whose recognition is on the disk → bytes "Delete" frees (0: shared with another chosen one)
  kkCommandsBytes?: number;        // T64.5: the download of "Commands: more accurate" for Kazakh (Vosk), from the manifest
  keepPhrases?: boolean;           // M51: the phrase journal of this PC (off by default)
  nameCheck?: boolean;             // T48.3b: the second check of the wake word by the text (off by default)
}
/** T28.2: the reason of a failure of voice control. */
export type VoiceErrorReason = "vram" | "ram" | "model_file" | "port" | "crash" | "mic" | "stt";
/** T28.3: a step of `Check voice`; `voice_self_check` returns all four, the window event `voice-check` carries every change. */
export interface VoiceCheckStep {
  id: "mic" | "stt" | "model" | "action";
  state: "pending" | "running" | "ok" | "error";
  durationMs?: number;
  detail?: string;                 // the level, the recognised text, the tool, what would be done (English)
  reason?: VoiceErrorReason;
  error?: string;                  // English; `errorKey` translates a fixed phrase
  errorKey?: string;
  silent?: boolean;                // the microphone works and gave only zeros (T35.5)
  quiet?: boolean;                 // M49: the mic step heard sound with a peak under 0.02: offer `ms-settings:sound`
  understood?: { text: string; key?: string; args?: Record<string, string> };   // the action step, for translation
  confirm?: boolean;               // the action would ask for a "yes" first
  listening?: boolean;             // the microphone is open for the phrase: speak now
}
/** M22 (DATA_MODEL.md 13.7): the rows of the Reminders window. */
/** 0.23 (DATA_MODEL.md 13.4): a repeating reminder; absent = once. */
export type ReminderRepeat = "daily" | "weekdays" | "weekly";
export interface ReminderRow {
  id: string;
  text: string;
  at: string;           // of a series: the next time it fires
  done: boolean;
  repeat?: ReminderRepeat;
}
export interface ListRow {
  id: string;
  name: string;
  items: { id: string; text: string; done: boolean }[];
}
export interface MemoryFact {
  id: string;
  text: string;
  createdAt: number;
}
/** `dictation.json`: what starts a dictation, whether the text is tidied, and the words whisper should know (at most 500 of 60 characters). */
export type DictationTrigger = { kind: "doubleCtrl" } | { kind: "chord"; keys: string[] } | { kind: "hold"; keys: string[] } | { kind: "off" };
/** T62.F (DATA_MODEL.md 23): what starts a dictation with translation: a double Shift, a shortcut (key names) or nothing (`null`). */
export type TranslateHotkey = "double_shift" | string[] | null;
/** `media.lyrics.pcOverlay` (DESIGN.md 4.17): the window of the words on the PC. Unknown values read as `auto`. */
export type LyricsPcOverlay = "off" | "auto" | "always";
export interface LyricsStatus {
  enabled: boolean;
  pcOverlay: LyricsPcOverlay;
}
/** M63: one line of the card; only for showing, what runs is kept by the PC. */
export interface ShowStep {
  kind: "launch" | "windows_layout" | "action" | "media_play" | "skipped";
  label: string;
  icon?: string;
}
export interface ShowState {
  recording: boolean;
  seconds: number;
  steps: number;
}

export interface DictationSettings {
  trigger: DictationTrigger;
  mode: "clean" | "raw";
  dictionary: string[];
}

/** T30.8: `ha_get`. */
export interface HaStatus {
  url: string;
  hasToken: boolean;
  connected: boolean;
  error?: string;
  entities: { id: string; name: string; enabled: boolean }[];
}

/** T30.1: one meeting note (a Markdown file of the PC). */
export interface NoteEntry {
  id: string;
  title: string;
  date: string;         // "2026-11-27 14:05"
  markdown: string;
  durationSec?: number; // the length of the recording; absent for a file the agent did not record
}

export interface VoiceSetArgs {
  model?: VoiceModelTier;
  hotkey?: string[];
  keepLoaded?: boolean;
  unloadAfterMin?: number;
  speak?: boolean;
  followUpSec?: number;
  startSound?: boolean;
  speechPercent?: number;
  phoneButton?: boolean;
  mic?: string;
  lightStt?: boolean;
  accurateStt?: boolean;
  lighterStt?: boolean;            // M54: stt-base in "commands"
  smartAnswers?: boolean;          // M49: the light model on the processor of a weak PC
  mode?: VoiceMode;                // T54.1: "Voice → Mode"
  sttKeepLoaded?: boolean;         // T54.2: keep the recognition loaded between commands
  hotkeyHold?: boolean;            // T54.6: "Hold to talk"
  speechLangs?: string[];          // M51, D-60: one or two of the 11 codes, the main one first; more is invalid_args
  speechNoticeSeen?: boolean;      // D-60: "Got it" under the message about the two languages
  keepPhrases?: boolean;           // M51: "Keep phrases to improve recognition"
  nameCheck?: boolean;             // T48.3b
}

/** M32 (T32.1): the wake word "Aisana". */
export type WakeSensitivity = "low" | "medium" | "high";
export interface WakeStatus {
  enabled: boolean;
  sensitivity: WakeSensitivity;
  installed: boolean;
  state: "off" | "downloading" | "starting" | "listening" | "paused" | "error";
  reason: string | null;
  percent: number | null;   // only while downloading
  heard: number;            // detections since the agent started (the indicator of "Say Aisana")
  testing: boolean;
  size?: number;            // bytes downloaded the first time, from the manifest; absent when it is not known (T72.9)
  silent: boolean;          // listening, but the microphone sent only silence in the last 5 s
  micSilent?: boolean;      // M49: only zeros for 10 s or longer: "The microphone gives silence — check …"
}

/** M32 (T32.2): `calendar_get`. The saved link never comes back: `masked` shows the server and nothing of the secret. */
export interface CalendarStatus { connected: boolean; host: string | null; masked: string | null; info: CalendarInfo | null }

/** M32 (T32.3): the mini panel of the tray. */
export interface TrayFavorite { id: Id; label: string; icon: string; active: boolean; confirm: boolean }
export interface TrayState {
  media: MediaInfo | null;
  volume: number | null;
  muted: boolean | null;
  micMuted: boolean | null;
  favorites: TrayFavorite[];
  nextEvent: CalendarEvent | null;
  icons: Record<string, string> | null;
}

/** M47 (T47.2 / T47.2b): Voice training session types (PROTOCOL.md В§IPC M47). */
export type TrainPhraseKind = "command" | "wake" | "casual";
export interface TrainPhrase {
  id: number;
  text: string;
  kind: TrainPhraseKind;
}
export interface TrainEvent {
  session: string;
  id?: number;
  state: "listening" | "done" | "empty" | "working";
  /** Microphone level 0..1 when `state === "listening"`, sent at up to 20 Hz. */
  level?: number;
}
export interface VoiceTrainStatus {
  trained: boolean;
  at: number | null;
  keptRecordings: number;
  /** T48.3b: tuned for the old name; true once. */
  retrainAsk?: boolean;
}
export interface VoiceTrainStartResult {
  session: string;
  phrases: TrainPhrase[];
}
export interface VoiceTrainResult {
  before: number;
  after: number;
  of: number;
}

export interface IpcCommands {
  voice_train_status(): { trained: boolean; at: number | null; keptRecordings: number; retrainAsk?: boolean };
  voice_train_start(): { session: string; phrases: TrainPhrase[] };   // an error string when voice control is not installed
  voice_train_record(args: { session: string; id: number }): void;   // one phrase until the end of speech, at most 8 s
  voice_train_finish(args: { session: string; keepRecordings: boolean }): { before: number; after: number; of: number };
  voice_train_cancel(args: { session: string }): void;               // the recordings are removed at once
  face_get(): FaceInfo;                                              // M48 (T48.4): the first frame; then the event `face` (FaceInfo, level up to 20 a second)
  wake_get(): WakeStatus;
  wake_set(args: { enabled: boolean; sensitivity: WakeSensitivity }): WakeStatus; // the first time on downloads the files
  wake_test(args: { on: boolean }): WakeStatus;                // 15 s: a detection is only counted
  calendar_get(): CalendarStatus;
  automations_get(): Automation[];                             // M75 (DATA_MODEL.md 25): newest first
  automation_upsert(args: { automation: AutomationDraft }): Automation;
  automation_delete(args: { id: string }): void;
  automation_run_now(args: { id: string }): Automation;
  automation_options(): AutomationOptions;                     // what the lists of the editor offer
  calendar_set(args: { url: string }): CalendarStatus;         // "" removes the calendar
  calendar_refresh(): void;
  tray_state(): TrayState;
  tray_press(args: { actionId: Id }): void;                    // a favourite or "Join" of an event
  tray_volume(args: { percent: number }): void;
  tray_mute(args: { mic: boolean }): void;
  tray_open_settings(): void;
  tray_favorites_get(): { chosen: boolean; favorites: Id[] };
  tray_favorites_set(args: { favorites: Id[] }): void;         // at most 6 ids of actions
  ha_get(): HaStatus;                                          // T30.8: Home Assistant; the token itself never reaches the window
  ha_set_config(args: { url: string; token: string; entities: string[] }): void;  // empty token keeps the stored one; empty url removes
  ha_test(args: { url: string; token: string }): number;       // the number of entities the server answers with
  memory_close(args: { pid: number }): void;                   // T30.2: "Close" in the memory list of the island (asks first)
  notes_list(): NoteEntry[];                                   // T30.1: meeting notes, the newest first
  notes_delete(args: { id: string }): void;
  notes_open_folder(): void;
  notes_stop(): boolean;                                       // the stop button of the island
  notes_keep_audio_get(): boolean;                             // `config.notes.keepAudio` (off by default)
  notes_keep_audio_set(args: { keep: boolean }): boolean;
  voice_status(): VoiceStatus;
  voice_recent(): { heard: string; result: "done" | "failed" | "not_understood" | "cancelled"; at: number }[]; // DESIGN §10.4; then the event `voice_recent_changed`
  voice_text(args: { text: string }): { id: string };          // T71.3s: a request typed in the Talk screen; errors `invalid_args`, `busy`
  tasks_recent(): TaskCard[];                                  // the cards of the Talk screen, newest first, <= 30; then the event `task_changed` (one TaskCard)
  task_stop(args: { id: string }): void;                       // "Stop" of a card
  voice_listen(args?: { mode?: "send" | "draft" }): { id: string } | null; // island "Retry" after "Heard nothing" (no args: as if the hotkey were pressed); T72.7 with `mode`: the orb of the Talk field - partial words come in `voice-pill` (`heard`, >= 4 times a second while it records), `draft` ends with the event `voice_draft`, `busy` while another request runs
  voice_listen_stop(args: { id: string }): void;               // T72.7: `draft` ends now and gives its words; `send` is given up
  assist_get(): AssistInfo;                                   // T72.6: "Only show" (memory only) and "Do not touch" (`config.assist.blockedApps`); then the event `assist_changed` (AssistInfo)
  assist_set(args: { showOnly?: boolean; blockedApps?: string[] }): void; // blockedApps: <= 50 names of exe, each <= 64, no path; else `invalid_args`
  island_keyboard(args: { on: boolean }): void;                 // T79.3: the island takes the keyboard while a field of it is typed into
  island_smart_done(args: { id: string }): void;               // T80.9: the line of a smart task that ended is closed or its time is up
  text_tool_get(): TextTool | null;                             // T79.3 (PROTOCOL 11); then the event `aisana://text_tool`
  text_tool_open(): TextTool;                                   // over the selection; nothing selected: `empty`
  text_tool_run(args: { id: string; action: NonNullable<TextTool["action"]>; lang?: string; source?: string }): void; // source <= 6000, lang only for translate
  text_tool_stop(args: { id: string }): void;
  text_tool_close(args: { id: string }): void;
  text_tool_copy(args: { id: string }): void;
  text_tool_replace(args: { id: string }): "replaced" | "copied";
  task_refine(args: { id: string; text: string }): void;        // T80: 1..500 characters, taken like words said about the task; `not_running`
  smart_get(): SmartMode;                                       // T80 (PROTOCOL 11); then the event `aisana://smart` (SmartMode)
  smart_set(args: { use?: SmartMode["use"]; model?: string; effort?: SmartMode["effort"] }): SmartMode; // `consent_required`, `not_ready`, `invalid_args`
  smart_consent(args: { yes: boolean }): SmartMode;             // false takes it back and switches the mode off
  smart_sign_in(): SmartMode;                                   // ChatGPT only: the browser opens, ten minutes
  smart_sign_in_cancel(): SmartMode;
  smart_sign_out(): SmartMode;                                  // deletes the sign-in of ChatGPT on this PC
  mcp_info(): McpInfo;                                         // T73.1 (PROTOCOL 11); then the event `mcp_changed` (McpInfo)
  mcp_set(args: { on: boolean }): void;                        // the first "on" makes the token; "off" closes the session
  mcp_command(args: { agent: "claude" | "codex" | "antigravity" }): McpCommand; // an error until the server was switched on once
  mcp_reset(): void;                                           // "Disconnect": a new token, the session is closed
  voice_enable(): VoiceStatus;                                 // Turn on voice control / Retry
  voice_cancel(): VoiceStatus;
  voice_smart_download(): VoiceStatus;                         // T78.14: fetches only the smart answers; done: the mode becomes "ai" by itself
  voice_smart_pause(): VoiceStatus;                            // T78.14: stops that download; what was downloaded stays
  island_open_answer(): void;                                  // T53.7: a click on the answer in the tray panel: the island shows it whole
  voice_redownload(): VoiceStatus;                             // T28.2: removes the damaged model file and downloads it again
  voice_self_check(): VoiceCheckStep[];                        // T28.3: microphone, recognition, model, dry run; nothing is executed
  task_answer(args: { id: string; text: string; ask?: string }): void;       // T73.6: the answer to ask_user, from the card itself
  voice_confirm(args: { id: string; yes: boolean; ask?: string }): void;     // the Yes/No of the PC pill (the pill window arrives with C2)
  voice_choose(args: { id: string; ask: string; index: number }): void;      // T76.6 / T76.7: 0-based choice index only, never names
  voice_timers_get(): VoiceTimer[];                            // T78.1: ordered by the end; then the event `aisana://voice_timers` (the same list, only on a change)
  voice_timer_change(args: { id: string; op: "add1" | "add5" | "cancel" | "dismiss" }): void; // an unknown id is ignored
  voice_action(args: { kind: "copy" | "insert" | "speak" | "again" | `lang:${string}` }): void; // T26.3: a button under the shown answer; the PC decides what it does
  voice_context_get(): boolean;                                 // T26.7: hints by the active program when the island opens (off by default)
  voice_context_set(args: { enabled: boolean }): boolean;
  island_config_get(): IslandSettings;                          // T29.5: `config.island`
  island_config_set(args: { restingMode?: IslandSettings["restingMode"]; barHeight?: number; barPosition?: IslandSettings["barPosition"] }): IslandSettings;
  voice_speak_reply(args: { text: string }): void;               // T29.8: the shown answer, spoken when "answer aloud" is on
  voice_context_pack_status(): VisionPack;                       // T29.13b: the Screen help package
  voice_context_pack_download(): VisionPack;
  voice_context_pack_remove(): VisionPack;
  voice_duck_get(): boolean;                                    // T29.3: `voice.duckMusic` (on by default)
  voice_duck_set(args: { enabled: boolean }): boolean;
  voice_translate_get(): string | null;                         // T62.5: `voice.dictation.translateTo`
  voice_translate_set(args: { to: string | null }): string | null;
  voice_translate_hotkey_get(): TranslateHotkey;                  // T62.F: `voice.dictation.translateHotkey`
  voice_translate_hotkey_set(args: { hotkey: TranslateHotkey }): TranslateHotkey; // an invalid shortcut is an error string
  // M63, "show me once" (PROTOCOL.md "IPC M63"); the event `show_state` carries `ShowState`.
  show_start(): { ok: boolean };
  show_stop(args: { name: string }): { steps: ShowStep[] };
  show_save(args: { name: string; steps: ShowStep[] }): { sequenceId: string };
  show_cancel(): { ok: boolean };
  show_state_get(): ShowState;
  show_pending(): { name: string; steps: ShowStep[] } | null;   // the card of a recording that the voice ended
  voice_notices_get(): boolean;                                 // T27.8: short notes of the island about the PC; on by default
  voice_notices_set(args: { enabled: boolean }): boolean;
  guide_control(args: { kind: "next" | "back" | "stop" | "done" }): void;  // T27.5: a button of the guide card; the PC decides what it means
  guides_list(): SavedGuide[];                                  // T27.6: the saved guides (recipes), local files
  guides_rename(args: { id: string; goal: string }): void;
  guides_delete(args: { id: string }): void;
  modes_list(): WorkMode[];                                     // T27.10: the work modes; the PC starts only the programs written in them
  modes_save(args: { mode: WorkMode; originalName?: string }): void;
  modes_delete(args: { name: string }): void;
  voice_set_model_tier(args: { model: "light" | "standard" | "9b" }): VoiceModelTier; // T27.7: one model at a time; the server restarts
  voice_chip(args: { command: "translate" | "explain" | "reply" | "error" }): void; // a tap on a hint chip; the PC decides what it does
  media_control(args: { kind: "prev" | "play_pause" | "next" | "mute" }): void;         // T26.F.10: a media button of the island; same operations as the deck buttons
  island_media_seek(args: { positionSec: number }): boolean;      // T35.7: moves the current media session (clamped to the track); false = the player did not take it
  island_lyrics_mode(args: { mode: LyricsPcOverlay }): void;      // T35.8: `media.lyrics.pcOverlay` from the island; the island shows it at once
  island_rect(args: { x: number; y: number; width: number; height: number }): void;                         // T26.4: the visible panel of the island; the rest of its window lets clicks through
  voice_stop(args: Record<string, never>): void;               // the stop button of the PC pill: end the recording now (12.6a)
  voice_remove(): VoiceStatus;
  voice_speech_delete(args: { lang: string }): VoiceStatus;    // T58.1: deletes the recognition only this chosen language needs; the PC picks the files
  voice_set(args: VoiceSetArgs): VoiceStatus;                  // an invalid hotkey is an error string
  youtube_status(): YoutubeStatus;
  youtube_login_start(): { userCode: string; verificationUri: string; expiresAt: number };   // needs the client id and the secret; an error is a string
  youtube_logout(): void;
  set_youtube_secret(args: { secret: string }): void;           // encrypts with DPAPI and saves; "" removes the secret
  twitch_status(): TwitchStatus;
  twitch_login_start(): { userCode: string; verificationUri: string; expiresAt: number };   // needs the client id in the config; an error is a string
  twitch_logout(): void;
  cc_status(): CcStatus;                                     // M16
  cc_install(): CcStatus;                                      // M16, DATA_MODEL.md 6.8; an error is a string
  cc_uninstall(): CcStatus;                                    // M16
  get_status(): AgentStatus;
  get_update_status(): UpdateStatus;                           // M14: the answer of the last check (ARCHITECTURE.md 8a)
  apk_qr(): { svg: string; url: string };                      // T70.6a: the phone app as a QR code; both empty without a network
  check_updates(): UpdateStatus;                               // M14: `Check now`: asks GitHub at once
  open_release(args: { url: string }): void;                   // M14: `Download`; only release pages of the project are opened
  get_config(): ConfigFile;
  save_config(args: { config: ConfigFile }): SaveResult;       // port/bind apply after restart_server
  restart_server(): AgentStatus;
  ai_remove_rule(args: { id?: string }): void;                // forgets one rule of "Always allow", or all of them without `id`
  diagnose_connection(): DiagCheck[];                          // the Phone tab's `Check connection`
  fix_firewall(): void;                                        // adds the Windows Firewall rule (UAC)
  regenerate_api_token(): { apiToken: string };
  get_actions(): ActionsFile;
  save_actions(args: { actions: ActionsFile }): SaveResult;
  get_layout(): LayoutFile;
  save_layout(args: { layout: LayoutFile }): SaveResult;
  test_action(args: { actionId: Id }): { ok: boolean; error?: string };
  start_pairing(): PairingInfo;                                // cancels the previous active code
  cancel_pairing(): void;
  list_devices(): DeviceInfo[];
  revoke_device(args: { deviceId: Id }): void;
  set_can_approve(args: { deviceId: Id; allowed: boolean }): boolean;   // M18: `Can answer Claude Code`
  send_test_notification(): void;                              // title "Aisana test", level "info", source "aisana"
  list_window_apps_named(): { exe: string; name: string }[];   // T72.8: the same programs with a readable name (the description of the exe file, else the file name)
  list_window_apps(): string[];                              // M11: exe names (lower case, unique, sorted) of processes with visible top-level windows, without aisana-agent.exe
  get_templates(): PageTemplate[];                             // M11: DATA_MODEL.md 7
  add_template(args: { templateId: string }): SaveResult;      // M11: adds the template's actions and page, saves both files
  open_config_dir(): void;
  open_logs_dir(): void;                                       // opens <configDir>\logs
  take_file_notices(): string[];                               // T77.6: files kept as .broken and not spoken of yet; asking forgets them
  open_sound_settings(): void;                                 // M49: opens ms-settings:sound (a quiet microphone)
  list_installed_apps(): InstalledApp[];                       // M12: Start menu shortcuts, DATA_MODEL.md 8
  refresh_program_icons(): { updated: number; failed: number };  // M14: DATA_MODEL.md 8.1; saves the layout when updated > 0
  wallpaper_get(args: { file: string }): string | null;          // T74.1: data URL; null while not on this PC
  wallpaper_fetch(args: { id: string }): void;                     // T74.1: downloads a chosen wallpaper (SHA-256 checked)
  count_lowres_icons(): number;                                  // M14: program buttons with a PNG icon < 256 px (the Sharpen line of Look)
  describe_program(args: { path: string }): InstalledApp | { error: string };  // M14: .exe / .lnk -> program (name, target, arguments, icon)
  icon_from_program(args: { path: string }): { icon: string } | { error: string };  // M12: icon of an exe -> "img:<hash16>"
  icon_from_image(args: { path: string }): { icon: string } | { error: string };    // M12: png/jpg/ico/bmp -> "img:<hash16>"
  icon_from_svg(args: { svg: string }): { icon: string } | { error: string };         // M13: an SVG from the icon library -> "img:<hash16>" (DATA_MODEL.md 8.4)
  is_first_run(): boolean;                                     // M13: nothing paired and the layout is untouched (DESIGN.md 4.4)
  get_icon_preview(args: { icon: string }): string | null;     // M12: data URL for the settings window
  search_place(args: { query: string }): PlaceResult[] | { error: string };   // M15: Open-Meteo geocoding, up to 5 results, query 2..80 chars
  refresh_weather(): WeatherInfo | { error: string };           // M15: update now (button in the window)
  set_obs_password(args: { password: string }): void;           // M15: encrypts with DPAPI and saves; "" removes the password
  set_mail_password(args: { accountId: Id; password: string }): void; // M17: encrypts with DPAPI and saves for that mailbox; "" removes it
  lists_get(): ListRow[];                                       // M22 (DATA_MODEL.md 13.7): every list with all its items, for the editor and the Reminders window
  reminders_get(): ReminderRow[];                               // every reminder, finished ones too, soonest first
  reminder_upsert(args: { id?: string; text: string; at: string; repeat?: ReminderRepeat | "once" }): ReminderRow; // no id = new; at: local YYYY-MM-DDTHH:MM; only ids the PC issued
  reminder_delete(args: { id: string }): void;
  list_upsert(args: { id?: string; name: string; items: { id?: string; text: string; done: boolean }[] }): ListRow; // no id = new list; items replace the old ones
  list_delete(args: { id: string }): void;
  memory_get(): MemoryFact[];                                   // the facts of More -> Voice -> Memory
  memory_update(args: { id: string; text: string }): MemoryFact;
  memory_delete(args: { id: string }): void;
  memory_clear(): void;                                         // Forget all
  lyrics_get(): LyricsStatus;                                   // M24 (DATA_MODEL.md 14): the switch of the song lyrics, off by default
  lyrics_overlay_set(args: { mode: LyricsPcOverlay }): LyricsStatus; // 0.30: the lyrics window on the PC (off | auto | always)
  lyrics_set(args: { enabled: boolean }): LyricsStatus;       // on sends the artist, the title and the length of a song to lrclib.net; off clears the lyrics on the phones
  voice_dictation_get(): DictationSettings;
  voice_dictation_set(args: DictationSettings): DictationSettings; // an invalid shortcut is an error string; the answer is what was saved
  mail_check_now(): void;                                       // M17: looks at the mailboxes at once
  mail_test(args: { accountId: Id }): MailTestResult;           // T31.2: checks one saved mailbox step by step; a success retries a refused sign-in
  mail_status(): MailAccountStatus[];                           // T31.2: how the last round went; empty while no widget or variable needs mail
  window_first_frame(): void;                                   // T31.5: the settings window drew its first frame (timed in the log)
  preview_problem_report(): { name: string; text: string }[];   // T37.3: runs the voice check, builds the report without secrets and shows it; writes and sends nothing
  save_problem_report(): string;                                // T31.3: writes the report that was shown to the desktop, answers its path; sends nothing
  backup_export(args: { path: string }): string;                // T31.4: writes a .decka without secrets, answers its path
  backup_preview(args: { path: string }): BackupPreview;        // checks the file and says what would change; writes nothing
  backup_apply(args: { path: string; digest: string }): BackupRestored; // restores the previewed file after making a safety copy
  network_status(): NetworkStatus;                             // M18: usb / private / public and the allowPublic switch
  windows_notifications_status(): WindowsNotificationsStatus;   // M17: the switch, what Windows says about the access, the apps seen so far
  obs_status(): ObsStatus;                                      // M15: for the window (pick a scene / audio input when making keys)
}
export interface PlaceResult { name: string; country: string; region?: string; lat: number; lon: number; }
export interface ObsStatus { connected: boolean; error?: string; scenes: string[]; inputs: string[]; }
