// Harness of tools/voice-shots.mjs: draws the real PC pill (agent) and the real phone screens, widgets, and voice controls (client).
import React from "react";
import { createRoot } from "react-dom/client";
import pkg from "../../package.json";
import canvaTpl from "../../shared/templates/canva.json";
import { setLanguage, type Language } from "@aisana/shared";
import { recordSys, resetSysHistory } from "@aisana/ui";
import VoiceFab from "../../client/src/voice/VoiceFab";
import VoiceConfirmSheet from "../../client/src/voice/VoiceConfirmSheet";
import { setState } from "../../client/src/store/store";

/** Three events of today, in the shape of the section `calendar`. */
const TODAY = new Date().toLocaleDateString("sv-SE");
const DEMO_EVENTS = [
  ["c1", "Ежедневный стендап", "10:00", "10:30", "Zoom"],
  ["c2", "Дизайн-ревью Aisana", "12:30", "13:15", "Google Meet"],
  ["c3", "1-on-1 с командой", "15:00", "15:30", null],
].map(([id, title, startTime, endTime, provider]) => ({ id, title, startTime, endTime, day: TODAY, start: 0, end: 0, allDay: false, ...(provider ? { meetingProvider: provider, joinActionId: `cal-join-${id}` } : {}) }));
const SAMPLE_ART = `data:image/svg+xml;utf8,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#e11d48"/><stop offset="100%" stop-color="#f59e0b"/></linearGradient></defs><rect width="128" height="128" fill="url(#g)"/><circle cx="64" cy="64" r="34" fill="#fff" fill-opacity="0.25"/></svg>')}`;

// The demo layout refers to a few actions that the default set does not have: simple stand-ins, so the editor shows no problems.
function demoActions(base: { version: number; actions: Record<string, Record<string, unknown>> }, lang: string, localize: boolean) {
  const stub = (name: string, op: string) => ({ name, type: "media", op });
  const merged: Record<string, Record<string, unknown>> = {
    ...base.actions,
    "mic-toggle": stub("Mic on", "mute"),
    shuffle: stub("Shuffle", "next"),
    "out-mute": stub("Mute", "mute"),
    "obs-record": stub("Record", "play_pause"),
    "go-live": stub("Go live", "play_pause"),
  };
  if (!localize) return { ...base, actions: merged };
  const tr: Record<string, [string, string, string]> = {
    "mic-toggle": ["Микрофон", "Mic on", "Микрофон"],
    shuffle: ["Перемешать", "Shuffle", "Араластыру"],
    "out-mute": ["Без звука", "Mute", "Дыбыссыз"],
    "obs-record": ["Запись", "Record", "Жазу"],
    "go-live": ["В эфир", "Go live", "Эфирге"],
    "media-play": ["Пауза / пуск", "Play / Pause", "Ойнату / кідірту"],
    "media-next": ["Следующий трек", "Next track", "Келесі трек"],
    "media-prev": ["Предыдущий трек", "Previous track", "Алдыңғы трек"],
    "vol-up": ["Громче", "Volume up", "Қаттырақ"],
    "vol-down": ["Тише", "Volume down", "Бәсеңдету"],
    "vol-mute": ["Выкл. звук", "Mute", "Дыбысты өшіру"],
    lock: ["Заблокировать ПК", "Lock PC", "ДК-ні құлыптау"],
    "task-manager": ["Диспетчер задач", "Task Manager", "Тапсырмалар менеджері"],
    notepad: ["Блокнот", "Notepad", "Блокнот"],
  };
  const idx = lang === "en" ? 1 : lang === "kk" ? 2 : 0;
  const out: Record<string, Record<string, unknown>> = {};
  for (const [id, act] of Object.entries(merged)) {
    out[id] = tr[id] ? { ...act, name: tr[id][idx] } : act;
  }
  return { ...base, actions: out };
}

const q = new URLSearchParams(location.search);
const scene = q.get("scene") ?? "pill";
const state = (q.get("state") ?? "listening") as "idle" | "listening" | "loading" | "recognizing" | "thinking" | "confirm" | "done" | "error";
if (q.get("lang")) Object.defineProperty(navigator, "language", { value: q.get("lang"), configurable: true });
setLanguage((q.get("lang") ?? "en") as Language);

const sample = {
  heard: q.get("heard") ?? "turn the volume up",
  reply: q.get("reply") ?? "Done",
  confirm: { text: "Lock the computer", key: "voice.confirm.lock" },
};
const info = {
  state,
  id: "0011223344556677",
  source: scene === "pill" ? "pc" : "phone",
  ...(state === "listening" ? {} : { heard: sample.heard }),
  ...(state === "done" || state === "error" ? { reply: sample.reply } : {}),
  ...(state === "confirm" ? { confirm: sample.confirm } : {}),
  ...(q.get("activity") ? { activity: q.get("activity") } : {}),
};

// M22 demo data (nothing personal): the next reminders and two lists.
const M22_LISTS = [
  { id: "a1b2c3d4e5f60718", name: "Shopping", items: [{ id: "1000000000000001", text: "Milk", done: true }, { id: "1000000000000002", text: "Bread", done: false }, { id: "1000000000000003", text: "Eggs", done: false }, { id: "1000000000000004", text: "Coffee beans", done: false }] },
  { id: "0f1e2d3c4b5a6978", name: "Trip", items: [{ id: "2000000000000001", text: "Passport", done: false }, { id: "2000000000000002", text: "Charger", done: true }] },
];
const M22_REMINDERS = [
  { id: "3000000000000001", text: "Call the dentist", at: "2026-11-25T16:30" },
  { id: "3000000000000002", text: "Morning standup", at: "2026-11-26T09:00", repeat: "weekdays" },
  { id: "3000000000000003", text: "Take vitamins", at: "2026-11-26T08:00", repeat: "daily" },
  { id: "3000000000000004", text: "Team weekly sync", at: "2026-11-30T11:00", repeat: "weekly" },
];

const root = createRoot(document.getElementById("root")!);
if (scene === "deck" || scene === "settings") {
  const [stateFx, actionsFx] = await Promise.all([import("../../shared/fixtures/state.m15.json"), import("../../shared/fixtures/actions.default.json")]);
  const fx = JSON.parse(JSON.stringify(stateFx.default)) as { layout: { display: Record<string, unknown>; pages: { items: unknown[] }[] }; [k: string]: unknown };
  fx.layout.display = { ...fx.layout.display, theme: q.get("theme") ?? "glass", wallpaper: q.get("wallpaper") ?? "interior", orientation: "landscape" };
  if (q.get("lang")) fx.layout.display = { ...fx.layout.display, language: q.get("lang") };
  const pack = q.get("pack");
  if (q.get("m22")) {
    fx.layout.pages[0]!.items = [
      { id: "w-rem", kind: "reminders", x: 0, y: 0, w: 3, h: 2 },
      { id: "w-l1", kind: "list", x: 3, y: 0, w: 2, h: 2, listId: M22_LISTS[0]!.id },
      { id: "w-l2", kind: "list", x: 5, y: 0, w: 2, h: 2, listId: M22_LISTS[1]!.id },
      { id: "w-l3", kind: "list", x: 0, y: 2, w: 2, h: 1, listId: "ffffffffffffffff" },
      { id: "w-rem2", kind: "reminders", x: 2, y: 2, w: 3, h: 1 },
    ];
    fx.reminders = { items: M22_REMINDERS };
    fx.lists = { lists: M22_LISTS };
    fx.layout.pages[0]!.items.push({ id: "w-media", kind: "media", x: 2, y: 3, w: 3, h: 1, prevAction: "media-prev", playAction: "media-play", nextAction: "media-next" });
  } else if (pack === "t48-widget") {
    const upright = q.get("orient") === "portrait";
    const assistantState = q.get("assistantState") ?? "idle";
    const assistantOff = q.get("assistantOff") === "1";
    const w = upright ? 2 : 4;
    const h = upright ? 3 : 2;
    fx.layout.display = {
      ...fx.layout.display,
      orientation: upright ? "portrait" : "landscape",
      ...(assistantOff ? { assistant: false } : { assistant: true }),
    };
    (fx.layout as Record<string, unknown>).grid = upright ? { cols: 4, rows: 7 } : { cols: 7, rows: 4 };
    fx.layout.pages[0]!.items = upright
      ? [
          { id: "t48-ast", kind: "assistant", x: 0, y: 0, w, h },
          { id: "t48-b1", kind: "button", x: 2, y: 0, w: 1, h: 1, label: "Музыка", icon: "lucide:music", actionId: "media-play", color: "#2563eb" },
          { id: "t48-b2", kind: "button", x: 3, y: 0, w: 1, h: 1, label: "Свет", icon: "lucide:lightbulb", actionId: "out-mute", color: "#7c3aed" },
          { id: "t48-b3", kind: "button", x: 2, y: 1, w: 1, h: 1, label: "OBS", icon: "lucide:video", actionId: "obs-record", color: "#dc2626" },
          { id: "t48-b4", kind: "button", x: 3, y: 1, w: 1, h: 1, label: "Микрофон", icon: "lucide:mic-off", actionId: "mic-toggle" },
          { id: "t48-m", kind: "media", x: 0, y: 3, w: 4, h: 1, prevAction: "media-prev", playAction: "media-play", nextAction: "media-next" },
          { id: "t48-w", kind: "weather", x: 0, y: 4, w: 2, h: 2 },
          { id: "t48-c", kind: "clock", x: 2, y: 4, w: 2, h: 2 },
        ]
      : [
          { id: "t48-ast", kind: "assistant", x: 0, y: 0, w, h },
          { id: "t48-b1", kind: "button", x: 4, y: 0, w: 1, h: 1, label: "Музыка", icon: "lucide:music", actionId: "media-play", color: "#2563eb" },
          { id: "t48-b2", kind: "button", x: 5, y: 0, w: 1, h: 1, label: "Свет", icon: "lucide:lightbulb", actionId: "out-mute", color: "#7c3aed" },
          { id: "t48-b3", kind: "button", x: 6, y: 0, w: 1, h: 1, label: "OBS", icon: "lucide:video", actionId: "obs-record", color: "#dc2626" },
          { id: "t48-b4", kind: "button", x: 4, y: 1, w: 1, h: 1, label: "Микрофон", icon: "lucide:mic-off", actionId: "mic-toggle" },
          { id: "t48-m", kind: "media", x: 0, y: 2, w: 4, h: 1, prevAction: "media-prev", playAction: "media-play", nextAction: "media-next" },
          { id: "t48-c", kind: "clock", x: 5, y: 1, w: 2, h: 1 },
          { id: "t48-w", kind: "weather", x: 4, y: 2, w: 3, h: 2 },
        ];
    fx.vars = { ...(fx.vars as Record<string, unknown>), "voice.ready": assistantState !== "pc_off" };
    if (assistantState === "listen") {
      fx.face = { state: "listen", level: 0.78 };
      fx.voice = { state: "listening", id: "v-t48", source: "phone", heard: "Открой календарь" };
    } else if (assistantState === "reply") {
      fx.face = { state: "speak", level: 0.65 };
      fx.voice = { state: "done", id: "v-t48", source: "phone", heard: "Что у меня на завтра?", reply: "В 10:00 еженедельный стендап с командой в Zoom." };
    } else if (assistantState === "confirm") {
      fx.face = { state: "ask" };
      fx.voice = { state: "confirm", id: "v-t48", source: "phone", heard: "Перезагрузи компьютер", confirm: { text: "Перезагрузить компьютер прямо сейчас?" } };
    } else if (assistantState === "pc_off") {
      fx.face = { state: "muted" };
      fx.voice = { state: "idle" };
    } else {
      fx.face = { state: "idle" };
      fx.voice = { state: "idle" };
    }
  } else if (q.get("orient") === "portrait") {
    fx.layout.display = { ...fx.layout.display, orientation: "portrait" };
    (fx.layout as Record<string, unknown>).grid = { cols: 4, rows: 7 };
    fx.layout.pages[0]!.items = [
      { id: "p-w", kind: "weather", x: 0, y: 0, w: 2, h: 2 },
      { id: "p-c", kind: "clock", x: 2, y: 0, w: 2, h: 2 },
      { id: "p-m", kind: "media", x: 0, y: 2, w: 4, h: 1, prevAction: "media-prev", playAction: "media-play", nextAction: "media-next" },
      { id: "p-v", kind: "volume", x: 0, y: 3, w: 4, h: 1, upAction: "vol-up", downAction: "vol-down", muteAction: "vol-mute" },
      { id: "p-b1", kind: "button", x: 0, y: 4, w: 1, h: 1, label: "Mic", icon: "lucide:mic", actionId: "mic-toggle" },
      { id: "p-b2", kind: "button", x: 1, y: 4, w: 1, h: 1, label: "Mute", icon: "lucide:volume-x", actionId: "out-mute", color: "#b45309" },
      { id: "p-b3", kind: "button", x: 2, y: 4, w: 1, h: 1, label: "REC", icon: "lucide:video", actionId: "obs-record", color: "#dc2626" },
      { id: "p-b4", kind: "button", x: 3, y: 4, w: 1, h: 1, label: "Live", icon: "lucide:rocket", actionId: "go-live" },
      { id: "p-s", kind: "sys", x: 0, y: 5, w: 4, h: 2, graph: true },
    ];
    (fx.media as Record<string, unknown>).art = SAMPLE_ART;
    (fx.media as Record<string, unknown>).album = "Hurry Up, We're Dreaming";
  } else if (pack === "sml1") {
    (fx.layout as Record<string, unknown>).grid = { cols: 8, rows: 6 };
    fx.layout.pages[0]!.items = [
      { id: "w-s", kind: "weather", x: 0, y: 0, w: 1, h: 1 },
      { id: "w-m", kind: "weather", x: 1, y: 0, w: 2, h: 2 },
      { id: "w-l", kind: "weather", x: 3, y: 0, w: 3, h: 2 },
      { id: "c-s", kind: "clock", x: 0, y: 1, w: 1, h: 1 },
      { id: "c-m", kind: "clock", x: 6, y: 0, w: 2, h: 2 },
      { id: "t-s", kind: "timer", x: 0, y: 2, w: 1, h: 1, presets: [25, 5] },
      { id: "v-s", kind: "volume", x: 1, y: 2, w: 2, h: 1, upAction: "vol-up", downAction: "vol-down", muteAction: "vol-mute" },
      { id: "t-m", kind: "timer", x: 3, y: 2, w: 2, h: 2, presets: [25, 10, 5] },
      { id: "v-m", kind: "volume", x: 5, y: 2, w: 3, h: 2, upAction: "vol-up", downAction: "vol-down", muteAction: "vol-mute" },
      { id: "c-l", kind: "clock", x: 0, y: 3, w: 3, h: 2 },
      { id: "t-l", kind: "timer", x: 5, y: 4, w: 3, h: 2, presets: [25, 15, 5] },
      { id: "v-l", kind: "volume", x: 0, y: 5, w: 5, h: 1, upAction: "vol-up", downAction: "vol-down", muteAction: "vol-mute" },
    ];
  } else if (pack === "sml2") {
    (fx.layout as Record<string, unknown>).grid = { cols: 8, rows: 5 };
    (fx.media as Record<string, unknown>).art = SAMPLE_ART;
    (fx.media as Record<string, unknown>).album = "Hurry Up, We're Dreaming";
    const nowMs = Date.now();
    fx.ai = {
      claude: { windows: [{ label: "5h", pct: 48, resetsAt: nowMs + 7200_000 }, { label: "7d", pct: 84, resetsAt: nowMs + 86400_000 * 2 }], updatedAt: nowMs },
      codex: { windows: [{ label: "30d", pct: 93, resetsAt: nowMs + 86400_000 * 5 }], plan: "Plus", updatedAt: nowMs },
      sessions: [{ id: "s1", project: "aisana", model: "Sonnet", ctxPct: 34, lastSeen: nowMs }],
      pending: [],
      history: [],
    };
    fx.layout.pages[0]!.items = [
      { id: "m-s", kind: "media", x: 0, y: 0, w: 2, h: 1, prevAction: "media-prev", playAction: "media-play", nextAction: "media-next" },
      { id: "m-m", kind: "media", x: 2, y: 0, w: 3, h: 1, prevAction: "media-prev", playAction: "media-play", nextAction: "media-next" },
      { id: "m-l", kind: "media", x: 0, y: 1, w: 4, h: 2, prevAction: "media-prev", playAction: "media-play", nextAction: "media-next" },
      { id: "s-s", kind: "sys", x: 5, y: 0, w: 3, h: 1 },
      { id: "s-l", kind: "sys", x: 4, y: 1, w: 4, h: 2 },
      { id: "ai-s", kind: "ai", x: 0, y: 3, w: 2, h: 1, show: "both" },
      { id: "ai-m", kind: "ai", x: 2, y: 3, w: 2, h: 2, show: "both" },
      { id: "ai-l", kind: "ai", x: 4, y: 3, w: 4, h: 2, show: "both" },
    ];
  } else if (pack === "sml3") {
    (fx.layout as Record<string, unknown>).grid = { cols: 8, rows: 5 };
    const nowMs = Date.now();
    fx.twitch = { connected: true, login: "aisana", live: true, viewers: 128, followers: 4200, title: "Coding Aisana UI", game: "Software", startedAt: nowMs - 3600_000 };
    fx.youtube = { connected: true, channel: "Aisana", live: false, viewers: 0, subscribers: 8900 };
    fx.battery = { devices: [{ kind: "pc", name: "PC", pct: 86 }, { kind: "bt", name: "Headset", pct: 18 }, { kind: "bt", name: "Mouse", pct: 7 }], updatedAt: nowMs };
    fx.mail = { accounts: [{ id: "m1", name: "Work", unread: 4 }, { id: "m2", name: "Personal", unread: 0 }], updatedAt: nowMs };
    fx.reminders = { items: M22_REMINDERS };
    fx.lists = { lists: M22_LISTS };
    fx.statuses = [{ id: "st1", label: "Build", state: "ok", text: "passed", source: "push", updatedAt: nowMs }, { id: "st2", label: "Deploy", state: "running", text: "1m", source: "check", updatedAt: nowMs }];
    fx.notifications = [{ id: "1", ts: nowMs - 120_000, title: "GitHub", body: "PR merged into main", level: "success", source: "github" }];
    fx.layout.pages[0]!.items = [
      { id: "o-l", kind: "obs", x: 0, y: 0, w: 2, h: 2 },
      { id: "tw-l", kind: "twitch", x: 2, y: 0, w: 3, h: 2 },
      { id: "yt-m", kind: "youtube", x: 5, y: 0, w: 3, h: 1 },
      { id: "bt-m", kind: "battery", x: 5, y: 1, w: 3, h: 1 },
      { id: "ml-m", kind: "mail", x: 0, y: 2, w: 2, h: 2 },
      { id: "rm-l", kind: "reminders", x: 2, y: 2, w: 3, h: 2 },
      { id: "ls-l", kind: "list", x: 5, y: 2, w: 3, h: 2, listId: M22_LISTS[0]!.id },
      { id: "st-m", kind: "statuses", x: 0, y: 4, w: 4, h: 1, title: "Checks" },
      { id: "nt-m", kind: "notifications", x: 4, y: 4, w: 4, h: 1 },
    ];
  } else if (pack === "empty") {
    (fx.layout as Record<string, unknown>).grid = { cols: 8, rows: 5 };
    fx.weather = null;
    fx.sys = null;
    fx.ai = null;
    fx.media = null;
    fx.obs = null;
    fx.twitch = null;
    fx.youtube = null;
    fx.battery = null;
    fx.mail = null;
    fx.reminders = { items: [] };
    fx.lists = { lists: [] };
    fx.statuses = [];
    fx.notifications = [];
    fx.layout.pages[0]!.items = [
      { id: "e-w", kind: "weather", x: 0, y: 0, w: 2, h: 2 },
      { id: "e-s", kind: "sys", x: 2, y: 0, w: 2, h: 2 },
      { id: "e-a", kind: "ai", x: 4, y: 0, w: 2, h: 2, show: "both" },
      { id: "e-m", kind: "media", x: 6, y: 0, w: 2, h: 2 },
      { id: "e-o", kind: "obs", x: 0, y: 2, w: 2, h: 2 },
      { id: "e-t", kind: "twitch", x: 2, y: 2, w: 2, h: 2 },
      { id: "e-y", kind: "youtube", x: 4, y: 2, w: 2, h: 2 },
      { id: "e-b", kind: "battery", x: 6, y: 2, w: 2, h: 2 },
      { id: "e-ml", kind: "mail", x: 0, y: 4, w: 2, h: 1 },
      { id: "e-rm", kind: "reminders", x: 2, y: 4, w: 2, h: 1 },
      { id: "e-ls", kind: "list", x: 4, y: 4, w: 2, h: 1 },
      { id: "e-nt", kind: "notifications", x: 6, y: 4, w: 2, h: 1 },
    ];
  } else if (pack === "m24-lyrics-sync" || pack === "m24-lyrics-plain") {
    const synced = pack === "m24-lyrics-sync";
    (fx.layout as Record<string, unknown>).grid = { cols: 6, rows: 3 };
    fx.layout.pages[0]!.items = [
      { id: "m4-1", kind: "media", x: 0, y: 0, w: 4, h: 2, prevAction: "media-prev", playAction: "media-play", nextAction: "media-next" },
      { id: "m4-w", kind: "weather", x: 4, y: 0, w: 2, h: 2 },
      { id: "m4-b1", kind: "button", x: 0, y: 2, w: 1, h: 1, label: "Mic", icon: "lucide:mic", actionId: "mic-toggle" },
      { id: "m4-b2", kind: "button", x: 1, y: 2, w: 1, h: 1, label: "Mute", icon: "lucide:volume-x", actionId: "out-mute" },
      { id: "m4-v", kind: "volume", x: 2, y: 2, w: 4, h: 1, upAction: "vol-up", downAction: "vol-down", muteAction: "vol-mute" },
    ];
    (fx.media as Record<string, unknown>).art = SAMPLE_ART;
    (fx.media as Record<string, unknown>).playing = false;
    (fx.media as Record<string, unknown>).positionSec = 14;
    fx.lyrics = {
      trackKey: "0123456789abcdef",
      synced,
      offsetMs: 500,
      lines: [
        { ...(synced ? { t: 4000 } : {}), text: "Waiting in a car" },
        { ...(synced ? { t: 9000 } : {}), text: "Waiting for a ride in the dark" },
        { ...(synced ? { t: 14000 } : {}), text: "The night city grows" },
        { ...(synced ? { t: 19000 } : {}), text: "Looking at the neon glow" },
        { ...(synced ? { t: 24000 } : {}), text: "Searching for the morning light" },
      ],
    };
  } else if (pack === "m24-weather-hourly") {
    (fx.layout as Record<string, unknown>).grid = { cols: 6, rows: 3 };
    fx.layout.pages[0]!.items = [
      { id: "wh-1", kind: "weather", x: 0, y: 0, w: 3, h: 2 },
      { id: "wh-c", kind: "clock", x: 3, y: 0, w: 3, h: 2 },
      { id: "wh-v", kind: "volume", x: 0, y: 2, w: 6, h: 1, upAction: "vol-up", downAction: "vol-down", muteAction: "vol-mute" },
    ];
    (fx.weather as Record<string, unknown>).hourly = [
      { time: "13:00", temp: 8, code: 1, isDay: true },
      { time: "14:00", temp: 9, code: 2, isDay: true },
      { time: "15:00", temp: 8, code: 2, isDay: true },
      { time: "16:00", temp: 6, code: 3, isDay: true },
      { time: "17:00", temp: 4, code: 61, isDay: false },
      { time: "18:00", temp: 3, code: 61, isDay: false },
    ];
  } else if (pack === "m24-rem-repeat") {
    (fx.layout as Record<string, unknown>).grid = { cols: 6, rows: 3 };
    fx.reminders = { items: M22_REMINDERS };
    fx.layout.pages[0]!.items = [
      { id: "rr-1", kind: "reminders", x: 0, y: 0, w: 4, h: 2 },
      { id: "rr-c", kind: "clock", x: 4, y: 0, w: 2, h: 2 },
      { id: "rr-v", kind: "volume", x: 0, y: 2, w: 6, h: 1, upAction: "vol-up", downAction: "vol-down", muteAction: "vol-mute" },
    ];
  } else if (pack === "g-landscape" || pack === "g-portrait") {
    // T32.G: the editor with what broke in it - template keys, a folder, "back", the dot of a recording, narrow widgets.
    const upright = pack === "g-portrait";
    const grid = upright ? { cols: 4, rows: 7 } : { cols: 7, rows: 4 };
    (fx.layout as Record<string, unknown>).grid = grid;
    if (upright) fx.layout.display = { ...fx.layout.display, orientation: "portrait" };
    const { default: canva } = await import("../../shared/templates/canva.json");
    const items: Record<string, unknown>[] = [
      { id: "g-weather", kind: "weather", x: 0, y: 0, w: 2, h: 1 },
      { id: "g-folder", kind: "button", x: 2, y: 0, w: 1, h: 1, label: "Dev", icon: "lucide:globe", popup: "more" },
      { id: "g-back", kind: "button", x: 3, y: 0, w: 1, h: 1, navigate: "$back" },
      { id: "g-volume", kind: "volume", x: grid.cols - 1, y: 1, w: 1, h: 3, upAction: "vol-up", downAction: "vol-down", muteAction: "vol-mute" },
      { id: "g-rec", kind: "button", x: 0, y: 1, w: 1, h: 1, label: "REC", icon: "lucide:video", actionId: "obs-record", bind: { var: "obs.recording", states: { true: { color: "#dc2626" } } } },
    ];
    const free: [number, number][] = [];
    for (let y = 0; y < grid.rows; y++) {
      for (let x = 0; x < grid.cols; x++) {
        if (!items.some((i) => x >= (i.x as number) && x < (i.x as number) + ((i.w as number) ?? 1) && y >= (i.y as number) && y < (i.y as number) + ((i.h as number) ?? 1))) free.push([x, y]);
      }
    }
    canva.items.slice(0, free.length - 3).forEach((item, n) => items.push({ ...item, id: `g-c${n}`, x: free[n]![0], y: free[n]![1] }));
    fx.layout.pages = [
      { id: "main", name: "Main", items },
      { id: "more", name: "More", popup: true, items: [] },
    ] as never;
  } else if (pack === "m24-empty-deck") {
    fx.layout.pages = [{ id: "main", name: "Main", items: [] }];
  } else if (pack === "t44-gestures") {
    fx.layout.pages[0]!.items = [
      { id: "g-both", kind: "button", x: 0, y: 0, w: 1, h: 1, label: "Play", icon: "lucide:play", actionId: "media-play", doubleActionId: "media-next", holdActionId: "mic-toggle" },
      { id: "g-hold", kind: "button", x: 1, y: 0, w: 1, h: 1, label: "Mute", icon: "lucide:volume-x", actionId: "out-mute", holdActionId: "obs-record", color: "#312e81" },
      { id: "g-plain", kind: "button", x: 2, y: 0, w: 1, h: 1, label: "Next", icon: "lucide:skip-forward", actionId: "media-next" },
    ];
  } else if (pack === "t654b-studio" || pack === "t654b-studio-land") {
    const land = pack === "t654b-studio-land";
    const micOn = q.get("mic") === "1";
    const langCode = q.get("lang") ?? "ru";
    const L = (ru: string, en: string, kk: string) => (langCode === "en" ? en : langCode === "kk" ? kk : ru);
    if (q.get("lyrics") === "1") {
      fx.lyrics = {
        trackKey: "m83-midnight-city",
        synced: true,
        offsetMs: 0,
        lines: [
          { t: 45_000, text: "Waiting in a car" },
          { t: 54_000, text: "Waiting for a ride in the dark" },
          { t: 60_500, text: "The night city grows" },
          { t: 68_000, text: "Look at the horizon glow" },
          { t: 75_000, text: "Waiting in a car" },
        ],
      };
    }
    (fx.vars as Record<string, unknown>)["audio.mic_muted"] = micOn;
    (fx.vars as Record<string, unknown>)["user.lights"] = true;
    (fx.media as Record<string, unknown>).art = SAMPLE_ART;
    (fx.layout as Record<string, unknown>).grid = land ? { cols: 7, rows: 4 } : { cols: 4, rows: 6 };
    if (!land) fx.layout.display = { ...fx.layout.display, orientation: "portrait" };
    const keys: Record<string, unknown>[] = [
      { id: "s-mic", kind: "button", x: 0, y: land ? 0 : 2, w: 1, h: 1, label: L("Микрофон", "Mic", "Микрофон"), icon: "lucide:mic", actionId: "mic-toggle", bind: { var: "audio.mic_muted", states: { true: {}, false: {} } } },
      { id: "s-mute", kind: "button", x: 1, y: land ? 0 : 2, w: 1, h: 1, label: L("Без звука", "Mute", "Дыбыссыз"), icon: "lucide:volume-x", actionId: "out-mute" },
      { id: "s-rec", kind: "button", x: 2, y: land ? 0 : 2, w: 1, h: 1, label: L("Запись", "Record", "Жазу"), icon: "lucide:circle", actionId: "obs-record" },
      { id: "s-shot", kind: "button", x: 3, y: land ? 0 : 2, w: 1, h: 1, catalogId: "win.screenshot", icon: "lucide:camera", actionId: "screenshot" },
      { id: "s-light", kind: "button", x: 0, y: land ? 1 : 3, w: 1, h: 1, label: L("Свет", "Lights", "Жарық"), icon: "lucide:lightbulb", actionId: "light-toggle", bind: { var: "user.lights", states: { true: {}, false: {} } } },
      { id: "s-lock", kind: "button", x: 1, y: land ? 1 : 3, w: 1, h: 1, catalogId: "win.lock", icon: "lucide:lock", actionId: "win-lock" },
      { id: "s-term", kind: "button", x: 2, y: land ? 1 : 3, w: 1, h: 1, label: L("Терминал", "Terminal", "Терминал"), icon: "lucide:terminal", actionId: "open-term" },
      { id: "s-web", kind: "button", x: 3, y: land ? 1 : 3, w: 1, h: 1, label: L("Браузер", "Browser", "Браузер"), icon: "lucide:globe", actionId: "open-web" },
      { id: "s-vdown", kind: "button", x: land ? 4 : 2, y: land ? 2 : 4, w: 1, h: 1, label: L("Тише", "Vol −", "Бәсең"), icon: "lucide:volume-1", actionId: "vol-down", color: "#e8e4da" },
      { id: "s-vup", kind: "button", x: land ? 5 : 3, y: land ? 2 : 4, w: 1, h: 1, label: L("Громче", "Vol +", "Қаттырақ"), icon: "lucide:volume-2", actionId: "vol-up", color: "#e8e4da" },
      { id: "s-cam", kind: "button", x: 0, y: land ? 2 : 4, w: 1, h: 1, label: L("Камера", "Camera", "Камера"), icon: "lucide:video", actionId: "cam-toggle", color: "#2563eb" },
      { id: "s-stream", kind: "button", x: 1, y: land ? 2 : 4, w: 1, h: 1, label: L("Эфир", "Stream", "Эфир"), icon: "lucide:rocket", actionId: "obs-stream" },
    ];
    if (land) {
      keys.push({ id: "s-media", kind: "media", x: 4, y: 0, w: 3, h: 2, prevAction: "media-prev", playAction: "media-play", nextAction: "media-next" });
      keys.push({ id: "s-next", kind: "button", x: 6, y: 2, w: 1, h: 1, catalogId: "media.next", icon: "lucide:skip-forward", actionId: "media-next" });
      keys.push({ id: "s-play", kind: "button", x: 0, y: 3, w: 1, h: 1, catalogId: "media.play", icon: "lucide:play", actionId: "media-play" });
      keys.push({ id: "s-prev", kind: "button", x: 1, y: 3, w: 1, h: 1, catalogId: "media.prev", icon: "lucide:skip-back", actionId: "media-prev" });
      keys.push({ id: "s-dev", kind: "button", x: 2, y: 3, w: 1, h: 1, label: "Dev", icon: "lucide:code", popup: "more" });
    } else {
      keys.unshift({ id: "s-media", kind: "media", x: 0, y: 0, w: 4, h: 2, prevAction: "media-prev", playAction: "media-play", nextAction: "media-next" });
      keys.push({ id: "s-play", kind: "button", x: 0, y: 5, w: 1, h: 1, catalogId: "media.play", icon: "lucide:play", actionId: "media-play" });
      keys.push({ id: "s-prev", kind: "button", x: 1, y: 5, w: 1, h: 1, catalogId: "media.prev", icon: "lucide:skip-back", actionId: "media-prev" });
      keys.push({ id: "s-next", kind: "button", x: 2, y: 5, w: 1, h: 1, catalogId: "media.next", icon: "lucide:skip-forward", actionId: "media-next" });
      keys.push({ id: "s-dev", kind: "button", x: 3, y: 5, w: 1, h: 1, label: "Dev", icon: "lucide:code", popup: "more" });
    }
    fx.layout.pages = [
      { id: "main", name: "Main", items: keys },
      { id: "more", name: "More", popup: true, items: [] },
    ] as never;
  } else {
    (fx.media as Record<string, unknown>).art = SAMPLE_ART;
    fx.layout.pages[0]!.items.push({ id: "w-media", kind: "media", x: 2, y: 3, w: 3, h: 1, prevAction: "media-prev", playAction: "media-play", nextAction: "media-next" });
  }
  // OBS: connected, recording and live, so the widget shows no "Offline"; the sys graph gets a full history of a plausible curve.
  const now = Date.now();
  if (pack !== "empty") {
    if (fx.media && typeof fx.media === "object") (fx.media as Record<string, unknown>).positionAt = now;
    fx.obs = { connected: true, recording: true, recordStartedAt: now - 754_000, streaming: true, streamStartedAt: now - 3_910_000, scene: "Gaming", replayBuffer: false };
    resetSysHistory();
    const sys = fx.sys as { cpu: number; mem: { usedMb: number; totalMb: number } };
    for (let i = 0; i < 70; i++) {
      const cpu = Math.round(34 + 22 * Math.sin(i / 5) + 9 * Math.sin(i * 1.7) + (i % 7) * 1.5);
      const ramPct = 55 + 6 * Math.sin(i / 11) + i * 0.08;
      recordSys({ ...sys, cpu: Math.max(4, Math.min(96, cpu)), mem: { totalMb: 32000, usedMb: Math.round((ramPct / 100) * 32000) } } as never);
    }
  }
  if (scene === "deck") {
    await import("../../client/src/styles.css");
    localStorage.setItem("decka.glass.reduced.v1", q.get("reduced") === "1" ? "1" : "0");
    document.body.style.background = "#000";
    const { default: DeckScreen } = await import("../../client/src/screens/DeckScreen");
    setState({ conn: "online", state: fx as never });
    root.render(<DeckScreen />);
  } else {
    await import("../../agent/src/styles.css");
    if (q.get("wizard") !== null) localStorage.removeItem("decka.wizard.done.v1");
    else localStorage.setItem("decka.wizard.done.v1", "1");
    localStorage.setItem("decka.editor.tips.v1", "1");
    const schemeParam = q.get("scheme");
    if (schemeParam === "light" || schemeParam === "dark") {
      fx.layout.display = { ...fx.layout.display, windowTheme: schemeParam };
    }
    const styleParam = q.get("style");
    if (styleParam === "moon" || styleParam === "graphite" || styleParam === "classic") {
      fx.layout.display = { ...fx.layout.display, windowStyle: styleParam };
    }
    const layout = { version: 1, ...fx.layout };
    const answers: Record<string, unknown> = {
      get_layout: layout,
      save_layout: { ok: true, issues: [] },
      save_actions: { ok: true, issues: [] },
      save_config: { ok: true, issues: [] },
      list_devices: [],
      is_first_run: q.get("wizard") !== null,
      list_installed_apps: [
        { name: "Visual Studio Code", program: "C:\\Apps\\Code.exe", args: [] },
        { name: "Spotify", program: "C:\\Apps\\Spotify.exe", args: [] },
        { name: "OBS Studio", program: "C:\\Apps\\obs64.exe", args: [] },
        { name: "Discord", program: "C:\\Apps\\Discord.exe", args: [] },
      ],
      start_pairing: { code: "73914820", expiresAt: Date.now() + 120_000, url: "http://192.168.1.20:9247/pair#73914820", qrSvg: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect width="40" height="40" fill="#fff"/><rect x="4" y="4" width="12" height="12" fill="#111"/><rect x="24" y="4" width="12" height="12" fill="#111"/><rect x="4" y="24" width="12" height="12" fill="#111"/><rect x="20" y="20" width="8" height="8" fill="#111"/></svg>' },
      cancel_pairing: null,
      lyrics_get: false,
      wake_get: q.get("wakeDemo") === "1"
        ? { enabled: true, sensitivity: "medium", installed: true, state: "listening", reason: null, percent: null, heard: 0, testing: false, size: 36_880_000, silent: q.get("weakPc") === "1", ...(q.get("weakPc") === "1" ? { micSilent: true } : {}) }
        : { enabled: false, sensitivity: "medium", installed: false, state: "off", reason: null, percent: null, heard: 0, testing: false, size: 36_880_000, silent: false },
      calendar_get: q.get("calDemo") === "1"
        ? { connected: true, host: "calendar.google.com", masked: "https://calendar.google.com/••••••••", info: { updatedAt: Date.now(), events: DEMO_EVENTS } }
        : { connected: false, host: null, masked: null, info: null },
      tray_favorites_get: { chosen: false, favorites: Object.keys((actionsFx.default as { actions: Record<string, unknown> }).actions).slice(0, 4) },
      lyrics_set: true,
      get_actions: (() => {
        const base = demoActions(actionsFx.default as { version: number; actions: Record<string, Record<string, unknown>> }, q.get("lang") ?? "ru", q.get("localize") === "1");
        const canva = (canvaTpl as { actions?: Record<string, Record<string, unknown>> }).actions ?? {};
        return { ...base, actions: { ...canva, ...base.actions } };
      })(),
      get_update_status: { state: "idle" },
      get_status: { version: q.get("ver") === "pkg" ? pkg.version : "0.80.0", focusApp: null, listening: { bind: "0.0.0.0", port: 9247 }, lanIps: ["192.168.1.20"], clients: [{ deviceId: "demo", name: (q.get("lang") || "ru") === "ru" ? "Телефон" : (q.get("lang") === "kk" ? "Телефон" : "Phone"), remote: "192.168.1.31", connectedAt: Date.now() }], usb: { enabled: false, adbFound: false, devices: [] }, configDir: "C:\\Users\\demo\\AppData\\Roaming\\Aisana" },
      list_window_apps: ["code.exe", "chrome.exe", "obs64.exe"],
      get_templates: [],
      get_config: (await import("../../shared/fixtures/config.example.json")).default,
      reminders_get: M22_REMINDERS.map((r, i) => ({ ...r, done: i === 99 })).concat([{ id: "3000000000000009", text: "Old one", at: "2026-11-24T09:00", done: true }]),
      lists_get: M22_LISTS,
      memory_get: [{ id: "4000000000000001", text: "Aigerim is my wife", createdAt: 1 }, { id: "4000000000000002", text: "My project folder is on drive D", createdAt: 2 }],
      voice_dictation_get: { trigger: { kind: "doubleCtrl" }, mode: "clean", dictionary: ["Aisana", "Qwen", "Almaty"] },
      voice_context_get: q.get("context") !== "0",
      voice_context_set: true,
      voice_notices_get: true,
      voice_duck_get: true,
      island_config_get: { restingMode: "bar", barHeight: 10, barPosition: "center" },
      notes_keep_audio_get: false,
      assist_get: { showOnly: false, blockedApps: [], protectedApps: [] },
      list_window_apps_named: [],
      tasks_recent: [],
      automations_get: [],
      automation_options: { apps: [], modes: [], audio: [], calendar: false },
      mcp_info: { on: false, state: "off" },
      face_get: { state: "idle" },
      network_status: { kind: "private", allowPublic: true },
      count_lowres_icons: 0,
      wallpaper_get: null,
      window_first_frame: null,
      audio_outputs_list: [],
      mail_status: [],
      ha_get: { url: "http://homeassistant.local:8123", hasToken: true, connected: true, entities: [{ id: "light.bedroom", name: "Свет в спальне", enabled: true }, { id: "switch.desk", name: "Розетка стола", enabled: true }, { id: "scene.movie", name: "Сцена «Кино»", enabled: false }] },
      notes_list: (q.get("lang") || "ru") !== "ru" ? [
        {
          id: "n1",
          title: "Release sync 0.60.0",
          date: "2026-11-27 10:30",
          durationSec: 14 * 60,
          markdown: "# Release sync 0.60.0\n\n2026-11-27 10:30 · 14 min\n\n## Summary\nWe talked about meeting notes, PC memory and Home Assistant.\n## Decisions\n- Run the tests in every workspace\n- Publish the 0.60.0 draft\n## Tasks\n- Take screenshots in both themes\n## Transcript\nAlex: Let's start with the builds and the screenshots of every screen.\nMaria: The token table and the contrast tests are already green.",
        },
        {
          id: "n2",
          title: "Voice ideas",
          date: "2026-11-26 17:15",
          markdown: "# Summary\nA fast path without the model for common commands.",
        },
      ] : [
        {
          id: "n1",
          title: "Синк по релизу 0.60.0",
          date: "2026-11-27 10:30",
          durationSec: 14 * 60,
          markdown: "# Синк по релизу 0.60.0\n\n2026-11-27 10:30 · 14 мин\n\n## Кратко\nОбсудили заметки встреч, память ПК и Home Assistant.\n## Решения\n- Проверить тесты во всех воркспейсах\n- Выпустить черновик 0.60.0\n## Задачи\n- Снять скриншоты в обеих темах\n## Расшифровка\nАндрей: Начнём с проверки сборок и скриншотов на всех экранах.\nМария: Таблица токенов и тестов контраста уже зелёная.",
        },
        {
          id: "n2",
          title: "Идеи по голосу",
          date: "2026-11-26 17:15",
          markdown: "# Кратко\nБыстрый путь без модели для частых команд.",
        },
      ],
      // The shape of the real answer (`voice::check`); `check=error` is a PC whose model does not fit.
      voice_self_check: q.get("weakPc") === "1"
        ? [
            { id: "mic", state: "ok", durationMs: 1200, quiet: true, detail: "Microphone is too quiet — raise its level in Windows" },
            { id: "stt", state: "ok", durationMs: 820, detail: "который час" },
            { id: "model", state: "ok", durationMs: 4, errorKey: "voice.reply.commands_only", detail: "On this PC Aisana understands commands only" },
            { id: "action", state: "ok", durationMs: 6, detail: "Open", understood: { text: "10:30", key: "voice.did.open", args: { name: "Калькулятор" } }, confirm: false },
          ]
        : [
            { id: "mic", state: "ok", durationMs: 3010, detail: "42 %" },
            { id: "stt", state: "ok", durationMs: 4120, detail: "открой калькулятор" },
            q.get("check") === "error"
              ? { id: "model", state: "error", durationMs: 14200, reason: "vram", error: "Not enough GPU memory for the model", errorKey: "m28.err_vram_short" }
              : { id: "model", state: "ok", durationMs: 2300, detail: "status" },
            { id: "action", state: "ok", durationMs: 8, detail: "Open Calculator", understood: { text: "Open Calculator", key: "voice.did.open", args: { name: "Калькулятор" } }, confirm: false },
          ],
      voice_status: (() => {
        const smartParam = q.get("smartState");
        const smartField =
          smartParam === "none"
            ? { smart: { ready: false, leftBytes: 2_600_000_000 }, commandsOnly: true, mode: "commands" }
            : smartParam === "downloading"
              ? { smart: { ready: false, leftBytes: 1_400_000_000, progress: { done: 1_200_000_000, total: 2_600_000_000 } }, commandsOnly: true, mode: "commands" }
              : smartParam === "paused"
                ? { smart: { ready: false, leftBytes: 1_400_000_000 }, commandsOnly: true, mode: "commands" }
                : smartParam === "ready_on"
                  ? { smart: { ready: true, leftBytes: 0 }, commandsOnly: false, mode: "ai" }
                  : smartParam === "ready_off"
                    ? { smart: { ready: true, leftBytes: 0 }, commandsOnly: true, mode: "commands" }
                    : smartParam === "error"
                      ? { smart: { ready: false, leftBytes: 2_600_000_000 }, error: "Network error", commandsOnly: true, mode: "commands" }
                      : { smart: { ready: true, leftBytes: 0 } };
        const base =
          q.get("weakPc") === "1"
            ? {
                state: q.get("voiceState") === "off" ? "off" : "ready",
                hardware: { gpu: "Intel UHD Graphics 630", ramGb: 8.0 },
                model: "light",
                downloadGb: 0.5,
                hotkey: ["ctrl", "alt", "space"],
                keepLoaded: false,
                unloadAfterMin: 10,
                speak: false,
                speechPercent: 105,
                phoneButton: true,
                mics: ["Realtek Audio (Built-in)"],
                weakPc: true,
                smartAnswers: false,
                commandsOnly: true,
              }
            : q.get("voiceError")
              ? { state: "error", reason: q.get("voiceError"), hardware: { gpu: "GTX 1050", vramGb: 2, ramGb: 8 }, model: "standard", downloadGb: 3.2, hotkey: ["ctrl", "alt", "space"], keepLoaded: false, unloadAfterMin: 10, speak: false, speechPercent: 105, phoneButton: true, mics: ["Microphone (USB)"] }
              : q.get("voiceState") === "off"
                ? { state: "off", hardware: { ramGb: 32 }, model: "standard", downloadGb: 3.2, hotkey: ["ctrl", "alt", "space"], keepLoaded: false, unloadAfterMin: 10, speak: false, speechPercent: 105, phoneButton: true, mics: ["Microphone (USB)"] }
                : q.get("voiceState") === "downloading"
                  ? { state: "downloading", progress: { done: 1_200_000_000, total: 3_200_000_000 }, hardware: { ramGb: 32 }, model: "standard", downloadGb: 3.2, hotkey: ["ctrl", "alt", "space"], keepLoaded: false, unloadAfterMin: 10, speak: false, speechPercent: 105, phoneButton: true, mics: ["Microphone (USB)"] }
                  : { state: "ready", hardware: { ramGb: 32 }, model: "standard", downloadGb: 3.2, hotkey: ["ctrl", "alt", "space"], keepLoaded: false, unloadAfterMin: 10, speak: false, speechPercent: 105, phoneButton: true, mics: ["Microphone (USB)"] };
        // T80.19: `upgrade=offer|downloading`: the better recognition of Russian, offered or coming.
        const upgrade = q.get("upgrade");
        const upgradeField = upgrade
          ? {
              speechLangs: ["ru"],
              recognitionUpgradeBytes: 247_400_177,
              ...(upgrade === "downloading" ? { recognitionUpgradeProgress: { done: 100_000_000, total: 247_400_177, langs: ["ru"] } } : {}),
            }
          : {};
        return { ...base, ...smartField, ...upgradeField };
      })(),
      voice_train_status: { trained: false, at: null, keptRecordings: 0 },
      // Home (DESIGN §10.4): the recent requests of this run; empty shows "Your requests will appear here".
      voice_recent: [],
      voice_unheard: q.get("unheardDemo")
        ? [
            { at: "2026-12-07T10:00:00Z", lang: "ru", heard: "ключи свет" },
            { at: "2026-12-07T10:02:00Z", lang: "ru", heard: "открой калькулятор пожалуйста" },
          ]
        : [],
      voice_phrases_info: q.get("unheardDemo") ? { on: true, files: 14, bytes: 2621440 } : { on: false, files: 0, bytes: 0 },
      voice_commands: [
        { text: "включи свет", group: "Дом" },
        { text: "открой калькулятор", group: "Окна" },
      ],
      voice_teach: null,
      voice_phrases_open: null,
      voice_phrases_clear: null,
      show_state_get: { recording: false, seconds: 0, steps: 0 },
      show_pending: q.get("showCard") === "1"
        ? {
            name: (q.get("lang") ?? "ru") === "ru" ? "работа" : q.get("lang") === "kk" ? "жұмыс" : "work",
            steps: [
              { kind: "launch", label: "Code" },
              { kind: "launch", label: "Chrome" },
              { kind: "windows_layout", label: "3" },
              { kind: "media_play", label: "" },
              { kind: "action", label: (q.get("lang") ?? "ru") === "ru" ? "Открыть заметки" : q.get("lang") === "kk" ? "Жазбаларды ашу" : "Open notes" },
            ],
          }
        : null,
      reply_voice_get: {
        engine: "aisana",
        timbre: "F5",
        englishVoice: "aisana",
        aisana: { installed: true, sizeMb: 490, license: "OpenRAIL-M · CC-BY-4.0", langs: ["ru", "en", "de", "ar", "es", "fr", "pt", "hi", "ja", "kk"] },
        heart: { installed: false, sizeMb: 302, license: "Apache-2.0", langs: ["en"] },
        espeakInstalled: false,
        selectedByLang: { ru: "ru_RU-denis-medium" },
        voices: [
          { id: "ru_RU-denis-medium", lang: "ru", name: "Denis", sizeMb: 63, installed: false },
          { id: "ru_RU-dmitri-medium", lang: "ru", name: "Dmitri", sizeMb: 63, installed: true },
          { id: "en_US-joe-medium", lang: "en", name: "Joe (US)", sizeMb: 63, installed: true },
        ],
      },
    };
    (window as never as { __TAURI_EVENT_PLUGIN_INTERNALS__: unknown }).__TAURI_EVENT_PLUGIN_INTERNALS__ = {
      unregisterListener: () => {},
    };
    (window as never as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
      invoke: async (cmd: string) => {
        if (cmd in answers) return answers[cmd];
        console.log("unmocked:", cmd);
        return cmd.startsWith("plugin:event") ? 1 : null;
      },
      transformCallback: () => 1,
      metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
    };
    const { default: App } = await import("../../agent/src/App");
    root.render(<App />);
    if (q.get("scrollClip") === "1") {
      const start = performance.now();
      const tick = () => {
        const t = (performance.now() - start) / 1000;
        const scroller = document.querySelector(".main-scroll, .content, main");
        if (scroller) {
          const max = scroller.scrollHeight - scroller.clientHeight;
          if (max > 0) {
            const p = Math.max(0, Math.min(1, (t - 0.5) / 2.8));
            const ease = p < 0.5 ? 2 * p * p : 1 - Math.pow(-2 * p + 2, 2) / 2;
            scroller.scrollTop = ease * max;
          }
        }
        requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    }
    if (q.get("go")) setTimeout(() => window.dispatchEvent(new CustomEvent("aisana:go", { detail: { tab: q.get("go") } })), 500);
    if (q.get("scroll") === "reply") setInterval(() => document.getElementById("voice-reply-voice")?.scrollIntoView({ block: "center" }), 200);
    if (q.get("scroll") === "wake") setInterval(() => document.getElementById("voice-wake-word")?.scrollIntoView({ block: "center" }), 200);
    if (q.get("wizard") !== null) setTimeout(() => window.dispatchEvent(new CustomEvent("aisana:run-setup", { detail: { step: Number(q.get("wizard")) } })), 450);
  }
} else if (scene === "orb-bench") {
  const { ParticlesOrb } = await import("../../ui/src");
  document.body.style.background = "#0e1017";
  const orbState = (q.get("state") ?? "listening") as "idle" | "connecting" | "listening" | "thinking" | "speaking";
  const orbSize = Number(q.get("size") ?? 120);
  const maxFps = q.get("fps") ? Number(q.get("fps")) : undefined;
  const particleCount = q.get("points") ? Number(q.get("points")) : undefined;
  const amplitude = q.get("amp") ? Number(q.get("amp")) : 1;
  const orbLevel = q.get("level") ? Number(q.get("level")) : undefined;
  root.render(
    <div style={{ display: "flex", alignItems: "center", justifyContent: "center", minHeight: "100vh" }}>
      <ParticlesOrb
        state={orbState}
        size={orbSize}
        maxFps={maxFps}
        particleCount={particleCount}
        amplitude={amplitude}
        level={orbLevel}
      />
    </div>,
  );
} else if (scene === "island") {
  const { Island, ParticlesOrb, DictationOrb } = await import("../../ui/src");
  const { useState } = await import("react");
  const themeMode = (q.get("theme") ?? "dark") as "light" | "dark";
  document.body.style.cssText =
    themeMode === "light"
      ? "margin:0;min-height:100vh;background:linear-gradient(135deg,#e8eef8,#f3e8ff);font-family:system-ui,-apple-system,sans-serif;"
      : "margin:0;min-height:100vh;background:radial-gradient(900px 600px at 20% 20%,#1e2b4f 0%,transparent 65%),radial-gradient(900px 600px at 80% 85%,#3b1c54 0%,transparent 65%),#0b0d14;font-family:system-ui,-apple-system,sans-serif;";
  // T27.F.1: a loud wallpaper (hard colour bands), so any alpha leaking through the panel is obvious.
  if (q.get("wall")) {
    document.body.style.background = "repeating-linear-gradient(90deg,#ff2d95 0 40px,#ffe600 40px 80px,#00e5ff 80px 120px,#39ff14 120px 160px)";
  }
  if (q.get("interactive")) {
    const { t: tr } = await import("@aisana/shared");
    function IslandDemoApp() {
      const [mode, setMode] = useState<"tab" | "compact" | "expanded">("compact");
      const [phase, setPhase] = useState<"idle" | "loading" | "listening" | "thinking" | "speaking" | "error">("listening");
      const [level, setLevel] = useState(0.55);
      const [musicLevel, setMusicLevel] = useState(0.7);
      const [musicPlaying, setMusicPlaying] = useState(true);
      const [musicMuted, setMusicMuted] = useState(false);
      const [songScene, setSongScene] = useState<"lyrics" | "countdown" | "unknown" | "nolyrics">("lyrics");
      const [slow, setSlow] = useState(false);
      const [lyrics, setLyrics] = useState(true);
      const [voiceOn, setVoiceOn] = useState(false);
      const [showText, setShowText] = useState(true);
      const [demoTheme, setDemoTheme] = useState<"light" | "dark">(themeMode);
      const replayTransition = () => {
        setMode("expanded");
        setVoiceOn(true);
        setSlow(false);
        setPhase("listening");
        setShowText(false);
        window.setTimeout(() => {
          setPhase("done" as never);
          setShowText(true);
        }, 160);
      };
      const songTitle = "Midnight City";
      const songArtist = "M83";
      const demoLyrics = !lyrics ? null : songScene === "lyrics" ? {
        playing: musicPlaying,
        current: q.get("lang") === "ru" ? "В полночном городе огни" : "Waiting in a car",
        next: q.get("lang") === "ru" ? "Ждём рассвет у реки" : "Waiting for a ride in the dark",
      } : songScene === "countdown" ? { playing: musicPlaying, firstLineInMs: 12000 } : songScene === "unknown" ? { playing: musicPlaying, firstLineInMs: null } : null;
      const evt = {
        mode,
        playing: lyrics ? musicPlaying : undefined,
        muted: lyrics ? musicMuted : undefined,
        musicLevel: lyrics ? musicLevel : undefined,
        track: lyrics ? { title: songTitle, artist: songArtist } : undefined,
        lyrics: demoLyrics,
        voice: voiceOn ? {
          active: true,
          phase,
          level,
          ...(showText ? {
            heard: q.get("lang") === "ru" ? "Что на экране?" : "What is on screen?",
            reply: q.get("lang") === "ru" ? "На экране открыт редактор кода и панель задач." : "A code editor and task panel are open on screen.",
            actions: ["copy", "insert", "speak", "again", "lang:en", "lang:ru"],
            chips: [{ label: q.get("lang") === "ru" ? "Открыть код" : "Open code", command: "open" }],
          } : {}),
          slow: showText && slow ? { etaSec: 12, elapsedSec: 4 } : null,
        } : null,
      };
      return (
        <div style={{ padding: 24, display: "flex", flexDirection: "column", alignItems: "center", gap: 20, color: demoTheme === "light" ? "#14161c" : "#f4f6fa" }}>
          <div style={{ display: "flex", flexWrap: "wrap", gap: 8, alignItems: "center", fontSize: 12 }}>
            {(["tab", "compact", "expanded"] as const).map((m) => (
              <button key={m} onClick={() => setMode(m)}>{m}</button>
            ))}
            {(["idle", "loading", "listening", "thinking", "speaking", "error"] as const).map((p) => (
              <button key={p} onClick={() => { setVoiceOn(true); setPhase(p); }}>{p}</button>
            ))}
            <button onClick={replayTransition}>{tr("island.replay")}</button>
            <label>Level <input type="range" min={0} max={1} step={0.05} value={level} onChange={(e) => setLevel(Number(e.target.value))} /></label>
            <label>musicLevel <input type="range" min={0} max={1} step={0.05} value={musicLevel} onChange={(e) => setMusicLevel(Number(e.target.value))} /></label>
            <label><input type="checkbox" checked={voiceOn} onChange={(e) => setVoiceOn(e.target.checked)} /> Voice</label>
            <label><input type="checkbox" checked={showText} onChange={(e) => setShowText(e.target.checked)} /> Text</label>
            <label><input type="checkbox" checked={slow} onChange={(e) => setSlow(e.target.checked)} /> Slow</label>
            <label><input type="checkbox" checked={lyrics} onChange={(e) => setLyrics(e.target.checked)} /> Song</label>
            <label><input type="checkbox" checked={musicPlaying} onChange={(e) => setMusicPlaying(e.target.checked)} /> playing</label>
            <label><input type="checkbox" checked={musicMuted} onChange={(e) => setMusicMuted(e.target.checked)} /> muted</label>
            <select value={songScene} onChange={(e) => setSongScene(e.target.value as typeof songScene)}>
              <option value="lyrics">with lyrics + hover</option>
              <option value="countdown">before first line</option>
              <option value="unknown">countdown unknown</option>
              <option value="nolyrics">no lyrics</option>
            </select>
            <button onClick={() => setDemoTheme((d) => (d === "dark" ? "light" : "dark"))}>{demoTheme}</button>
          </div>
          <Island
            event={evt}
            theme={demoTheme}
            onAction={() => {}}
            onChipClick={() => {}}
            onMediaControl={(act) => {
              if (act === "play_pause") setMusicPlaying((p) => !p);
              if (act === "mute") setMusicMuted((m) => !m);
            }}
            onStopSlow={() => setSlow(false)}
          />
          <ParticlesOrb state={phase === "loading" ? "connecting" : phase === "error" ? "idle" : phase} size={120} level={level} />
        </div>
      );
    }
    root.render(<IslandDemoApp />);
  } else {
    const mode = (q.get("mode") ?? "expanded") as "hidden" | "tab" | "compact" | "expanded";
    const phase = (q.get("state") ?? "listening") as "idle" | "loading" | "listening" | "thinking" | "speaking" | "error";
    const isRu = q.get("lang") === "ru";
    const showOrbRow = q.get("orbRow") === "1";
    if (q.get("dictation") === "1") {
      root.render(
        <div style={{ display: "flex", alignItems: "center", justifyContent: "center", minHeight: "100vh", position: "relative" }}>
          <DictationOrb
            state={(q.get("state") ?? "listening") as "idle" | "listening" | "thinking" | "speaking" | "error"}
            level={0.65}
            error={q.get("error") === "1" ? (isRu ? "Нет активного поля ввода" : "No active text field") : null}
            theme={themeMode}
          />
        </div>,
      );
    } else if (showOrbRow) {
      const states = ["idle", "connecting", "listening", "thinking", "speaking"] as const;
      root.render(
        <div style={{ display: "flex", gap: 20, padding: 24, alignItems: "center", justifyContent: "center", minHeight: "100vh", boxSizing: "border-box" }}>
          {states.map((s) => (
            <div key={s} style={{ display: "flex", flexDirection: "column", alignItems: "center", gap: 8, color: themeMode === "light" ? "#14161c" : "#f4f6fa", fontSize: 12 }}>
              <ParticlesOrb state={s} size={120} level={0.65} />
              <span>{s}</span>
            </div>
          ))}
        </div>,
      );
    } else {
      const hasLyrics = q.get("lyrics") === "1";
      const songScene = q.get("songScene") ?? (hasLyrics ? "lyrics" : "");
      const hasSong = Boolean(songScene);
      const isSlow = q.get("slow") === "1";
      const hasReply = q.get("reply") === "1";
      const isSolo = q.get("solo") === "1";
      const transParam = q.get("transition");
      const transitionPreview = transParam !== null ? Number(transParam) : undefined;
      const evt = {
        mode,
        playing: hasSong ? q.get("playing") !== "0" : undefined,
        muted: hasSong ? q.get("muted") === "1" : undefined,
        musicLevel: hasSong ? Number(q.get("musicLevel") ?? 0.7) : undefined,
        track: hasSong ? {
          title: q.get("title") ?? "Midnight City",
          artist: q.get("artist") ?? "M83",
          art: SAMPLE_ART,
          durationSec: q.get("noDur") === "1" ? null : Number(q.get("dur") ?? 225),
          positionSec: Number(q.get("pos") ?? 83),
          positionAt: Date.now(),
          canSeek: q.get("noSeek") !== "1",
        } : undefined,
        lyrics: q.get("lyrics") === "1line" ? { playing: true, prev: isRu ? "Огни горят в ночи" : "City lights glow", current: isRu ? "В полночном городе огни" : "Waiting in a car", next: isRu ? "Ждём рассвет у реки" : "Waiting for a ride in the dark" } : q.get("lyrics") === "3lines" ? { playing: true, prev: isRu ? "Вечер стих над водой" : "Evening fades by the bay", current: isRu ? "Когда ночь опускается на старый город, и огни одно за другим гаснут в окнах, я всё ещё иду по тихой набережной навстречу рассвету" : "When the night comes down on the old quiet town and the lights go out one by one across every street, I am still walking by the river toward dawn", next: isRu ? "Ждём рассвет у реки" : "Waiting for a ride in the dark" } : q.get("lyrics") === "long" ? { playing: true, prev: isRu ? "Вечер стих над водой" : "Evening fades by the bay", current: isRu ? "Когда ночь опускается на старый город, и огни одно за другим гаснут в окнах" : "When the night comes down on the old town and the lights go out", next: isRu ? "Ждём рассвет у реки" : "Waiting for a ride in the dark" } : hasSong ? (
          songScene === "lyrics" ? {
            playing: q.get("playing") !== "0",
            prev: isRu ? "Огни горят в ночи" : "City lights glow",
            current: isRu ? "В полночном городе огни" : "Waiting in a car",
            next: isRu ? "Ждём рассвет у реки" : "Waiting for a ride in the dark",
          } : songScene === "countdown" ? {
            playing: q.get("playing") !== "0",
            firstLineInMs: Number(q.get("nextInSec") ?? 12) * 1000,
          } : songScene === "unknown" ? {
            playing: q.get("playing") !== "0",
            firstLineInMs: null,
          } : null
        ) : hasLyrics ? { playing: true, current: isRu ? "В полночном городе огни" : "Waiting in a car", next: isRu ? "Ждём рассвет у реки" : "Waiting for a ride in the dark" } : null,        voice: q.get("voiceOff") === "1" ? null : {
          active: true,
          phase,
          level: Number(q.get("level") ?? 0.6),
          ...(phase === "confirm" && q.get("card") ? {
            // T75.7: a card of its own key, with the line that says which words answer it.
            confirmId: "demo-confirm",
            confirm: { text: "", key: q.get("card")!, args: { what: q.get("what") ?? "…", place: q.get("place") ?? "Telegram" }, voice: q.get("byHand") !== "1" },
          } : phase === "confirm" ? {
            heard: isRu ? "Перезагрузить компьютер" : "Restart the computer",
            confirmId: "demo-confirm",
            confirm: { text: isRu ? "Перезагрузить компьютер?" : "Restart the computer?" },
          } : q.get("noSpeech") === "1" ? {
            // Owner 2026-12-08: the "Heard nothing" error, as the PC sends it.
            reply: isRu ? "Ничего не услышала" : "I didn't hear anything",
            replyKey: "voice.reply.no_speech",
          } : isSolo ? {} : {
            heard: q.get("heard") ?? (isRu ? "Что на экране?" : "What is on my screen?"),
            reply: hasReply ? (q.get("replyText") ?? (isRu ? "На экране открыт список задач и терминал." : "A task list and terminal window are open on your screen.")) : undefined,
            actions: hasReply && phase !== "error" ? ["copy", "insert", "speak", "again", "lang:en", "lang:ru"] : undefined,
            slow: isSlow ? { etaSec: 12, elapsedSec: q.get("almost") === "1" ? 30 : 4 } : null,
            chips: hasReply && phase !== "error" ? [{ label: isRu ? "Копировать код" : "Copy snippet", command: "copy" }] : undefined,
          }),
        },
      };
      // `wall=1`: text of a window behind the island, to see that none of it shows through.
      const wallText = q.get("wall") === "1" ? (isRu ? "Текст окна позади острова. " : "Text of the window behind the island. ").repeat(80) : "";
      root.render(
        <div style={{ display: "flex", justifyContent: "center", paddingTop: mode === "tab" || mode === "compact" ? 0 : 28, position: "relative" }}>
          {wallText && (
            <div aria-hidden="true" style={{ position: "fixed", inset: 0, padding: 8, fontSize: 15, lineHeight: 1.4, color: themeMode === "light" ? "#14161c" : "#e8ebf2", overflow: "hidden" }}>
              {wallText}
            </div>
          )}
          <Island
            event={evt}
            // The island of the app gets the face from the agent: "Done" lasts 1.5 s, then the face rests while the
            // answer is still on show (voice/face.rs). Without it the page would draw the yellow joy for good.
            face={(phase as string) === "done" ? { state: "idle" } : undefined}
            theme={themeMode}
            windowStyle={(q.get("style") as "moon" | "graphite" | "classic" | null) ?? undefined}
            barHeight={q.get("barHeight") ? Number(q.get("barHeight")) : 10}
            barPosition={(q.get("barPos") as "left" | "center" | "right" | null) ?? "center"}
            recording={q.get("rec") === "1" ? { active: true, elapsedSec: 125 } : null}
            showState={q.get("showRec") === "1" ? { recording: true, seconds: Number(q.get("showSec") ?? 42), steps: Number(q.get("showSteps") ?? 3) } : null}
            memoryProcesses={q.get("mem") === "1" ? [
              { pid: 101, name: "Google Chrome", mb: 2450 },
              { pid: 202, name: "Visual Studio Code", mb: 1320 },
              { pid: 303, name: "obs64.exe", mb: 640 },
            ] : undefined}
            onCloseProcess={() => {}}
            hovered={q.get("hover") === "1"}
            seekHovered={q.get("seekHover") === "1"}
            lyricsMode={(q.get("lyricsMode") as "off" | "auto" | "always" | null) ?? undefined}
            pinHovered={q.get("pinHover") === "1"}
            transitionPreview={transitionPreview}
            hoveredAction={q.get("hoverBtn") ?? undefined}
            copiedPreview={q.get("copied") === "1"}
            langMenuOpenPreview={q.get("langMenu") === "1"}
            onAction={() => {}}
            onConfirm={() => {}}
            onChipClick={() => {}}
            onStopSlow={() => {}}
          />
        </div>,
      );
    }
  }
} else if (scene === "m27") {
  const { HighlightOverlay, GuidePanel } = await import("../../ui/src");
  const { default: VoiceSection } = await import("../../agent/src/tabs/VoiceSection");
  const themeMode = (q.get("theme") ?? "dark") as "light" | "dark";
  const part = q.get("part") ?? "overlay";
  const isRu = q.get("lang") === "ru";
  if (part === "settings") {
    await import("../../agent/src/styles.css");
    const { applyWindowTheme } = await import("../../agent/src/windowTheme");
    applyWindowTheme(themeMode);
    (window as never as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
      invoke: async (cmd: string) =>
        cmd === "memory_get"
          ? []
          : cmd === "voice_dictation_get"
            ? { trigger: "double_ctrl", hotkey: ["ctrl", "alt", "d"], mode: "type", dictionary: [] }
            : null,
      transformCallback: () => 1,
      metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
    };
    document.body.style.cssText = `margin:0;min-height:100vh;padding:24px;box-sizing:border-box;background:${themeMode === "light" ? "#f4f6fb" : "#161820"};`;
    root.render(
      <div style={{ maxWidth: 680, margin: "0 auto" }}>
        <VoiceSection
          openAdvanced
          initialStatus={{
            state: "ready",
            hardware: { ramGb: 32, gpu: "RTX 4070", vramGb: 12 },
            model: "standard",
            downloadGb: 3.2,
            hotkey: ["ctrl", "alt", "space"],
            keepLoaded: false,
            speak: false,
            speechPercent: 105, phoneButton: true,
            mics: ["Default Mic"],
          }}
          previewGuides={[
            {
              id: "g1",
              goal: [isRu ? "Сохранить как PDF" : "Save as PDF"],
              process: "WINWORD.EXE",
              steps: [
                { role: "MenuItem", name: "File", automationId: "file" },
                { role: "Button", name: "Export", automationId: "export" },
              ],
              created: "2026-11-25",
              uses: 3,
            },
          ]}
          previewModes={[
            {
              name: isRu ? "Разработка" : "Dev workspace",
              apps: [{ exe: "code.exe" }, { exe: "chrome.exe" }],
              focusMinutes: 45,
            },
          ]}
        />
      </div>,
    );
  } else {
    document.body.style.cssText =
      themeMode === "light"
        ? "margin:0;min-height:100vh;background:linear-gradient(135deg,#e8eef8,#f3e8ff);font-family:system-ui,-apple-system,sans-serif;"
        : "margin:0;min-height:100vh;background:radial-gradient(900px 600px at 20% 20%,#1e2b4f 0%,transparent 65%),#0b0d14;font-family:system-ui,-apple-system,sans-serif;";
    root.render(
      <div style={{ position: "relative", width: "100vw", height: "100vh" }}>
        <div style={{ display: "flex", justifyContent: "center", paddingTop: 24 }}>
          <GuidePanel
            theme={themeMode}
            guide={{
              goal: isRu ? "Сохранить документ как PDF" : "Save document as PDF",
              step: 2,
              total: 4,
              text: isRu ? "Нажми «Экспорт», затем выбери PDF." : "Click Export, then select Create PDF/XPS.",
              active: true,
            }}
            onBack={() => {}}
            onStop={() => {}}
          />
        </div>
        <HighlightOverlay
          theme={themeMode}
          viewport={{ width: 960, height: 540 }}
          highlight={{
            rect: { x: 180, y: 240, width: 160, height: 42 },
            text: isRu ? "Нажми «Экспорт»" : "Click Export",
            step: 2,
            total: 4,
          }}
        />
      </div>,
    );
  }
} else if (scene === "m30-battery") {
  await import("../../client/src/styles.css");
  const { DeckEnvContext, EMPTY_DATA } = await import("../../ui/src/deckEnv");
  const { default: Battery } = await import("../../ui/src/widgets/Battery");
  const themeMode = (q.get("theme") ?? "dark") as "light" | "dark";
  document.body.style.cssText = `margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;background:${themeMode === "light" ? "#f4f6fb" : "#121318"};color:${themeMode === "light" ? "#14161c" : "#f4f6fa"};font-family:system-ui,-apple-system,sans-serif;`;
  root.render(
    <DeckEnvContext.Provider
      value={{
        ...EMPTY_DATA,
        battery: {
          devices: [
            { kind: "pc", name: "PC", pct: 92, charging: true },
            { kind: "phone" as never, name: "Pixel 8", pct: 64, charging: false },
            { kind: "bt", name: "WH-1000XM5", pct: 18, charging: false },
          ],
        },
      }}
    >
      <div style={{ width: 280, padding: 14, borderRadius: 14, background: themeMode === "light" ? "#ffffff" : "#1c1d24", border: `1px solid ${themeMode === "light" ? "#e2e4ec" : "#2e303a"}` }}>
        <Battery item={{ id: "bat1", kind: "widget", widget: "battery", x: 0, y: 0, w: 2, h: 2 } as never} />
      </div>
    </DeckEnvContext.Provider>,
  );
} else if (scene === "m32-cal") {
  await import("../../client/src/styles.css");
  const { applyTheme } = await import("../../ui/src");
  const { DeckEnvContext, EMPTY_DATA } = await import("../../ui/src/deckEnv");
  const { default: Calendar } = await import("../../ui/src/widgets/Calendar");
  const themeMode = (q.get("theme") ?? "dark") as "light" | "dark";
  applyTheme(document.documentElement, { theme: themeMode === "light" ? "material" : "studio", accent: "#49C9F4", wallpaper: "interior" });
  const bg = themeMode === "light" ? "#eef1f7" : "#101218";
  const fg = themeMode === "light" ? "#14161c" : "#f4f6fa";
  document.documentElement.style.background = bg;
  document.body.style.cssText = `margin:0;min-height:100vh;background:${bg};color:${fg};font-family:system-ui,-apple-system,sans-serif;`;
  const tileStyle = {
    containerType: "size" as const,
    containerName: "tile",
    borderRadius: 16,
    padding: 12,
    boxSizing: "border-box" as const,
    overflow: "hidden" as const,
    background: themeMode === "light" ? "#ffffff" : "#1c1e26",
    color: fg,
    border: `1px solid ${themeMode === "light" ? "#dfe3ec" : "#2d303c"}`,
    display: "flex",
    flexDirection: "column" as const,
  };
  root.render(
    <DeckEnvContext.Provider
      value={{
        ...EMPTY_DATA,
        online: true,
        calendar: { updatedAt: 0, events: DEMO_EVENTS },
      }}
    >
      <div style={{ display: "flex", flexDirection: "row", alignItems: "center", justifyContent: "center", gap: 14, width: "100vw", height: "100vh", padding: 18, boxSizing: "border-box", background: bg, color: fg }}>
        <div style={{ ...tileStyle, width: 124, height: 124 }}>
          <Calendar item={{ id: "cal-s", w: 1, h: 1 }} />
        </div>
        <div style={{ ...tileStyle, width: 254, height: 124 }}>
          <Calendar item={{ id: "cal-m", w: 2, h: 1 }} />
        </div>
        <div style={{ ...tileStyle, width: 254, height: 254 }}>
          <Calendar item={{ id: "cal-l", w: 2, h: 2 }} />
        </div>
      </div>
    </DeckEnvContext.Provider>,
  );
} else if (scene === "service") {
  await import("../../client/src/styles.css");
  const { applyTheme, GlassLayer } = await import("../../ui/src");
  const svcTheme = q.get("theme") ?? "studio";
  const svcWall = q.get("wallpaper") ?? "interior";
  applyTheme(document.documentElement, { theme: svcTheme as "studio", accent: "#49C9F4", wallpaper: svcWall as "interior" });
  const screen = q.get("screen") ?? "pair";
  if (screen === "pair" || screen === "qr") {
    const { default: PairScreen } = await import("../../client/src/screens/PairScreen");
    setState({
      conn: "unpaired",
      state: null,
      lastError: q.get("err") === "1" ? (q.get("lang") === "en" ? "Wrong or expired code. Create a new one on PC." : "Код неверный или устарел. Создайте новый на ПК.") : null,
    });
    root.render(<>{svcTheme === "glass" && <GlassLayer wallpaper={svcWall as "interior"} art={undefined} />}<PairScreen showQrFrame={screen === "qr"} /></>);
  } else if (screen === "saver") {
    const [stateFx] = await Promise.all([import("../../shared/fixtures/state.m15.json")]);
    const fx = JSON.parse(JSON.stringify(stateFx.default));
    fx.layout.display = { ...fx.layout.display, theme: "amoled", language: q.get("lang") ?? "ru" };
    fx.media = { playing: true, title: "Midnight City", artist: "M83", posMs: 42000, durMs: 243000 };
    const { default: Screensaver } = await import("../../client/src/display/Screensaver");
    setState({ conn: "online", state: fx as never });
    root.render(<Screensaver />);
  } else if (screen === "holdring") {
    const { applyTheme } = await import("../../ui/src");
    applyTheme(document.documentElement, { theme: "studio", accent: "#49C9F4", wallpaper: "interior" });
    document.body.style.cssText = "margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;background:#0d0d10;";
    root.render(
      <div className="key colored confirming" style={{ width: 108, height: 108, ["--c-top" as string]: "#7f1d1d", ["--c-bottom" as string]: "#450a0a", ["--c-on" as string]: "#ffffff" }}>
        <div className="key-icon" style={{ transform: "translateY(-7px)" }}>
          <svg width="44" height="44" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2"><rect x="3" y="11" width="18" height="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></svg>
        </div>
        <div className="key-label" style={{ left: 8, right: 8, bottom: 8, fontSize: 14 }}>
          {q.get("lang") === "ru" ? "Блок" : "Lock"}
        </div>
        <svg className="ring" width={108} height={108} viewBox="0 0 108 108" aria-hidden="true">
          <rect x="1.5" y="1.5" width="105" height="105" rx="15" pathLength="100" style={{ strokeDashoffset: 35, animation: "none" }} />
        </svg>
      </div>,
    );
  } else if (screen === "link") {
    const [stateFx] = await Promise.all([import("../../shared/fixtures/state.m15.json")]);
    const fx = JSON.parse(JSON.stringify(stateFx.default));
    fx.layout.display = { ...fx.layout.display, theme: q.get("theme") ?? "studio", language: q.get("lang") ?? "en" };
    const { default: DeckScreen } = await import("../../client/src/screens/DeckScreen");
    const { default: LinkCard } = await import("../../client/src/screens/LinkCard");
    setState({ conn: "offline", agentName: "DESKTOP-MAIN", state: fx as never });
    root.render(<><DeckScreen /><LinkCard reason="silent" /></>);
  } else if (screen === "update") {
    const { default: App } = await import("../../client/src/App");
    setState({ conn: "update_required", state: null });
    root.render(<App />);
  } else if (screen === "skeleton") {
    const { default: App } = await import("../../client/src/App");
    setState({ conn: "connecting", state: null });
    root.render(<App />);
  } else if (screen === "perm") {
    const [stateFx] = await Promise.all([import("../../shared/fixtures/state.m15.json")]);
    const fx = JSON.parse(JSON.stringify(stateFx.default));
    fx.layout.display = { ...fx.layout.display, theme: q.get("theme") ?? "studio", language: q.get("lang") ?? "en" };
    fx.ai = {
      claude: null, codex: null, sessions: [], history: [],
      pending: [{
        reqId: "0123456789abcdef", provider: "claude", tool: "Bash",
        summary: "git status && npm test -w client", project: "Aisana",
        sessionId: "abc12345", expiresAt: Date.now() + 30_000,
        always: { kind: "command", value: "git status" },
      }],
    };
    const { default: DeckScreen } = await import("../../client/src/screens/DeckScreen");
    setState({ conn: "online", state: fx as never });
    root.render(<DeckScreen />);
  } else if (screen === "menu") {
    const [stateFx] = await Promise.all([import("../../shared/fixtures/state.m15.json")]);
    const fx = JSON.parse(JSON.stringify(stateFx.default));
    fx.layout.display = { ...fx.layout.display, theme: q.get("theme") ?? "studio", language: q.get("lang") ?? "en" };
    const { default: DeckScreen } = await import("../../client/src/screens/DeckScreen");
    const { default: PhoneMenu } = await import("../../client/src/menu/PhoneMenu");
    const { default: Toasts } = await import("../../client/src/deck/Toasts");
    setState({
      conn: "online",
      via: "lan",
      agentName: "DESKTOP-MAIN",
      agentVersion: (await import("../../package.json")).default.version,
      state: fx as never,
      toasts: [{ id: 1, level: "success", title: "Saved", body: "Layout updated on PC", until: Date.now() + 60_000 }],
    });
    root.render(
      <>
        <DeckScreen />
        <Toasts />
        <PhoneMenu reduced={false} onToggleReduced={() => {}} haptics={true} onToggleHaptics={() => {}} onUnpair={() => {}} onClose={() => {}} />
      </>,
    );
  } else if (screen === "pcs") {
    const [stateFx] = await Promise.all([import("../../shared/fixtures/state.m15.json")]);
    const fx = JSON.parse(JSON.stringify(stateFx.default));
    fx.layout.display = { ...fx.layout.display, theme: q.get("theme") ?? "studio", language: q.get("lang") ?? "ru" };
    const { default: DeckScreen } = await import("../../client/src/screens/DeckScreen");
    const { default: PhoneMenu } = await import("../../client/src/menu/PhoneMenu");
    setState({
      conn: "online",
      via: "lan",
      agentName: "DESKTOP-MAIN",
      agentVersion: (await import("../../package.json")).default.version,
      state: fx as never,
    });
    root.render(
      <>
        <DeckScreen />
        <PhoneMenu
          reduced={false}
          onToggleReduced={() => {}}
          haptics={true}
          onToggleHaptics={() => {}}
          pcs={[
            { id: "pc-1", name: "DESKTOP-MAIN", address: "192.168.1.20:9247", online: true, current: true },
            { id: "pc-2", name: "WORK-LAPTOP", address: "192.168.1.44:9247", online: true, current: false },
            { id: "pc-3", name: "MEDIA-HTPC", address: "192.168.1.78:9247", online: false, current: false },
          ]}
          onSwitchPc={() => {}}
          onAddPc={() => {}}
          onUnpair={() => {}}
          onClose={() => {}}
        />
      </>,
    );
  } else if (screen === "tray") {
    const { TrayMiniPanel } = await import("../../ui/src");
    const trayTheme = (q.get("theme") ?? "dark") as "light" | "dark";
    const trayReplyMode = (q.get("replyMode") ?? undefined) as "idle" | "listen" | "think" | "reply" | "confirm" | "error" | "off" | undefined;
    const trayReplyText = q.get("replyText") ?? undefined;
    const trayFace = (q.get("faceState") ?? undefined) as "idle" | "listen" | "think" | "speak" | "happy" | "ask" | "error" | "work" | "muted" | "sleep" | undefined;
    const trayMicMuted = q.get("micMuted") === "1";
    const trayVoiceOn = q.get("voiceEnabled") !== "0";
    const trayWakeOn = q.get("wakeEnabled") !== "0";
    const bg = trayTheme === "light" ? "#dbe2ee" : "#0b0d14";
    document.documentElement.style.background = bg;
    document.body.style.cssText = `margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;background:${bg};font-family:system-ui,-apple-system,sans-serif;`;
    root.render(
      <div style={{ display: "flex", alignItems: "center", justifyContent: "center", width: "100vw", height: "100vh", background: bg }}>
        <TrayMiniPanel
        theme={trayTheme}
        windowStyle={(q.get("style") as "moon" | "graphite" | "classic" | null) ?? undefined}
        track={{ title: "Midnight City", artist: "M83", art: SAMPLE_ART, playing: true }}
        volume={68}
        muted={false}
        micMuted={trayMicMuted}
        voiceEnabled={trayVoiceOn}
        wakeEnabled={trayWakeOn}
        faceState={trayFace}
        replyMode={trayReplyMode}
        replyText={trayReplyText}
        replyPart={q.get("replyPart") ?? undefined}
        favorites={[
          { id: "mic-toggle", label: "Микрофон", icon: "lucide:mic", active: true },
          { id: "out-mute", label: "Без звука", icon: "lucide:volume-x" },
          { id: "obs-record", label: "Запись OBS", icon: "lucide:video", active: true },
          { id: "screen-shot", label: "Скриншот", icon: "lucide:camera" },
          { id: "ha-light", label: "Свет", icon: "lucide:lightbulb" },
          { id: "lock-pc", label: "Блок", icon: "lucide:lock" },
        ]}
        nextEvent={{ title: "Ежедневный стендап", startTime: "10:00", joinActionId: "join-1" }}
      />
      </div>,
    );
  }
} else if (scene === "train") {
  await import("../../agent/src/styles.css");
  const { setLanguage } = await import("../../shared/src");
  const { default: VoiceTrainModal } = await import("../../agent/src/tabs/VoiceTrainModal");
  const lang = (q.get("lang") ?? "ru") as "ru" | "en";
  setLanguage(lang);
  const scheme = q.get("scheme") === "light" ? "light" : "dark";
  document.documentElement.setAttribute("data-window-theme", scheme);
  document.body.style.cssText = `margin:0;min-height:100vh;background:${scheme === "light" ? "#eef1f6" : "#0b0d14"};font-family:system-ui,-apple-system,sans-serif;`;
  const stage = (q.get("stage") ?? "phrase") as "phrase" | "working" | "result";
  const phrases = Array.from({ length: 25 }, (_, i) => ({
    id: i + 1,
    text: i === 6 ? (lang === "en" ? "Aisana, open Spotify" : "Aisana, открой Spotify") : `${lang === "en" ? "Command" : "Команда"} ${i + 1}`,
    kind: (i === 6 ? "wake" : i >= 20 ? "casual" : "command") as "wake" | "casual" | "command",
  }));
  root.render(
    <VoiceTrainModal
      onClose={() => {}}
      initialPreview={{
        stage,
        phrases,
        index: 6,
        level: 0.68,
        phraseState: "listening",
        result: { before: 15, after: 23, of: 25 },
      }}
    />,
  );
} else if (scene === "ring-light") {
  const { setLanguage: setLang, t: tr } = await import("../../shared/src");
  const lang = (q.get("lang") ?? "ru") as Language;
  setLang(lang);
  const ringState = (q.get("ringState") ?? "idle") as "idle" | "think" | "error" | "muted";
  const view = q.get("view") ?? "44";
  if (view === "44") {
    const { RingFace } = await import("../../ui/src");
    document.documentElement.style.background = "#eceff6";
    document.body.style.cssText = "margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;background:#eceff6;font-family:system-ui,-apple-system,sans-serif;";
    const labels: Record<string, string> = {
      idle: tr("ring.idle_hint"),
      think: tr("ring.state.think"),
      error: tr("ring.state.error"),
      muted: tr("ring.state.muted"),
    };
    root.render(
      <div style={{ display: "inline-flex", alignItems: "center", gap: 10, padding: "6px 14px 6px 6px", borderRadius: 999, background: "#ffffff", border: "1px solid rgba(18,24,40,0.12)", boxShadow: "0 2px 8px rgba(18,24,40,0.08)", color: "#16181f", fontSize: 13, fontWeight: 500 }}>
        <RingFace state={ringState} variant="mini" theme="light" size={44} freezeAtSec={1.2} />
        <span>{labels[ringState]}</span>
      </div>,
    );
  } else {
    await import("../../client/src/styles.css");
    const { default: VoiceScreen } = await import("../../client/src/voice/VoiceScreen");
    root.render(
      <VoiceScreen
        theme="light"
        face={{ state: ringState }}
        voice={ringState === "error" ? { state: "error", heard: "Открой неизвестно что", reply: tr("ring.state.error") } : ringState === "think" ? { state: "thinking", heard: "Поставь таймер" } : null}
        recording={false}
        level={0}
        onStop={() => {}}
        onClose={() => {}}
      />,
    );
  }
} else if (scene === "ring-10") {
  const { setLanguage: setL, t: tt } = await import("@aisana/shared");
  setL("ru");
  const theme = q.get("theme") === "light" ? "light" : "dark";
  const { RingFace, RING_STATE_KEYS } = await import("../../ui/src");
  const bg = theme === "light" ? "#f4f6fb" : "#05070b";
  const cardBg = theme === "light" ? "#ffffff" : "#0b0e16";
  const fg = theme === "light" ? "#16181f" : "#eef2ff";
  const border = theme === "light" ? "rgba(18,24,40,0.12)" : "rgba(255,255,255,0.1)";
  document.documentElement.style.background = bg;
  document.body.style.cssText = `margin:0;padding:18px;background:${bg};color:${fg};font-family:system-ui,-apple-system,sans-serif;`;
  root.render(
    <div style={{ display: "grid", gridTemplateColumns: "repeat(5, 1fr)", gap: 12 }}>
      {RING_STATE_KEYS.map((st) => (
        <div key={st} style={{ display: "flex", flexDirection: "column", alignItems: "center", gap: 6, padding: 12, borderRadius: 14, background: cardBg, border: `1px solid ${border}` }}>
          <RingFace state={st} variant="mini" theme={theme} size={132} progress={st === "work" ? 0.65 : 0} level={st === "listen" || st === "speak" ? 0.65 : 0} freezeAtSec={1.4} />
          <div style={{ fontSize: 12, fontWeight: 600 }}>{tt(`ring.state.${st}`, { pct: 65 })}</div>
          <div style={{ fontSize: 11, opacity: 0.6 }}>{st}</div>
        </div>
      ))}
    </div>,
  );
} else if (scene === "showcard") {
  await import("../../agent/src/styles.css");
  const { default: ShowCard } = await import("../../agent/src/tabs/ShowCard");
  (window as never as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
    invoke: () => Promise.resolve(null),
    transformCallback: () => 0,
  };
  document.documentElement.dataset.theme = "dark";
  document.documentElement.dataset.style = "moon";
  document.body.style.background = "#07080c";
  const langCode = q.get("lang") ?? "ru";
  const name = langCode === "en" ? "Morning" : langCode === "kk" ? "Таңертең" : "Утро";
  const steps = [
    { kind: "launch", label: "Chrome" },
    { kind: "windows_layout", label: "3" },
    { kind: "media_play", label: "" },
    { kind: "launch", label: "Spotify" },
    { kind: "launch", label: "Slack" },
  ];
  root.render(
    <div style={{ width: "100vw", height: "100vh", display: "flex", alignItems: "center", justifyContent: "center", padding: 24, boxSizing: "border-box" }}>
      <div style={{ width: 440 }}>
        <ShowCard initialCard={{ name, steps: steps as never }} />
      </div>
    </div>,
  );
} else if (scene === "clip") {
  const clip = q.get("clip") ?? "phone-press";
  document.documentElement.style.overflow = "hidden";
  document.body.style.overflow = "hidden";
  document.body.style.margin = "0";
  if (clip === "phone-press" || clip === "phone-player") {
    await import("../../client/src/styles.css");
    localStorage.setItem("decka.glass.reduced.v1", q.get("reduced") === "1" ? "1" : "0");
    document.body.style.background = "#1b1b1e";
    document.documentElement.dataset.theme = "studio";
    const { Grid } = await import("../../ui/src");
    if (clip === "phone-press") {
      const makePage = (micOn: boolean) => ({
        id: "main",
        name: "Main",
        items: [
          { id: "s-media", kind: "media", x: 0, y: 0, w: 4, h: 2, prevAction: "media-prev", playAction: "media-play", nextAction: "media-next" },
          { id: "s-mic", kind: "button", x: 0, y: 2, w: 1, h: 1, label: "Микрофон", icon: "lucide:mic", actionId: "mic-toggle", bind: { var: "audio.mic_muted", states: { true: {}, false: {} } } },
          { id: "s-mute", kind: "button", x: 1, y: 2, w: 1, h: 1, label: "Без звука", icon: "lucide:volume-x", actionId: "out-mute" },
          { id: "s-rec", kind: "button", x: 2, y: 2, w: 1, h: 1, label: "Запись", icon: "lucide:circle", actionId: "obs-record" },
          { id: "s-shot", kind: "button", x: 3, y: 2, w: 1, h: 1, label: "Снимок", icon: "lucide:camera", actionId: "screenshot" },
          { id: "s-light", kind: "button", x: 0, y: 3, w: 1, h: 1, label: "Свет", icon: "lucide:lightbulb", actionId: "light-toggle", bind: { var: "user.lights", states: { true: {}, false: {} } } },
          { id: "s-lock", kind: "button", x: 1, y: 3, w: 1, h: 1, label: "Блок", icon: "lucide:lock", actionId: "win-lock" },
          { id: "s-term", kind: "button", x: 2, y: 3, w: 1, h: 1, label: "Терминал", icon: "lucide:terminal", actionId: "open-term" },
          { id: "s-web", kind: "button", x: 3, y: 3, w: 1, h: 1, label: "Браузер", icon: "lucide:globe", actionId: "open-web" },
          { id: "s-cam", kind: "button", x: 0, y: 4, w: 1, h: 1, label: "Камера", icon: "lucide:video", actionId: "cam-toggle", color: "#2563eb" },
          { id: "s-stream", kind: "button", x: 1, y: 4, w: 1, h: 1, label: "Эфир", icon: "lucide:rocket", actionId: "obs-stream" },
          { id: "s-vdown", kind: "button", x: 2, y: 4, w: 1, h: 1, label: "Тише", icon: "lucide:volume-1", actionId: "vol-down", color: "#e8e4da" },
          { id: "s-vup", kind: "button", x: 3, y: 4, w: 1, h: 1, label: "Громче", icon: "lucide:volume-2", actionId: "vol-up", color: "#e8e4da" },
          { id: "s-play", kind: "button", x: 0, y: 5, w: 1, h: 1, label: "Пуск", icon: "lucide:play", actionId: "media-play" },
          { id: "s-prev", kind: "button", x: 1, y: 5, w: 1, h: 1, label: "Назад", icon: "lucide:skip-back", actionId: "media-prev" },
          { id: "s-next", kind: "button", x: 2, y: 5, w: 1, h: 1, label: "Далее", icon: "lucide:skip-forward", actionId: "media-next" },
          { id: "s-dev", kind: "button", x: 3, y: 5, w: 1, h: 1, label: "Dev", icon: "lucide:code", popup: "more" },
        ],
      });
      const media = { title: "Midnight City", artist: "M83", playing: false, positionSec: 61, positionAt: Date.now(), durationSec: 244, art: SAMPLE_ART };
      function PressClip() {
        const [micOn, setMicOn] = React.useState(false);
        React.useEffect(() => {
          const start = performance.now();
          let raf = 0;
          const tick = () => {
            const t = (performance.now() - start) / 1000;
            const vup = document.querySelector('[data-tile-id="s-vup"] .key');
            const mic = document.querySelector('[data-tile-id="s-mic"] .key');
            if (vup) vup.classList.toggle("pressed", t >= 0.5 && t <= 0.85);
            if (mic) mic.classList.toggle("pressed", t >= 1.4 && t <= 1.62);
            if (t >= 1.62) setMicOn(true);
            raf = requestAnimationFrame(tick);
          };
          raf = requestAnimationFrame(tick);
          return () => cancelAnimationFrame(raf);
        }, []);
        return (
          <div style={{ width: "100vw", height: "100vh", background: "#1b1b1e" }}>
            <Grid
              page={makePage(micOn) as never}
              grid={{ cols: 4, rows: 6 }}
              orientation="portrait"
              data={{ online: true, vars: { "audio.mic_muted": micOn, "user.lights": true }, sys: null, statuses: [], notifications: [], media: media as never, weather: null, obs: null, ai: null, twitch: null, youtube: null, icons: {} }}
              onPress={() => Promise.resolve()}
              onPressError={() => {}}
              onNavigate={() => {}}
              onDismiss={() => {}}
            />
          </div>
        );
      }
      root.render(<PressClip />);
    } else {
      const { Grid } = await import("../../ui/src");
      document.documentElement.dataset.theme = "studio";
      const page = {
        id: "main",
        name: "Main",
        items: [{ id: "s-media", kind: "media", x: 0, y: 0, w: 4, h: 2, prevAction: "media-prev", playAction: "media-play", nextAction: "media-next" }],
      };
      const media = {
        title: "Midnight City",
        artist: "M83",
        album: "Hurry Up, We're Dreaming",
        playing: true,
        positionSec: 58.2,
        positionAt: Date.now(),
        durationSec: 244,
        art: SAMPLE_ART,
      };
      const lyrics = {
        trackKey: "m83-midnight-city",
        synced: true,
        offsetMs: 0,
        lines: [
          { t: 54_000, text: "Waiting in a car" },
          { t: 57_000, text: "Waiting for a ride in the dark" },
          { t: 59_200, text: "The night city grows" },
          { t: 60_800, text: "Look at the horizon glow" },
          { t: 62_400, text: "Waiting in the wind" },
        ],
      };
      root.render(
        <div style={{ width: "100vw", height: "100vh", background: "#1b1b1e", padding: 12, boxSizing: "border-box" }}>
          <Grid
            page={page as never}
            grid={{ cols: 4, rows: 2 }}
            orientation="portrait"
            data={{ online: true, vars: {}, sys: null, statuses: [], notifications: [], media: media as never, lyrics: lyrics as never, weather: null, obs: null, ai: null, twitch: null, youtube: null, icons: {} }}
            onPress={() => Promise.resolve()}
            onPressError={() => {}}
            onNavigate={() => {}}
            onDismiss={() => {}}
          />
        </div>,
      );
    }
  } else if (clip === "island-listen") {
    await import("../../ui/src");
    const { Island } = await import("../../ui/src");
    document.body.style.background = "#000000";
    document.documentElement.style.background = "#000000";
    function IslandClip() {
      const [t, setT] = React.useState(0);
      React.useEffect(() => {
        const start = performance.now();
        let raf = 0;
        const step = () => {
          setT((performance.now() - start) / 1000);
          raf = requestAnimationFrame(step);
        };
        raf = requestAnimationFrame(step);
        return () => cancelAnimationFrame(raf);
      }, []);
      const done = t >= 2.0;
      const level = done ? 0 : 0.22 + 0.65 * Math.abs(Math.sin(t * 4.4)) * (0.65 + 0.35 * Math.cos(t * 7.1));
      const evt = done
        ? { connected: true, voice: { active: true, phase: "done", heard: "Открой браузер", reply: "Открыла браузер" } }
        : { connected: true, voice: { active: true, phase: "listening", level } };
      return (
        <div style={{ width: "100vw", height: "100vh", display: "flex", alignItems: "center", justifyContent: "center", background: "#000000" }}>
          <Island
            event={evt as never}
            face={done ? { state: "idle" } : undefined}
            theme="dark"
            windowStyle="moon"
            onAction={() => {}}
            onConfirm={() => {}}
            onChipClick={() => {}}
            onStopSlow={() => {}}
          />
        </div>
      );
    }
    root.render(<IslandClip />);
  } else if (clip === "show-once") {
    await import("../../agent/src/styles.css");
    const { Island, Grid } = await import("../../ui/src");
    const { default: ShowCard } = await import("../../agent/src/tabs/ShowCard");
    (window as never as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
      invoke: () => Promise.resolve(null),
      transformCallback: () => 0,
    };
    document.documentElement.dataset.theme = "dark";
    document.documentElement.dataset.style = "moon";
    document.body.style.background = "#000000";
    const steps = [
      { kind: "launch", label: "Chrome" },
      { kind: "windows_layout", label: "3" },
      { kind: "media_play", label: "" },
      { kind: "launch", label: "Spotify" },
    ];
    const baseItems = [
      { id: "s-mic", kind: "button", x: 0, y: 0, w: 1, h: 1, label: "Микрофон", icon: "lucide:mic", actionId: "mic-toggle" },
      { id: "s-mute", kind: "button", x: 1, y: 0, w: 1, h: 1, label: "Без звука", icon: "lucide:volume-x", actionId: "out-mute" },
      { id: "s-rec", kind: "button", x: 2, y: 0, w: 1, h: 1, label: "Запись", icon: "lucide:circle", actionId: "obs-record" },
      { id: "s-term", kind: "button", x: 3, y: 0, w: 1, h: 1, label: "Терминал", icon: "lucide:terminal", actionId: "open-term" },
    ];
    const newBtn = { id: "s-morning", kind: "button", x: 0, y: 1, w: 1, h: 1, label: "Утро", icon: "lucide:sun", actionId: "show-morning" };
    function ShowOnceClip() {
      const [t, setT] = React.useState(0);
      React.useEffect(() => {
        const start = performance.now();
        let raf = 0;
        const step = () => {
          setT((performance.now() - start) / 1000);
          raf = requestAnimationFrame(step);
        };
        raf = requestAnimationFrame(step);
        return () => cancelAnimationFrame(raf);
      }, []);
      const items = t >= 3.25 ? [...baseItems, newBtn] : baseItems;
      return (
        <div style={{ width: "100vw", height: "100vh", display: "flex", alignItems: "center", justifyContent: "center", background: "#000000" }}>
          {t < 1.4 ? (
            <Island
              event={{ connected: true, voice: { active: true, phase: "listening", level: 0.35 } } as never}
              theme="dark"
              windowStyle="moon"
              showState={{ recording: true, seconds: 5, steps: 2 }}
              onAction={() => {}}
              onConfirm={() => {}}
              onChipClick={() => {}}
              onStopSlow={() => {}}
            />
          ) : t < 3.0 ? (
            <div style={{ width: 420, transform: t >= 2.55 && t <= 2.85 ? "scale(0.99)" : "none" }}>
              <ShowCard initialCard={{ name: "Утро", steps: steps as never }} />
            </div>
          ) : (
            <div data-theme="studio" style={{ width: 380, height: 220, position: "relative", borderRadius: 20, overflow: "hidden", background: "#1b1b1e", padding: 10, boxSizing: "border-box" }}>
              <Grid
                page={{ id: "main", name: "Main", items } as never}
                grid={{ cols: 4, rows: 2 }}
                orientation="portrait"
                data={{ online: true, vars: {}, sys: null, statuses: [], notifications: [], media: null, weather: null, obs: null, ai: null, twitch: null, youtube: null, icons: {} }}
                onPress={() => Promise.resolve()}
                onPressError={() => {}}
                onNavigate={() => {}}
                onDismiss={() => {}}
              />
            </div>
          )}
        </div>
      );
    }
    root.render(<ShowOnceClip />);
  } else if (clip === "window-home") {
    await import("../../agent/src/styles.css");
    localStorage.setItem("decka.wizard.done.v1", "1");
    localStorage.setItem("decka.editor.tips.v1", "1");
    fx.layout.display = { ...fx.layout.display, windowTheme: "dark", windowStyle: "moon" };
    const layout = { version: 1, ...fx.layout };
    const answers: Record<string, unknown> = {
      get_layout: layout,
      save_layout: { ok: true, issues: [] },
      list_devices: [],
      is_first_run: false,
      list_installed_apps: [],
      get_state: {
        connected: 1,
        hostName: "ORION-PC",
        addresses: ["192.168.1.42:3773"],
        listening: { bind: "0.0.0.0", port: 3773 },
        phoneBattery: { pct: 86, charging: false },
        voiceReady: true,
        vars: {},
      },
      list_actions: [],
      get_config: { port: 3773, bind: "0.0.0.0", wakeWord: { enabled: true }, ai: { enabled: true } },
      voice_status: { ready: true, state: "idle", model: "qwen3.5-4b", stt: "whisper-small", wake: true, gpu: "RTX 4070", ramMb: 420 },
      voice_commands: [],
      list_notes: [],
      list_reminders: [],
      get_integrations: {},
    };
    (window as never as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
      invoke: (cmd: string) => Promise.resolve(answers[cmd] ?? null),
      transformCallback: () => 0,
    };
    const { default: App } = await import("../../agent/src/App");
    root.render(<App />);
    if (q.get("scrollClip") === "1") {
      const start = performance.now();
      const tick = () => {
        const t = (performance.now() - start) / 1000;
        const scroller = document.querySelector(".main-scroll, .content, main");
        if (scroller) {
          const max = scroller.scrollHeight - scroller.clientHeight;
          if (max > 0) {
            const p = Math.max(0, Math.min(1, (t - 0.5) / 2.8));
            const ease = p < 0.5 ? 2 * p * p : 1 - Math.pow(-2 * p + 2, 2) / 2;
            scroller.scrollTop = ease * max;
          }
        }
        requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    }
    const start = performance.now();
    const tick = () => {
      const t = (performance.now() - start) / 1000;
      const scroller = document.querySelector(".main-scroll, .content, main");
      if (scroller) {
        const max = scroller.scrollHeight - scroller.clientHeight;
        if (max > 0) {
          const p = Math.max(0, Math.min(1, (t - 0.5) / 2.8));
          const ease = p < 0.5 ? 2 * p * p : 1 - Math.pow(-2 * p + 2, 2) / 2;
          scroller.scrollTop = ease * max;
        }
      }
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  }
} else {
  // The two bundles have their own style sheets that must not meet: only the scene's one is loaded.
  await import("../../client/src/styles.css");
  {
    document.body.style.background = "#000";
    localStorage.removeItem("decka.voicefab.v1");
    setState({ conn: "online", state: { vars: { "voice.ready": true }, voice: info, layout: { display: { theme: "amoled" }, pages: [] } } as never });
    if (q.get("theme") === "light") {
      // The app passes no theme to the voice screen (the phone's themes are all dark): the light look of the
      // component is drawn directly.
      const { default: VoiceScreen } = await import("../../client/src/voice/VoiceScreen");
      root.render(<VoiceScreen theme="light" voice={info as never} recording={false} level={0} onStop={() => {}} onClose={() => {}} />);
    } else {
      root.render(
        <>
          <VoiceFab />
          <VoiceConfirmSheet />
        </>,
      );
    }
  }
}
