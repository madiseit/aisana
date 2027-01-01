#!/usr/bin/env node
// Pictures of the voice pill (PC) and of the voice button, bubble and confirmation sheet (phone) for visual acceptance (T21.S).
// Builds tools/voice-shots with Vite, serves it, drives headless Chrome/Edge with the DevTools protocol.
//   node tools/voice-shots.mjs [outDir]      writes pill-*.png (360x160 css px, x3) and phone-*.png (800x360 css px, x2)
//   node tools/voice-shots.mjs --compare [outDir]
//       draws the baseline set with time and animations frozen and compares it with tools/visual-baseline/;
//       exit code 1 when a screen differs in more than 0.5 % of its pixels (pictures of the change go to outDir).
//   node tools/voice-shots.mjs --update-baseline
//       the only way to rewrite tools/visual-baseline/. ONLY=name,name limits both commands to those screens.
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, normalize } from "node:path";
import { createRequire } from "node:module";
import { pathToFileURL } from "node:url";
import { comparePixels, decodePng, encodePng } from "./lib/png-diff.mjs";

const THRESHOLD = 0.005;
const root = new URL("..", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
const args = process.argv.slice(2);
const compare = args.includes("--compare");
const updateBaseline = args.includes("--update-baseline");
const unknown = args.filter((a) => a.startsWith("--") && a !== "--compare" && a !== "--update-baseline");
if (unknown.length || (compare && updateBaseline)) throw new Error("use --compare or --update-baseline, nothing else");
const stable = compare || updateBaseline;
const baselineDir = join(root, "tools", "visual-baseline");
const outDir = updateBaseline ? baselineDir : (args.find((a) => !a.startsWith("--")) ?? join(root, ".tmp", compare ? "visual" : "shots"));
const dist = join(root, ".tmp", "voice-shots-dist");
const CHROME = [process.env.CHROME_PATH, "C:/Program Files/Google/Chrome/Application/chrome.exe", "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe", "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"].find((p) => p && existsSync(p));
if (!CHROME) throw new Error("Chrome or Edge not found: set CHROME_PATH");

const require = createRequire(join(root, "client", "package.json"));
const { build } = await import(pathToFileURL(require.resolve("vite")).href);
const react = (await import(pathToFileURL(require.resolve("@vitejs/plugin-react")).href)).default;
await build({
  root: join(root, "tools", "voice-shots"),
  resolve: {
    alias: {
      "@aisana/shared": join(root, "shared", "src", "index.ts"),
      "@aisana/ui": join(root, "ui", "src", "index.ts"),
      "@aisana/client": join(root, "client", "src", "index.ts"),
      "@aisana/agent": join(root, "agent", "src", "index.ts"),
    },
  },
  configFile: false,
  logLevel: "warn",
  plugins: [react()],
  base: "./",
  build: { outDir: dist, emptyOutDir: true, target: "chrome100" },
});

const MIME = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2" };
const server = createServer((req, res) => {
  const path = normalize(decodeURIComponent((req.url ?? "/").split("?")[0])).replace(/^[\\/]+/, "") || "index.html";
  let file = join(dist, path);
  // The settings window loads Phosphor icons from /phosphor (copied by agent/scripts/copy-phosphor.mjs, not in git)
  // and custom app icons (e.g. custom:assistant-cursor) from /icons (agent/public/icons).
  const phosphorDir = join(root, "agent", "public", "phosphor");
  const iconsDir = join(root, "agent", "public", "icons");
  const nmPhosphorDir = join(root, "node_modules", "@phosphor-icons", "core", "assets");
  if (!existsSync(file) && path.startsWith("phosphor")) {
    const pub = join(root, "agent", "public", path);
    file = existsSync(pub) ? pub : join(nmPhosphorDir, path.replace(/^phosphor[\\/]/, ""));
  }
  if (!existsSync(file) && path.startsWith("icons")) {
    const pub = join(root, "agent", "public", path);
    if (existsSync(pub)) file = pub;
  }
  if (!(file.startsWith(dist) || file.startsWith(phosphorDir) || file.startsWith(iconsDir) || file.startsWith(nmPhosphorDir)) || !existsSync(file)) return res.writeHead(404).end();
  res.writeHead(200, { "content-type": MIME[extname(file)] ?? "application/octet-stream" }).end(readFileSync(file));
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}/index.html`;

const PILL = { w: 360, h: 160, scale: 3 };
const PHONE = { w: 800, h: 360, scale: 2 };
const PORTRAIT = { w: 360, h: 800, scale: 2 };
const DECK = { w: 1280, h: 600, scale: 1 };
function t235bShots() {
  const out = {};
  const land = { w: 844, h: 390, scale: 1 };
  const port = { w: 390, h: 844, scale: 1 };
  for (const theme of ["amoled", "studio", "moon", "glass"]) {
    out[`t235b-demo-${theme}-land`] = [land, `scene=deck&theme=${theme}`];
    out[`t235b-demo-${theme}-port`] = [port, `scene=deck&theme=${theme}&orient=portrait`];
  }
  const gridShot = { w: 1100, h: 640, scale: 1 };
  out["t235b-widgets-sml-1"] = [gridShot, "scene=deck&theme=studio&pack=sml1"];
  out["t235b-widgets-sml-2"] = [gridShot, "scene=deck&theme=studio&pack=sml2"];
  out["t235b-widgets-sml-3"] = [gridShot, "scene=deck&theme=studio&pack=sml3"];
  out["t235b-widgets-empty"] = [gridShot, "scene=deck&theme=studio&pack=empty"];
  for (const lang of ["en", "ru"]) {
    out[`t235b-srv-pair-${lang}`] = [port, `scene=service&screen=pair&lang=${lang}`];
    out[`t235b-srv-qr-${lang}`] = [port, `scene=service&screen=qr&lang=${lang}`];
    out[`t235b-srv-link-${lang}`] = [port, `scene=service&screen=link&lang=${lang}`];
    out[`t235b-srv-update-${lang}`] = [port, `scene=service&screen=update&lang=${lang}`];
    out[`t235b-srv-perm-${lang}`] = [port, `scene=service&screen=perm&lang=${lang}`];
    out[`t235b-srv-menu-${lang}`] = [port, `scene=service&screen=menu&lang=${lang}`];
    out[`t235b-srv-skeleton-${lang}`] = [port, `scene=service&screen=skeleton&lang=${lang}`];
  }
  return out;
}
function t24Shots() {
  const out = {};
  const land = { w: 844, h: 390, scale: 1 };
  const port = { w: 390, h: 844, scale: 1 };
  const pc = { w: 1100, h: 800, scale: 1 };
  out["t24-media-sync-studio"] = [land, "scene=deck&theme=studio&pack=m24-lyrics-sync"];
  out["t24-media-sync-glass"] = [land, "scene=deck&theme=glass&pack=m24-lyrics-sync"];
  out["t24-media-plain-studio"] = [land, "scene=deck&theme=studio&pack=m24-lyrics-plain"];
  out["t24-media-plain-glass"] = [land, "scene=deck&theme=glass&pack=m24-lyrics-plain"];
  out["t24-weather-hourly"] = [land, "scene=deck&theme=studio&pack=m24-weather-hourly"];
  out["t24-reminders-phone"] = [land, "scene=deck&theme=studio&pack=m24-rem-repeat"];
  out["t24-reminders-pc"] = [pc, "scene=settings&theme=studio&lang=ru&go=reminders", ".rem-time-pill::0"];
  out["t24-integ-lyrics"] = [pc, "scene=settings&theme=studio&lang=ru&go=integrations"];
  out["t24-focus-switch"] = [pc, "scene=settings&theme=studio&lang=ru&go=look&focus=.settings-switch"];
  out["t24-focus-segmented"] = [pc, "scene=settings&theme=studio&lang=ru&go=look&focus=.segmented-item"];
  out["t24-focus-button"] = [pc, "scene=settings&theme=studio&lang=ru&go=integrations&focus=.btn-primary"];
  for (const step of [0, 1, 2]) {
    for (const scheme of ["light", "dark"]) {
      out[`t24-wizard-${step}-${scheme}`] = [pc, `scene=settings&theme=studio&lang=ru&scheme=${scheme}&wizard=${step}`];
    }
  }
  out["t24-phone-nolayout-ru"] = [port, "scene=deck&theme=studio&lang=ru&pack=m24-empty-deck"];
  return out;
}
function m26Shots() {
  const islandSize = { w: 600, h: 420, scale: 2 };
  const orbRowSize = { w: 760, h: 200, scale: 2 };
  const wallSheets = {};
  for (const theme of ["dark", "light"]) {
    for (const hover of [0, 1]) {
      wallSheets[`t27f-sheet-compact-${theme}-${hover ? "hover" : "rest"}`] = [{ w: 800, h: 160, scale: 1 }, `scene=island&mode=compact&voiceOff=1&lyrics=1&wall=1&hover=${hover}&theme=${theme}`];
    }
  }
  return {
    ...wallSheets,
    "m26-orb-states-dark": [orbRowSize, "scene=island&orbRow=1&theme=dark"],
    "m26-orb-states-light": [orbRowSize, "scene=island&orbRow=1&theme=light"],
    "m26-island-tab": [{ w: 300, h: 100, scale: 2 }, "scene=island&mode=tab&theme=dark"],
    "m26-island-compact-lyrics": [{ w: 480, h: 160, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=1&theme=dark"],
    "m26-island-compact-lyrics-hover": [{ w: 480, h: 160, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=1&hover=1&theme=dark"],
    "t26f-island-compact-lyrics-long-ru": [{ w: 700, h: 200, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=long&lang=ru&theme=dark"],
    "t26f-island-compact-lyrics-long-hover-ru": [{ w: 820, h: 200, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=long&hover=1&lang=ru&theme=dark"],
    "t26f-island-compact-lyrics-mid-ru": [{ w: 700, h: 200, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=1&lang=ru&theme=dark"],
    "m26-island-compact-voice": [{ w: 480, h: 160, scale: 2 }, "scene=island&mode=compact&state=listening&theme=dark"],
    "m26-island-solo-listening": [{ w: 400, h: 320, scale: 2 }, "scene=island&mode=expanded&state=listening&solo=1&lang=ru&theme=dark"],
    "m26-island-transition-mid": [islandSize, "scene=island&mode=expanded&state=thinking&transition=0.55&lang=ru&theme=dark"],
    "m26-island-expanded-slow-ru": [islandSize, "scene=island&mode=expanded&state=thinking&slow=1&lang=ru&theme=dark"],
    "m26-island-expanded-reply-en": [islandSize, "scene=island&mode=expanded&state=idle&reply=1&lang=en&theme=dark"],
    // T75.7: a card and the words that answer it.
    ...Object.fromEntries(["ru", "en", "de"].flatMap((lang) => [
      [`t757-card-send-${lang}`, [islandSize, `scene=island&mode=expanded&state=confirm&lang=${lang}&theme=dark&card=voice.confirm.chat_send&place=Telegram&what=${encodeURIComponent(lang === "ru" ? "буду в пять" : lang === "de" ? "ich komme um fünf" : "be there at five")}`]],
      [`t757-card-delete-${lang}`, [islandSize, `scene=island&mode=expanded&state=confirm&lang=${lang}&theme=light&card=voice.confirm.sleep`]],
    ])),
    "m26-island-expanded-reply-light": [islandSize, "scene=island&mode=expanded&state=idle&reply=1&lang=ru&theme=light"],
  "m26-island-expanded-reply-ru-dark": [islandSize, "scene=island&mode=expanded&state=idle&reply=1&lang=ru&theme=dark"],
  "m26-island-expanded-reply-en-light": [islandSize, "scene=island&mode=expanded&state=idle&reply=1&lang=en&theme=light"],
  "m26-island-expanded-error-ru-light": [islandSize, "scene=island&mode=expanded&state=error&lang=ru&theme=light"],
  "m26-island-expanded-slow-en-light": [islandSize, "scene=island&mode=expanded&state=thinking&slow=1&lang=en&theme=light"],
  "m26-island-tab-light": [{ w: 300, h: 100, scale: 2 }, "scene=island&mode=tab&theme=light"],
  "m26-island-compact-lyrics-light": [{ w: 480, h: 160, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=1&theme=light"],
    "m26-island-expanded-error": [islandSize, "scene=island&mode=expanded&state=error&reply=1&replyText=Didn%27t+get+that&lang=en&theme=dark"],
    "m26f9-answer-hover": [islandSize, "scene=island&mode=expanded&state=idle&reply=1&lang=en&theme=dark&hoverBtn=insert"],
    "m26f9-answer-lang-menu": [{ w: 600, h: 560, scale: 2 }, "scene=island&mode=expanded&state=idle&reply=1&lang=ru&theme=dark&langMenu=1"],
    "m26f9-answer-copied": [islandSize, "scene=island&mode=expanded&state=idle&reply=1&lang=en&theme=dark&copied=1"],
    "m26f11-compact-lyrics-hover-ru-dark": [{ w: 480, h: 160, scale: 2 }, "scene=island&mode=compact&voiceOff=1&songScene=lyrics&hover=1&lang=ru&theme=dark"],
    "m26f11-compact-lyrics-hover-en-dark": [{ w: 480, h: 160, scale: 2 }, "scene=island&mode=compact&voiceOff=1&songScene=lyrics&hover=1&lang=en&theme=dark"],
    "m26f11-compact-lyrics-hover-ru-light": [{ w: 480, h: 160, scale: 2 }, "scene=island&mode=compact&voiceOff=1&songScene=lyrics&hover=1&lang=ru&theme=light"],
    "m26f11-compact-lyrics-hover-muted-en-light": [{ w: 480, h: 160, scale: 2 }, "scene=island&mode=compact&voiceOff=1&songScene=lyrics&hover=1&muted=1&lang=en&theme=light"],
    "m26f12-compact-countdown-ru-dark": [{ w: 480, h: 160, scale: 2 }, "scene=island&mode=compact&voiceOff=1&songScene=countdown&hover=1&lang=ru&theme=dark"],
    "m26f12-compact-countdown-en-light": [{ w: 480, h: 160, scale: 2 }, "scene=island&mode=compact&voiceOff=1&songScene=countdown&lang=en&theme=light"],
    "m26f12-compact-unknown-ru-dark": [{ w: 480, h: 160, scale: 2 }, "scene=island&mode=compact&voiceOff=1&songScene=unknown&lang=ru&theme=dark"],
    "m26f12-compact-unknown-en-light": [{ w: 480, h: 160, scale: 2 }, "scene=island&mode=compact&voiceOff=1&songScene=unknown&lang=en&theme=light"],
    "m26f12-compact-nolyrics-ru-dark": [{ w: 480, h: 160, scale: 2 }, "scene=island&mode=compact&voiceOff=1&songScene=nolyrics&lang=ru&theme=dark"],
    "m26f12-compact-nolyrics-en-light": [{ w: 480, h: 160, scale: 2 }, "scene=island&mode=compact&voiceOff=1&songScene=nolyrics&hover=1&lang=en&theme=light"],
    "t26f14-compact-1line-ru-dark": [{ w: 600, h: 180, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=1line&lang=ru&theme=dark"],
    "t26f14-compact-1line-ru-light": [{ w: 600, h: 180, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=1line&lang=ru&theme=light"],
    "t26f14-compact-1line-hover-ru-dark": [{ w: 600, h: 200, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=1line&hover=1&lang=ru&theme=dark"],
    "t26f14-compact-1line-hover-ru-light": [{ w: 600, h: 200, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=1line&hover=1&lang=ru&theme=light"],
    "t26f14-compact-short-ru-dark": [{ w: 600, h: 180, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=1&lang=ru&theme=dark"],
    "t26f14-compact-short-ru-light": [{ w: 600, h: 180, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=1&lang=ru&theme=light"],
    "t26f14-compact-long-ru-dark": [{ w: 600, h: 240, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=3lines&lang=ru&theme=dark"],
    "t26f14-compact-long-ru-light": [{ w: 600, h: 240, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=3lines&lang=ru&theme=light"],
    "t26f14-compact-long-hover-ru-dark": [{ w: 600, h: 260, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=3lines&hover=1&lang=ru&theme=dark"],
    "t26f14-compact-long-hover-ru-light": [{ w: 600, h: 260, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=3lines&hover=1&lang=ru&theme=light"],
    "t26f14-compact-countdown-hover-ru-dark": [{ w: 600, h: 200, scale: 2 }, "scene=island&mode=compact&voiceOff=1&songScene=countdown&hover=1&lang=ru&theme=dark"],
    "t26f14-compact-countdown-hover-ru-light": [{ w: 600, h: 200, scale: 2 }, "scene=island&mode=compact&voiceOff=1&songScene=countdown&hover=1&lang=ru&theme=light"],
    "m28-voice-ready-light": [{ w: 1100, h: 1150, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=voice", "#voice-sec-stt > .disclosure-trigger::0|#voice-check button::0"],
    "m28-voice-ready-dark": [{ w: 1100, h: 1150, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=voice", "#voice-sec-stt > .disclosure-trigger::0|#voice-check button::0"],
    "m28-voice-checkfail-light": [{ w: 1100, h: 1150, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=voice&check=error", "#voice-sec-stt > .disclosure-trigger::0|#voice-check button::0"],
    "m28-voice-checkfail-dark": [{ w: 1100, h: 1150, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=voice&check=error", "#voice-sec-stt > .disclosure-trigger::0|#voice-check button::0"],
    "m28-voice-error-light": [{ w: 1100, h: 900, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=voice&voiceError=vram"],
    "m28-voice-error-dark": [{ w: 1100, h: 900, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=voice&voiceError=model_file"],
    "t285b-compact-short-light": [{ w: 540, h: 180, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=1line&lang=ru&theme=light"],
    "t285b-compact-short-dark": [{ w: 540, h: 180, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=1line&lang=ru&theme=dark"],
    "t285b-compact-long-light": [{ w: 540, h: 180, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=long&lang=ru&theme=light"],
    "t285b-compact-long-dark": [{ w: 540, h: 180, scale: 2 }, "scene=island&mode=compact&voiceOff=1&lyrics=long&lang=ru&theme=dark"],
  };
}
function m27Shots() {
  const overlaySize = { w: 960, h: 540, scale: 1 };
  const settingsSize = { w: 860, h: 1850, scale: 1 };
  return {
    "m27-overlay-dark-ru": [overlaySize, "scene=m27&part=overlay&theme=dark&scheme=dark&lang=ru"],
    "m27-overlay-light-en": [overlaySize, "scene=m27&part=overlay&theme=light&scheme=light&lang=en"],
    "m27-settings-dark-ru": [settingsSize, "scene=m27&part=settings&theme=dark&scheme=dark&lang=ru"],
    "m27-settings-light-en": [settingsSize, "scene=m27&part=settings&theme=light&scheme=light&lang=en"],
  };
}
// T23: the settings window (Russian) in both colour schemes: pages, a search with results and the minimum window width.
function settingsShots() {
  const out = {};
  const pages = ["look", "phone", "voice", "reminders", "integrations", "actions", "settings", "about"];
  for (const scheme of ["light", "dark"]) {
    const base = `scene=settings&theme=studio&lang=ru&scheme=${scheme}`;
    for (const page of ["look", "voice", "reminders", "integrations"]) {
      const h = page === "voice" ? 1500 : page === "integrations" ? 900 : 760;
      out[`t23-${page}-${scheme}`] = [{ w: 1100, h, scale: 1 }, `${base}&go=${page}`];
    }
    out[`t23-search-${scheme}`] = [{ w: 1100, h: 760, scale: 1 }, `${base}&go=look&type=%D0%B3%D0%BE%D0%BB%D0%BE%D1%81`];
    // T23.R3: the Keys editor with the phone widgets in its preview.
    out[`t23-keys-${scheme}`] = [{ w: 1280, h: 900, scale: 1 }, `${base}&go=deck`];
    out[`t23-minwidth-${scheme}`] = [{ w: 820, h: 760, scale: 1 }, `${base}&go=settings`];
    out[`t23-minwidth-voice-${scheme}`] = [{ w: 820, h: 1500, scale: 1 }, `${base}&go=voice`];
    for (const w of [1280, 2560]) {
      for (const page of pages) {
        const h = page === "voice" ? 1400 : 900;
        out[`t23-${page}-${w}-${scheme}`] = [{ w, h, scale: 1 }, `${base}&go=${page}`];
      }
    }
  }
  return out;
}
function audit2Shots() {
  const out = {};
  const pc = { w: 1100, h: 860, scale: 1 };
  const port = { w: 390, h: 844, scale: 1 };
  const land = { w: 844, h: 390, scale: 1 };
  const isl = { w: 560, h: 240, scale: 2 };
  const islTab = { w: 320, h: 64, scale: 2 };
  for (const scheme of ["light", "dark"]) {
    for (const lang of ["ru", "en"]) {
      for (const page of ["look", "phone", "voice", "screen_help", "reminders", "integrations", "actions", "settings", "about", "deck"]) {
        if (lang === "en" && !["voice", "screen_help", "integrations", "settings"].includes(page)) continue;
        out[`a2-${page}-${lang}-${scheme}`] = [pc, `scene=settings&theme=studio&lang=${lang}&scheme=${scheme}&go=${page}`];
      }
      out[`a2-commands-${lang}-${scheme}`] = [pc, `scene=settings&theme=studio&lang=${lang}&scheme=${scheme}&go=voice&focus=%23voice-commands%20input`, "#voice-commands button::0"];
    }
    out[`a2-isl-tab-${scheme}`] = [islTab, `scene=island&mode=tab&voiceOff=1&songScene=lyrics&musicLevel=0.72&theme=${scheme}`];
    out[`a2-isl-countdown-${scheme}`] = [{ w: 540, h: 180, scale: 2 }, `scene=island&mode=compact&voiceOff=1&songScene=countdown&nextInSec=12&lang=ru&theme=${scheme}`];
    out[`a2-isl-lyrics-${scheme}`] = [{ w: 540, h: 180, scale: 2 }, `scene=island&mode=compact&voiceOff=1&lyrics=1line&lang=ru&theme=${scheme}`];
    out[`a2-isl-hover-${scheme}`] = [{ w: 540, h: 180, scale: 2 }, `scene=island&mode=compact&voiceOff=1&lyrics=1line&hover=1&lang=ru&theme=${scheme}`];
    out[`a2-isl-listen-${scheme}`] = [isl, `scene=island&mode=expanded&state=listening&solo=1&lang=ru&theme=${scheme}`];
    out[`a2-isl-think-${scheme}`] = [isl, `scene=island&mode=expanded&state=thinking&lang=ru&theme=${scheme}`];
    out[`a2-isl-reply-${scheme}`] = [isl, `scene=island&mode=expanded&state=done&reply=1&lang=ru&theme=${scheme}`];
    out[`a2-isl-reply-en-${scheme}`] = [isl, `scene=island&mode=expanded&state=done&reply=1&lang=en&theme=${scheme}`];
    out[`a2-isl-confirm-${scheme}`] = [isl, `scene=island&mode=expanded&state=confirm&lang=ru&theme=${scheme}`];
    out[`a2-isl-error-${scheme}`] = [isl, `scene=island&mode=expanded&state=error&lang=ru&theme=${scheme}`];
    out[`a2-isl-guide-${scheme}`] = [{ w: 960, h: 540, scale: 1 }, `scene=m27&part=overlay&theme=${scheme}&scheme=${scheme}&lang=ru`];
    out[`a2-isl-guide-en-${scheme}`] = [{ w: 960, h: 540, scale: 1 }, `scene=m27&part=overlay&theme=${scheme}&scheme=${scheme}&lang=en`];
  }
  for (const lang of ["ru", "en"]) {
    out[`a2-ph-grid-${lang}`] = [land, `scene=deck&theme=studio&lang=${lang}`];
    out[`a2-ph-widgets-${lang}`] = [{ w: 1100, h: 640, scale: 1 }, `scene=deck&theme=amoled&pack=sml1&lang=${lang}`];
    out[`a2-ph-pair-${lang}`] = [port, `scene=service&screen=pair&lang=${lang}`];
    out[`a2-ph-link-${lang}`] = [port, `scene=service&screen=link&lang=${lang}`];
    out[`a2-ph-menu-${lang}`] = [port, `scene=service&screen=menu&lang=${lang}`];
  }
  return out;
}

function m31Shots() {
  const pc = { w: 1100, h: 860, scale: 1 };
  const isl = { w: 560, h: 260, scale: 2 };
  const port = { w: 390, h: 844, scale: 1 };
  const out = {};
  for (const scheme of ["light", "dark"]) {
    out[`m31-settings-look-ru-${scheme}`] = [pc, `scene=settings&theme=studio&lang=ru&scheme=${scheme}&go=look`];
    out[`m31-settings-voice-ru-${scheme}`] = [{ w: 1100, h: 1200, scale: 1 }, `scene=settings&theme=studio&lang=ru&scheme=${scheme}&go=voice`];
    out[`m31-settings-integrations-ru-${scheme}`] = [pc, `scene=settings&theme=studio&lang=ru&scheme=${scheme}&go=integrations`];
    out[`m31-settings-notes-ru-${scheme}`] = [pc, `scene=settings&theme=studio&lang=ru&scheme=${scheme}&go=notes`];
    out[`m31-settings-notes-en-${scheme}`] = [pc, `scene=settings&theme=studio&lang=en&scheme=${scheme}&go=notes`];
    out[`m31-island-reply-${scheme}`] = [isl, `scene=island&mode=expanded&state=done&reply=1&lang=ru&theme=${scheme}`];
    out[`m31-island-error-${scheme}`] = [isl, `scene=island&mode=expanded&state=error&lang=ru&theme=${scheme}`];
    out[`m31-island-confirm-${scheme}`] = [isl, `scene=island&mode=expanded&state=confirm&lang=ru&theme=${scheme}`];
  }
  out["m31-settings-voice-en-dark"] = [{ w: 1100, h: 1200, scale: 1 }, "scene=settings&theme=studio&lang=en&scheme=dark&go=voice"];
  out["m31-settings-reminders-ru-light"] = [pc, "scene=settings&theme=studio&lang=ru&scheme=light&go=reminders"];
  out["m31-settings-about-ru-dark"] = [pc, "scene=settings&theme=studio&lang=ru&scheme=dark&go=about"];
  for (const step of [0, 1, 2]) {
    out[`m31-wizard-${step}-ru-dark`] = [pc, `scene=settings&theme=studio&lang=ru&scheme=dark&wizard=${step}`];
  }
  out["m31-wizard-1-en-light"] = [pc, "scene=settings&theme=studio&lang=en&scheme=light&wizard=1"];
  out["m31-island-memory-dark"] = [{ w: 560, h: 290, scale: 2 }, "scene=island&mode=expanded&state=done&mem=1&heard=%D0%A7%D1%82%D0%BE+%D0%B5%D1%81%D1%82+%D0%BF%D0%B0%D0%BC%D1%8F%D1%82%D1%8C%3F&lang=ru&theme=dark"];
  out["m31-island-rec-dark"] = [isl, "scene=island&mode=expanded&state=done&reply=1&rec=1&lang=ru&theme=dark"];
  out["m31-phone-16x9-ru"] = [{ w: 800, h: 450, scale: 1 }, "scene=deck&theme=studio&lang=ru"];
  out["m31-phone-185x9-ru"] = [{ w: 848, h: 412, scale: 1 }, "scene=deck&theme=studio&lang=ru"];
  out["m31-phone-20x9-en"] = [{ w: 915, h: 412, scale: 1 }, "scene=deck&theme=studio&lang=en"];
  out["m31-phone-4x3-ru"] = [{ w: 1024, h: 768, scale: 1 }, "scene=deck&theme=studio&lang=ru"];
  out["m31-phone-portrait-ru"] = [port, "scene=deck&theme=studio&lang=ru"];
  out["m31-phone-amoled-ru"] = [{ w: 844, h: 390, scale: 1 }, "scene=deck&theme=amoled&lang=ru"];
  out["m31-phone-menu-ru"] = [port, "scene=service&screen=menu&lang=ru"];
  out["m31-phone-pair-ru"] = [port, "scene=service&screen=pair&err=1&lang=ru"];
  out["m31-phone-pair-en"] = [port, "scene=service&screen=pair&err=1&lang=en"];
  out["m31-phone-link-ru"] = [port, "scene=service&screen=link&lang=ru"];
  out["m31-phone-screensaver-ru"] = [port, "scene=service&screen=saver&lang=ru"];
  out["m31-phone-holdring"] = [{ w: 220, h: 220, scale: 2 }, "scene=service&screen=holdring&lang=ru"];
  return out;
}

/** T32.G: the editor of the keys in both orientations and the four looks, and the phone with the same page. */
function editorShots() {
  const out = {};
  for (const theme of ["amoled", "studio", "moon", "glass"]) {
    out[`editor-landscape-${theme}`] = [{ w: 1360, h: 900, scale: 1 }, `scene=settings&theme=${theme}&lang=ru&scheme=dark&pack=g-landscape&go=layout`];
    out[`editor-portrait-${theme}`] = [{ w: 1360, h: 900, scale: 1 }, `scene=settings&theme=${theme}&lang=ru&scheme=dark&pack=g-portrait&go=layout`];
  }
  out["editor-phone-portrait"] = [{ w: 412, h: 915, scale: 2 }, "scene=deck&theme=studio&lang=ru&pack=g-portrait"];
  out["editor-phone-landscape"] = [{ w: 915, h: 412, scale: 2 }, "scene=deck&theme=studio&lang=ru&pack=g-landscape"];
  return out;
}

function m32Shots() {
  const pc = { w: 1100, h: 1000, scale: 1 };
  const port = { w: 390, h: 844, scale: 2 };
  const tray = { w: 344, h: 444, scale: 2 };
  return {
    "m32-voice-wake-light": [pc, "scene=settings&theme=studio&lang=ru&scheme=light&go=voice&wakeDemo=1&scroll=wake"],
    "m32-voice-wake-dark": [pc, "scene=settings&theme=studio&lang=ru&scheme=dark&go=voice&wakeDemo=1&scroll=wake"],
    "m32-calendar-light": [pc, "scene=settings&theme=studio&lang=ru&scheme=light&go=integrations&calDemo=1", "#section-integrations-calendar"],
    "m32-calendar-dark": [pc, "scene=settings&theme=studio&lang=ru&scheme=dark&go=integrations&calDemo=1", "#section-integrations-calendar"],
    "m32-tray-favs-light": [{ w: 1100, h: 1100, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=settings"],
    "m32-tray-favs-dark": [{ w: 1100, h: 1100, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=settings"],
    "m32-cal-widget-light": [{ w: 710, h: 310, scale: 2 }, "scene=m32-cal&lang=ru&theme=light"],
    "m32-cal-widget-dark": [{ w: 710, h: 310, scale: 2 }, "scene=m32-cal&lang=ru&theme=dark"],
    "m32-tray-mini-light": [tray, "scene=service&screen=tray&lang=ru&theme=light"],
    "m32-tray-mini-dark": [tray, "scene=service&screen=tray&lang=ru&theme=dark"],
    "m32-tray-mini-en-light": [tray, "scene=service&screen=tray&lang=en&theme=light"],
    "m32-tray-mini-en-dark": [tray, "scene=service&screen=tray&lang=en&theme=dark"],
    "m32-phone-pcs-dark": [port, "scene=service&screen=pcs&lang=ru&theme=studio"],
    "m32-phone-pcs-glass": [port, "scene=service&screen=pcs&lang=ru&theme=glass"],
  };
}

function m33Shots() {
  const pc = { w: 1100, h: 900, scale: 1 };
  return {
    "m33-reply-light": [pc, "scene=settings&theme=studio&lang=ru&scheme=light&go=voice&scroll=reply"],
    "m33-reply-dark": [pc, "scene=settings&theme=studio&lang=ru&scheme=dark&go=voice&scroll=reply"],
  };
}

function m68Shots() {
  const pc = { w: 1100, h: 760, scale: 1 };
  return {
    "m68-voice-ru": [pc, "scene=settings&theme=studio&lang=ru&scheme=dark&go=voice&scroll=reply"],
    "m68-voice-en": [pc, "scene=settings&theme=studio&lang=en&scheme=dark&go=voice&scroll=reply"],
  };
}

function m35Shots() {
  const box = { w: 520, h: 170, scale: 2 };
  const zoom4 = { w: 520, h: 170, scale: 4 };
  return {
    "m35-island-song-dark": [box, "scene=island&mode=compact&voiceOff=1&songScene=lyrics&lyrics=1line&musicLevel=0.72&lang=ru&theme=dark"],
    "m35-island-song-light": [box, "scene=island&mode=compact&voiceOff=1&songScene=lyrics&lyrics=1line&musicLevel=0.72&lang=ru&theme=light"],
    "m35-island-song-corners-dark": [zoom4, "scene=island&mode=compact&voiceOff=1&songScene=lyrics&lyrics=1line&musicLevel=0.72&lang=ru&theme=dark"],
    "m35-island-song-corners-light": [zoom4, "scene=island&mode=compact&voiceOff=1&songScene=lyrics&lyrics=1line&musicLevel=0.72&lang=ru&theme=light"],
    "m35-island-song-wall": [box, "scene=island&mode=compact&voiceOff=1&songScene=lyrics&lyrics=1line&musicLevel=0.72&lang=ru&theme=dark&wall=1"],
    "m35-island-song-seek-hover": [box, "scene=island&mode=compact&voiceOff=1&songScene=lyrics&lyrics=1line&musicLevel=0.72&lang=ru&theme=dark&seekHover=1"],
    "m35-island-song-hidden-dark": [box, "scene=island&mode=compact&voiceOff=1&songScene=lyrics&lyrics=1line&lyricsMode=off&musicLevel=0.72&lang=ru&theme=dark"],
    "m35-island-song-pinned-paused-dark": [box, "scene=island&mode=compact&voiceOff=1&songScene=lyrics&lyrics=1line&lyricsMode=always&playing=0&musicLevel=0&lang=ru&theme=dark"],
    "m35-island-song-nolyrics-dark": [box, "scene=island&mode=compact&voiceOff=1&songScene=nolyrics&musicLevel=0.72&lang=ru&theme=dark"],
    "m35-island-song-nolyrics-light": [box, "scene=island&mode=compact&voiceOff=1&songScene=nolyrics&musicLevel=0.72&lang=ru&theme=light"],
    "m35-island-song-voice-dark": [box, "scene=island&mode=compact&state=listening&heard=Сделай%20потише&songScene=nolyrics&musicLevel=0.72&lang=ru&theme=dark"],
    "m35-island-song-long-dark": [box, "scene=island&mode=compact&voiceOff=1&songScene=lyrics&lyrics=long&musicLevel=0.72&lang=ru&theme=dark"],
    "m35-island-song-long-light": [box, "scene=island&mode=compact&voiceOff=1&songScene=lyrics&lyrics=long&musicLevel=0.72&lang=ru&theme=light"],
  };
}

function t352bShots() {
  const out = {};
  const pages = ["look", "voice", "integrations", "notes", "deck", "phone", "screen_help", "reminders", "actions", "settings", "about"];
  for (const w of [1100, 1440]) {
    for (const scheme of ["dark", "light"]) {
      for (const page of pages) {
        const h = page === "voice" ? 1350 : 950;
        out[`t352b-${page}-${w}-${scheme}`] = [{ w, h, scale: 1 }, `scene=settings&theme=studio&lang=ru&scheme=${scheme}&go=${page}`];
      }
      out[`t352c-look-portrait-${w}-${scheme}`] = [{ w, h: 950, scale: 1 }, `scene=settings&theme=studio&lang=ru&scheme=${scheme}&orient=portrait&go=look`];
      out[`t352c-integ-detail-${w}-${scheme}`] = [{ w, h: 950, scale: 1 }, `scene=settings&theme=studio&lang=ru&scheme=${scheme}&go=integrations`, "#section-integrations-obs"];
    }
  }
  return out;
}

const SHOTS = {
  "theme-amoled": [DECK, "scene=deck&theme=amoled"],
  "theme-studio": [DECK, "scene=deck&theme=studio"],
  "theme-moon": [DECK, "scene=deck&theme=moon"],
  "theme-glass": [DECK, "scene=deck&theme=glass"],
  settings: [{ w: 1100, h: 700, scale: 1 }, "scene=settings&theme=studio"],
  // Landing pictures (T22.3): `click` selects an item of the editor before the shot.
  "pc-editor": [{ w: 1600, h: 1000, scale: 1 }, "scene=settings&theme=studio", ".editor-item::6"],
  // M22 (T22.S): the new widgets, the windows and the pill labels.
  "m22-widgets": [DECK, "scene=deck&m22=1&theme=glass"],
  "m22-widgets-amoled": [DECK, "scene=deck&m22=1&theme=amoled"],
  "m22-reminders-window": [{ w: 1100, h: 700, scale: 1 }, "scene=settings&theme=studio&go=reminders"],
  "m22-lists-window": [{ w: 1100, h: 700, scale: 1 }, "scene=settings&theme=studio&go=reminders", ".segmented-track button::1"],
  "m22-voice-window": [{ w: 1100, h: 1300, scale: 1 }, "scene=settings&theme=studio&go=voice"],
  ...settingsShots(),
  ...t235bShots(),
  ...t24Shots(),
  ...m26Shots(),
  ...m27Shots(),
  ...m33Shots(),
  ...m68Shots(),
  ...m35Shots(),
  ...t352bShots(),
  "t44b-editor-gestures-dark": [{ w: 1280, h: 1260, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&pack=t44-gestures&go=deck", ".editor-item::0|.disclosure-trigger::0"],
  "t44b-editor-gestures-light": [{ w: 1280, h: 1260, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&pack=t44-gestures&go=deck", ".editor-item::0|.disclosure-trigger::0"],
  "t44b-phone-gestures": [{ w: 844, h: 390, scale: 1 }, "scene=deck&theme=studio&lang=ru&pack=t44-gestures"],
  "t48w-2x3-idle": [{ w: 412, h: 732, scale: 1 }, "scene=deck&theme=studio&lang=ru&pack=t48-widget&orient=portrait&assistantState=idle"],
  "t48w-2x3-listen": [{ w: 412, h: 732, scale: 1 }, "scene=deck&theme=studio&lang=ru&pack=t48-widget&orient=portrait&assistantState=listen"],
  "t48w-2x3-reply": [{ w: 412, h: 732, scale: 1 }, "scene=deck&theme=studio&lang=ru&pack=t48-widget&orient=portrait&assistantState=reply"],
  "t48w-2x3-confirm": [{ w: 412, h: 732, scale: 1 }, "scene=deck&theme=studio&lang=ru&pack=t48-widget&orient=portrait&assistantState=confirm"],
  "t48w-2x3-pc-off": [{ w: 412, h: 732, scale: 1 }, "scene=deck&theme=studio&lang=ru&pack=t48-widget&orient=portrait&assistantState=pc_off"],
  "t48w-4x2-idle": [{ w: 720, h: 360, scale: 1 }, "scene=deck&theme=studio&lang=ru&pack=t48-widget&orient=landscape&assistantState=idle"],
  "t48w-4x2-listen": [{ w: 720, h: 360, scale: 1 }, "scene=deck&theme=studio&lang=ru&pack=t48-widget&orient=landscape&assistantState=listen"],
  "t48w-4x2-reply": [{ w: 720, h: 360, scale: 1 }, "scene=deck&theme=studio&lang=ru&pack=t48-widget&orient=landscape&assistantState=reply"],
  "t48w-4x2-confirm": [{ w: 720, h: 360, scale: 1 }, "scene=deck&theme=studio&lang=ru&pack=t48-widget&orient=landscape&assistantState=confirm"],
  "t48w-4x2-pc-off": [{ w: 720, h: 360, scale: 1 }, "scene=deck&theme=studio&lang=ru&pack=t48-widget&orient=landscape&assistantState=pc_off"],
  "t48w-panel-assistant-off": [{ w: 720, h: 360, scale: 1 }, "scene=deck&theme=studio&lang=ru&pack=t48-widget&orient=landscape&assistantOff=1"],
  "t47b-train-phrase-dark": [{ w: 900, h: 720, scale: 1 }, "scene=train&stage=phrase&lang=ru&scheme=dark"],
  "t47b-train-phrase-light": [{ w: 900, h: 720, scale: 1 }, "scene=train&stage=phrase&lang=ru&scheme=light"],
  "t47b-train-working-dark": [{ w: 900, h: 540, scale: 1 }, "scene=train&stage=working&lang=ru&scheme=dark"],
  "t47b-train-working-light": [{ w: 900, h: 540, scale: 1 }, "scene=train&stage=working&lang=ru&scheme=light"],
  "t47b-train-result-dark": [{ w: 900, h: 560, scale: 1 }, "scene=train&stage=result&lang=ru&scheme=dark"],
  "t47b-train-result-light": [{ w: 900, h: 560, scale: 1 }, "scene=train&stage=result&lang=en&scheme=light"],
  "t48b-light-44-idle": [{ w: 280, h: 72, scale: 2 }, "scene=ring-light&view=44&ringState=idle&lang=ru"],
  "t48b-light-44-think": [{ w: 280, h: 72, scale: 2 }, "scene=ring-light&view=44&ringState=think&lang=ru"],
  "t48b-light-44-error": [{ w: 280, h: 72, scale: 2 }, "scene=ring-light&view=44&ringState=error&lang=ru"],
  "t48b-light-44-muted": [{ w: 280, h: 72, scale: 2 }, "scene=ring-light&view=44&ringState=muted&lang=ru"],
  "t48b-light-phone-idle": [{ w: 390, h: 844, scale: 1 }, "scene=ring-light&view=phone&ringState=idle&lang=ru"],
  "t48b-light-phone-think": [{ w: 390, h: 844, scale: 1 }, "scene=ring-light&view=phone&ringState=think&lang=ru"],
  "t48b-light-phone-error": [{ w: 390, h: 844, scale: 1 }, "scene=ring-light&view=phone&ringState=error&lang=ru"],
  "t48b-light-phone-muted": [{ w: 390, h: 844, scale: 1 }, "scene=ring-light&view=phone&ringState=muted&lang=ru"],
  "t48r-ring-10-dark": [{ w: 1020, h: 420, scale: 1 }, "scene=ring-10&theme=dark"],
  "t48r-ring-10-light": [{ w: 1020, h: 420, scale: 1 }, "scene=ring-10&theme=light"],
  "t29-tab-notch-light": [{ w: 320, h: 64, scale: 2 }, "scene=island&mode=tab&voiceOff=1&songScene=lyrics&musicLevel=0.72&theme=light"],
  "t29-tab-notch-dark": [{ w: 320, h: 64, scale: 2 }, "scene=island&mode=tab&voiceOff=1&songScene=lyrics&musicLevel=0.72&theme=dark"],
  "t29-dictation-orb-light": [{ w: 320, h: 120, scale: 2 }, "scene=island&dictation=1&state=error&error=1&lang=ru&theme=light"],
  "t29-dictation-orb-dark": [{ w: 320, h: 120, scale: 2 }, "scene=island&dictation=1&state=error&error=1&lang=ru&theme=dark"],
  "t29-confirm-light": [{ w: 540, h: 240, scale: 2 }, "scene=island&mode=expanded&state=confirm&lang=ru&theme=light"],
  "t29-confirm-dark": [{ w: 540, h: 240, scale: 2 }, "scene=island&mode=expanded&state=confirm&lang=ru&theme=dark"],
  "t29-voice-settings-light": [{ w: 1100, h: 1100, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=voice"],
  "t29-voice-settings-dark": [{ w: 1100, h: 1100, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=voice"],
  "t29-commands-light": [{ w: 1100, h: 900, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=voice&focus=%23voice-commands%20input", "#voice-commands button::0"],
  "t29-commands-dark": [{ w: 1100, h: 900, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=voice&focus=%23voice-commands%20input", "#voice-commands button::0"],
  "t29-screen-help-light": [{ w: 1100, h: 800, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=screen_help"],
  "t29-screen-help-dark": [{ w: 1100, h: 800, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=screen_help"],
  "t29-integrations-light": [{ w: 1100, h: 950, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=integrations"],
  "t29-integrations-dark": [{ w: 1100, h: 950, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=integrations"],
  "t30-rec-tab-light": [{ w: 320, h: 64, scale: 2 }, "scene=island&mode=tab&voiceOff=1&rec=1&theme=light"],
  "t30-rec-tab-dark": [{ w: 320, h: 64, scale: 2 }, "scene=island&mode=tab&voiceOff=1&rec=1&theme=dark"],
  "t30-rec-exp-light": [{ w: 560, h: 240, scale: 2 }, "scene=island&mode=expanded&state=done&reply=1&rec=1&lang=ru&theme=light"],
  "t30-rec-exp-dark": [{ w: 560, h: 240, scale: 2 }, "scene=island&mode=expanded&state=done&reply=1&rec=1&lang=ru&theme=dark"],
  "t30-memory-light": [{ w: 560, h: 290, scale: 2 }, "scene=island&mode=expanded&state=done&mem=1&heard=%D0%A7%D1%82%D0%BE+%D0%B5%D1%81%D1%82+%D0%BF%D0%B0%D0%BC%D1%8F%D1%82%D1%8C%3F&lang=ru&theme=light"],
  "t30-memory-dark": [{ w: 560, h: 290, scale: 2 }, "scene=island&mode=expanded&state=done&mem=1&heard=%D0%A7%D1%82%D0%BE+%D0%B5%D1%81%D1%82+%D0%BF%D0%B0%D0%BC%D1%8F%D1%82%D1%8C%3F&lang=ru&theme=dark"],
  "t30-notes-light": [{ w: 1100, h: 800, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=notes"],
  "t30-notes-dark": [{ w: 1100, h: 800, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=notes"],
  "t30-ha-light": [{ w: 1100, h: 1250, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=integrations", "#section-integrations-ha button::0"],
  "t30-ha-dark": [{ w: 1100, h: 1250, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=integrations", "#section-integrations-ha button::0"],
  "t30-phone-battery-light": [{ w: 380, h: 220, scale: 2 }, "scene=m30-battery&lang=ru&theme=light"],
  "t30-phone-battery-dark": [{ w: 380, h: 220, scale: 2 }, "scene=m30-battery&lang=ru&theme=dark"],
  ...audit2Shots(),
  ...m31Shots(),
  ...m32Shots(),
  ...editorShots(),
  "m49-voice-weak-off-light": [{ w: 1100, h: 760, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=voice&weakPc=1&voiceState=off"],
  "m49-voice-weak-off-dark": [{ w: 1100, h: 760, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=voice&weakPc=1&voiceState=off"],
  "m49-voice-weak-light": [{ w: 1100, h: 2580, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=voice&weakPc=1&wakeDemo=1", "#voice-sec-stt > .disclosure-trigger::0|#voice-check button::0"],
  "m49-voice-weak-dark": [{ w: 1100, h: 2580, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=voice&weakPc=1&wakeDemo=1", "#voice-sec-stt > .disclosure-trigger::0|#voice-check button::0"],
  "t50-voice-help-ru-light": [{ w: 1100, h: 860, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=voice&scrollTo=%23voice-help-cards"],
  "t50-voice-help-ru-dark": [{ w: 1100, h: 860, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=voice&scrollTo=%23voice-help-cards"],
  "t50-voice-help-en-light": [{ w: 1100, h: 860, scale: 1 }, "scene=settings&theme=studio&lang=en&scheme=light&go=voice&scrollTo=%23voice-help-cards"],
  "t50-voice-help-en-dark": [{ w: 1100, h: 860, scale: 1 }, "scene=settings&theme=studio&lang=en&scheme=dark&go=voice&scrollTo=%23voice-help-cards"],
  "t51-voice-langs-light": [{ w: 1100, h: 760, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=voice&scrollTo=%23section-voice-mic"],
  "t51-voice-langs-dark": [{ w: 1100, h: 760, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=voice&scrollTo=%23section-voice-mic"],
  "t51-voice-unheard-light": [{ w: 1100, h: 760, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=voice&unheardDemo=1&scrollTo=%23section-voice-unheard"],
  "t51-voice-unheard-dark": [{ w: 1100, h: 760, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=voice&unheardDemo=1&scrollTo=%23section-voice-unheard"],
  "t48f-home-1280-light": [{ w: 1280, h: 860, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=home"],
  "t48f-home-1280-dark": [{ w: 1280, h: 860, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=home"],
  "t48f-home-1280-en-light": [{ w: 1280, h: 860, scale: 1 }, "scene=settings&theme=studio&lang=en&scheme=light&go=home"],
  "t48f-home-1280-en-dark": [{ w: 1280, h: 860, scale: 1 }, "scene=settings&theme=studio&lang=en&scheme=dark&go=home"],
  "t48f-home-900-light": [{ w: 900, h: 800, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=home"],
  "t48f-home-900-dark": [{ w: 900, h: 800, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=home"],
  // §11.4 Window styles (Graphite & Classic baselines for Home 1280, Island, Tray; Moon is the default above).
  ...Object.fromEntries(["graphite", "classic"].flatMap((st) => [
    [`s11-${st}-home-dark`, [{ w: 1280, h: 860, scale: 1 }, `scene=settings&theme=studio&lang=ru&scheme=dark&style=${st}&go=home`]],
    [`s11-${st}-home-light`, [{ w: 1280, h: 860, scale: 1 }, `scene=settings&theme=studio&lang=ru&scheme=light&style=${st}&go=home`]],
    [`s11-${st}-isl-listen-dark`, [{ w: 560, h: 240, scale: 2 }, `scene=island&mode=expanded&state=listening&solo=1&lang=ru&theme=dark&style=${st}`]],
    [`s11-${st}-isl-listen-light`, [{ w: 560, h: 240, scale: 2 }, `scene=island&mode=expanded&state=listening&solo=1&lang=ru&theme=light&style=${st}`]],
    [`s11-${st}-isl-reply-dark`, [{ w: 560, h: 240, scale: 2 }, `scene=island&mode=expanded&state=done&reply=1&lang=ru&theme=dark&style=${st}`]],
    [`s11-${st}-isl-reply-light`, [{ w: 560, h: 240, scale: 2 }, `scene=island&mode=expanded&state=done&reply=1&lang=ru&theme=light&style=${st}`]],
    [`s11-${st}-tray-dark`, [{ w: 344, h: 444, scale: 2 }, `scene=service&screen=tray&lang=ru&theme=dark&style=${st}`]],
    [`s11-${st}-tray-light`, [{ w: 344, h: 444, scale: 2 }, `scene=service&screen=tray&lang=ru&theme=light&style=${st}`]],
  ])),
  "s11-commands-ru-dark": [{ w: 1280, h: 860, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=commands"],
  "s11-commands-ru-light": [{ w: 1280, h: 860, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=commands"],
  "t63-show-island-dark": [{ w: 560, h: 240, scale: 2 }, "scene=island&mode=expanded&state=listening&solo=1&showRec=1&lang=ru&theme=dark"],
  "t63-show-island-light": [{ w: 560, h: 240, scale: 2 }, "scene=island&mode=expanded&state=listening&solo=1&showRec=1&lang=ru&theme=light"],
  "t63-show-card-dark": [{ w: 1100, h: 860, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=actions&showCard=1"],
  "t63-show-card-light": [{ w: 1100, h: 860, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=actions&showCard=1"],
  // §10.5 search highlight ("ярк"): not a baseline, for review only.
  "cmd-search-1280-dark": [{ w: 1280, h: 860, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=commands&typeIn=.commands-search-wrap%20input&type=%D1%8F%D1%80%D0%BA"],
  "cmd-search-1280-light": [{ w: 1280, h: 860, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=commands&typeIn=.commands-search-wrap%20input&type=%D1%8F%D1%80%D0%BA"],
  "t48f-about-light": [{ w: 1100, h: 760, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&go=about"],
  "t48f-about-dark": [{ w: 1100, h: 760, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=about"],
  "t48f-wizard-light": [{ w: 1100, h: 820, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=light&wizard=0"],
  "t48f-wizard-dark": [{ w: 1100, h: 820, scale: 1 }, "scene=settings&theme=studio&lang=ru&scheme=dark&wizard=0"],
  "t48f-mini-listen-dark": [{ w: 360, h: 430, scale: 1 }, "scene=service&screen=tray&lang=ru&theme=dark&faceState=listen&replyMode=listen&replyText=%D1%81%D0%B4%D0%B5%D0%BB%D0%B0%D0%B9+%D0%B3%D1%80%D0%BE%D0%BC%D1%87%D0%B5"],
  "t48f-mini-reply-dark": [{ w: 360, h: 430, scale: 1 }, "scene=service&screen=tray&lang=ru&theme=dark&faceState=speak&replyMode=reply&replyText=%D0%93%D1%80%D0%BE%D0%BC%D0%BA%D0%BE%D1%81%D1%82%D1%8C+75+%25.+%D0%95%D1%81%D0%BB%D0%B8+%D0%BD%D1%83%D0%B6%D0%BD%D0%BE+%D0%B5%D1%89%D1%91+%D0%B3%D1%80%D0%BE%D0%BC%D1%87%D0%B5+%E2%80%94+%D0%BF%D1%80%D0%BE%D1%81%D1%82%D0%BE+%D1%81%D0%BA%D0%B0%D0%B6%D0%B8"],
  "t48f-mini-reply-light": [{ w: 360, h: 430, scale: 1 }, "scene=service&screen=tray&lang=ru&theme=light&faceState=speak&replyMode=reply&replyText=%D0%93%D1%80%D0%BE%D0%BC%D0%BA%D0%BE%D1%81%D1%82%D1%8C+75+%25.+%D0%95%D1%81%D0%BB%D0%B8+%D0%BD%D1%83%D0%B6%D0%BD%D0%BE+%D0%B5%D1%89%D1%91+%D0%B3%D1%80%D0%BE%D0%BC%D1%87%D0%B5+%E2%80%94+%D0%BF%D1%80%D0%BE%D1%81%D1%82%D0%BE+%D1%81%D0%BA%D0%B0%D0%B6%D0%B8"],
  // T53.6: while a long answer is read the field shows the sentence that sounds.
  "t48f-mini-reading-dark": [{ w: 360, h: 430, scale: 1 }, "scene=service&screen=tray&lang=ru&theme=dark&faceState=speak&replyMode=reply&replyText=%D0%92%D1%80%D0%B5%D0%BC%D1%8F%20%D0%BF%D0%BE%D0%BB%D0%B5%D1%82%D0%B0%20%D0%B4%D0%BE%20%D0%9B%D1%83%D0%BD%D1%8B%20%D0%B7%D0%B0%D0%B2%D0%B8%D1%81%D0%B8%D1%82%20%D0%BE%D1%82%20%D1%82%D0%B8%D0%BF%D0%B0%20%D0%BC%D0%B8%D1%81%D1%81%D0%B8%D0%B8.%20%D0%9F%D1%80%D1%8F%D0%BC%D0%BE%D0%B9%20%D0%BF%D0%BE%D0%BB%D0%B5%D1%82%20%D0%B7%D0%B0%D0%BD%D0%B8%D0%BC%D0%B0%D0%B5%D1%82%20%D0%BE%D0%BA%D0%BE%D0%BB%D0%BE%20%D1%82%D1%80%D0%B5%D1%85%20%D0%B4%D0%BD%D0%B5%D0%B9.%20%D0%A1%D1%82%D0%B0%D0%BD%D1%86%D0%B8%D0%B8%20%D0%BB%D0%B5%D1%82%D1%8F%D1%82%20%D0%B4%D0%BE%D0%BB%D1%8C%D1%88%D0%B5%20%D0%B8%20%D1%82%D1%80%D0%B0%D1%82%D1%8F%D1%82%20%D0%BC%D0%B5%D0%BD%D1%8C%D1%88%D0%B5%20%D1%82%D0%BE%D0%BF%D0%BB%D0%B8%D0%B2%D0%B0.&replyPart=%D0%9F%D1%80%D1%8F%D0%BC%D0%BE%D0%B9%20%D0%BF%D0%BE%D0%BB%D0%B5%D1%82%20%D0%B7%D0%B0%D0%BD%D0%B8%D0%BC%D0%B0%D0%B5%D1%82%20%D0%BE%D0%BA%D0%BE%D0%BB%D0%BE%20%D1%82%D1%80%D0%B5%D1%85%20%D0%B4%D0%BD%D0%B5%D0%B9."],
  // T53.6: while a long answer is read the field shows the sentence that sounds.
  "t48f-mini-reading-light": [{ w: 360, h: 430, scale: 1 }, "scene=service&screen=tray&lang=ru&theme=light&faceState=speak&replyMode=reply&replyText=%D0%92%D1%80%D0%B5%D0%BC%D1%8F%20%D0%BF%D0%BE%D0%BB%D0%B5%D1%82%D0%B0%20%D0%B4%D0%BE%20%D0%9B%D1%83%D0%BD%D1%8B%20%D0%B7%D0%B0%D0%B2%D0%B8%D1%81%D0%B8%D1%82%20%D0%BE%D1%82%20%D1%82%D0%B8%D0%BF%D0%B0%20%D0%BC%D0%B8%D1%81%D1%81%D0%B8%D0%B8.%20%D0%9F%D1%80%D1%8F%D0%BC%D0%BE%D0%B9%20%D0%BF%D0%BE%D0%BB%D0%B5%D1%82%20%D0%B7%D0%B0%D0%BD%D0%B8%D0%BC%D0%B0%D0%B5%D1%82%20%D0%BE%D0%BA%D0%BE%D0%BB%D0%BE%20%D1%82%D1%80%D0%B5%D1%85%20%D0%B4%D0%BD%D0%B5%D0%B9.%20%D0%A1%D1%82%D0%B0%D0%BD%D1%86%D0%B8%D0%B8%20%D0%BB%D0%B5%D1%82%D1%8F%D1%82%20%D0%B4%D0%BE%D0%BB%D1%8C%D1%88%D0%B5%20%D0%B8%20%D1%82%D1%80%D0%B0%D1%82%D1%8F%D1%82%20%D0%BC%D0%B5%D0%BD%D1%8C%D1%88%D0%B5%20%D1%82%D0%BE%D0%BF%D0%BB%D0%B8%D0%B2%D0%B0.&replyPart=%D0%9F%D1%80%D1%8F%D0%BC%D0%BE%D0%B9%20%D0%BF%D0%BE%D0%BB%D0%B5%D1%82%20%D0%B7%D0%B0%D0%BD%D0%B8%D0%BC%D0%B0%D0%B5%D1%82%20%D0%BE%D0%BA%D0%BE%D0%BB%D0%BE%20%D1%82%D1%80%D0%B5%D1%85%20%D0%B4%D0%BD%D0%B5%D0%B9."],
  "t48f-mini-confirm-dark": [{ w: 360, h: 430, scale: 1 }, "scene=service&screen=tray&lang=ru&theme=dark&faceState=ask&replyMode=confirm&replyText=%D0%92%D1%8B%D0%BA%D0%BB%D1%8E%D1%87%D0%B8%D1%82%D1%8C+%D0%9F%D0%9A%3F"],
  "t48f-mini-confirm-light": [{ w: 360, h: 430, scale: 1 }, "scene=service&screen=tray&lang=ru&theme=light&faceState=ask&replyMode=confirm&replyText=%D0%92%D1%8B%D0%BA%D0%BB%D1%8E%D1%87%D0%B8%D1%82%D1%8C+%D0%9F%D0%9A%3F"],
  "t48f-mini-error-dark": [{ w: 360, h: 430, scale: 1 }, "scene=service&screen=tray&lang=ru&theme=dark&faceState=error&replyMode=error&replyText=%D0%9D%D0%B5+%D1%81%D0%BB%D1%8B%D1%88%D1%83+%D0%BC%D0%B8%D0%BA%D1%80%D0%BE%D1%84%D0%BE%D0%BD"],
  "t48f-mini-off-dark": [{ w: 360, h: 430, scale: 1 }, "scene=service&screen=tray&lang=ru&theme=dark&voiceEnabled=0&wakeEnabled=0&micMuted=1"],
  // Owner 2026-12-08: Windows scale 125 % and 150 % (not baselines: the baseline run draws at scale 1).
  ...Object.fromEntries([1.25, 1.5].flatMap((scale) => {
    const p = Math.round(scale * 100);
    return [
      [`dpr${p}-home-dark`, [{ w: 1100, h: 760, scale }, "scene=settings&theme=studio&lang=ru&scheme=dark&go=home"]],
      [`dpr${p}-island-listening-dark`, [{ w: 400, h: 320, scale }, "scene=island&mode=expanded&state=listening&solo=1&lang=ru&theme=dark&wall=1"]],
      [`dpr${p}-island-nospeech-dark`, [{ w: 600, h: 260, scale }, "scene=island&mode=expanded&state=error&noSpeech=1&lang=ru&theme=dark&wall=1"]],
      [`dpr${p}-island-nospeech-light`, [{ w: 600, h: 260, scale }, "scene=island&mode=expanded&state=error&noSpeech=1&lang=ru&theme=light&wall=1"]],
      [`dpr${p}-mini-dark`, [{ w: 360, h: 430, scale }, "scene=service&screen=tray&lang=ru&theme=dark&faceState=listen&replyMode=listen"]],
    ];
  })),
  // The site (aisana-site, public/aisana/phone-voice-ru*.png): not baselines.
  "site-phone-listening-ru": [PHONE, "scene=phone&state=listening&lang=ru"],
  "site-phone-listening-ru-light": [PHONE, "scene=phone&state=listening&theme=light&lang=ru"],
  "phone-idle": [PHONE, "scene=phone&state=idle"],
  "phone-listening": [PHONE, "scene=phone&state=listening"],
  "phone-listening-light": [PHONE, "scene=phone&state=listening&theme=light"],
  "phone-listening-ru": [PHONE, "scene=phone&state=listening&lang=ru"],
  "phone-listening-ru-light": [PHONE, "scene=phone&state=listening&theme=light&lang=ru"],
  "phone-listening-portrait": [PORTRAIT, "scene=phone&state=listening"],
  "phone-listening-portrait-light": [PORTRAIT, "scene=phone&state=listening&theme=light"],
  "phone-listening-portrait-ru": [PORTRAIT, "scene=phone&state=listening&lang=ru"],
  "phone-listening-portrait-ru-light": [PORTRAIT, "scene=phone&state=listening&theme=light&lang=ru"],
  // The ring and its caption at the other sizes (not baselines: every phone shot fails if the two cross).
  ...Object.fromEntries([[360, 360], [360, 640], [640, 360], [360, 1280], [1280, 360], [1280, 720], [1280, 1280]].flatMap(([w, h]) => [
    [`fit-listening-${w}x${h}`, [{ w, h, scale: 1 }, "scene=phone&state=listening&lang=ru"]],
    [`fit-reply-${w}x${h}`, [{ w, h, scale: 1 }, "scene=phone&state=done&lang=ru&heard=turn+the+volume+up&reply=Done"]],
    [`fit-confirm-${w}x${h}`, [{ w, h, scale: 1 }, "scene=phone&state=confirm&lang=ru&heard=lock+my+pc"]],
  ])),
  "phone-done": [PHONE, "scene=phone&state=done&heard=turn+the+volume+up&reply=Done"],
  "phone-confirm": [PHONE, "scene=phone&state=confirm&heard=lock+my+pc"],
};
const only = process.env.ONLY?.split(",");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// The screens kept as baselines: the settings pages and the island in both schemes, the phone, its themes and the M31 screens.
const BASELINE = /^(a2-|m31-|m32-|m33-|m49-|s11-|t44b-|t47b-|t48b-|t48f-|t48r-|t48w-|t50-|t51-|t63-|editor-|theme-|phone-)/;

// Two runs must give the same picture: a fixed clock and random numbers, and animation frames that stop
// after a second and a half of virtual time.
const FREEZE = `(() => {
  const at = Date.UTC(2026, 0, 15, 10, 30, 0);
  const RealDate = Date;
  window.Date = class extends RealDate {
    constructor(...a) { super(...(a.length ? a : [at])); }
    static now() { return at; }
  };
  // One value, not a sequence: a page React renders twice before showing must pick the same order as one rendered once.
  Math.random = () => 0.5;
  let now = 0, frames = 0, queue = [];
  performance.now = () => now;
  const raf = window.requestAnimationFrame.bind(window);
  let next = 0;
  // Frames wait until the script says the page is loaded (__frames): a ring that is already on screen must not spend
  // the 90 frames (and take random numbers) while a lazy page is still loading.
  let held = true;
  const tick = () => { const run = queue; queue = []; frames++; now += 1000 / 60; for (const [, f] of run) f(now); };
  window.__frames = () => {
    if (held) { held = false; if (queue.length) raf(tick); }
    return frames >= 90 || !queue.length;
  };
  window.requestAnimationFrame = (cb) => {
    if (frames >= 90) return 0;
    const id = ++next;
    queue.push([id, cb]);
    if (!held && queue.length === 1) raf(tick);
    return id;
  };
  window.cancelAnimationFrame = (id) => { queue = queue.filter(([i]) => i !== id); };
  // A state shown after some seconds (the "no link" badge, ConnBadge) must not depend on how fast the machine is:
  // a long timer never fires, the picture is always the state before it.
  const later = window.setTimeout.bind(window);
  window.setTimeout = (fn, ms, ...args) => (ms >= 2500 ? 0 : later(fn, ms, ...args));
})();`;
// True once every wallpaper is drawn and its picture decoded, also in the phone previews, which are iframes: until
// then the preview shows the plain picture of the whole window (T78.18).
const WALLPAPERS_DRAWN = `(async () => {
  // A preview draws its deck only after its style sheets have loaded.
  if ([...document.querySelectorAll("iframe")].some((f) => f.contentDocument && !f.contentDocument.body?.childElementCount)) return false;
  const pages = [document, ...[...document.querySelectorAll("iframe")].map((f) => f.contentDocument).filter(Boolean)];
  const walls = pages.flatMap((d) => [...d.querySelectorAll(".wallpaper")]);
  if (walls.some((w) => w.dataset.status === "pending")) return false;
  await Promise.all(walls.map((w) => {
    const url = /url\\("(.*)"\\)/.exec(w.style.backgroundImage)?.[1];
    if (!url) return null;
    const picture = new Image();
    picture.src = url;
    return picture.decode().catch(() => null);
  }));
  return true;
})()`;
const SETTLE = `(() => {
  const style = document.createElement("style");
  style.textContent = "*{caret-color:transparent!important}";
  document.head.append(style);
  for (const a of document.getAnimations()) {
    if (a.effect?.getComputedTiming().iterations === Infinity) { a.pause(); a.currentTime = 0; }
    else a.finish();
  }
})()`;

// Chrome now and then does not come up on a busy machine: one more try with a fresh profile.
async function shoot(name, spec) {
  try {
    return await shootOnce(name, spec);
  } catch (e) {
    if (!e.message.includes("CDP target did not appear")) throw e;
    return shootOnce(name, spec);
  }
}

async function shootOnce(name, [size, query, click]) {
  const profile = mkdtempSync(join(tmpdir(), "aisana-voiceshots-"));
  const flags = stable ? ["--hide-scrollbars", "--force-color-profile=srgb", "--disable-gpu", "--disable-lcd-antialiasing", "--font-render-hinting=none"] : [];
  // Port 0: Chrome picks a free one and writes it into its profile, so parallel jobs cannot collide.
  const chrome = spawn(CHROME, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--lang=en-US", `--window-size=${size.w},${size.h}`, ...flags, "about:blank"], { stdio: "ignore" });
  const exited = new Promise((r) => chrome.once("exit", r));
  try {
    let target;
    for (let i = 0; i < 150 && !target; i++) {
      try {
        const port = readFileSync(join(profile, "DevToolsActivePort"), "utf8").split("\n")[0];
        target = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page");
      } catch {
        /* starting */
      }
      if (!target) await sleep(200);
    }
    if (!target) throw new Error(`${name}: Chrome CDP target did not appear`);
    const ws = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise((r) => ws.addEventListener("open", r, { once: true }));
    let id = 0;
    const waiting = new Map();
    const pending = new Set();
    const reqUrls = new Map();
    const pageErrors = [];
    const iconErrors = [];
    const isIconUrl = (u) => typeof u === "string" && /\/(?:icons|phosphor)\/[^?#]+\.svg(?:[?#]|$)/.test(u);
    let heard = Date.now();
    ws.addEventListener("message", (ev) => {
      const m = JSON.parse(String(ev.data));
      if (m.method?.startsWith("Network.")) {
        if (m.method === "Network.requestWillBeSent") {
          pending.add(m.params.requestId);
          reqUrls.set(m.params.requestId, m.params.request?.url ?? "");
        } else if (m.method === "Network.responseReceived") {
          const url = m.params.response?.url ?? reqUrls.get(m.params.requestId) ?? "";
          const status = m.params.response?.status ?? 0;
          if (isIconUrl(url) && status >= 400) iconErrors.push(`${url} (${status})`);
        } else if (m.method === "Network.loadingFinished") {
          pending.delete(m.params.requestId);
        } else if (m.method === "Network.loadingFailed") {
          const url = reqUrls.get(m.params.requestId) ?? "";
          if (isIconUrl(url)) iconErrors.push(`${url} (failed: ${m.params.errorText ?? "network"})`);
          pending.delete(m.params.requestId);
        } else return;
        heard = Date.now();
      } else if (m.id && waiting.has(m.id)) waiting.get(m.id)(m);
      else if (m.method === "Runtime.consoleAPICalled" && process.env.DEBUG_SHOTS) console.log("console:", m.params.args.map((a) => a.value ?? a.description).join(" "));
      else if (m.method === "Runtime.exceptionThrown") {
        const desc = m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text;
        pageErrors.push(desc);
        console.error("page error:", desc);
      }
    });
    const send = (method, params = {}) => new Promise((resolve, reject) => {
      const mid = ++id;
      waiting.set(mid, (m) => (m.error ? reject(new Error(`${method}: ${m.error.message}`)) : resolve(m.result)));
      ws.send(JSON.stringify({ id: mid, method, params }));
    });
    // Lazy pages, theme styles, icons and fonts arrive after the first paint: wait until nothing is loading.
    // The date of the page is frozen, this one is the real clock of the script.
    const loaded = async () => {
      for (let i = 0; i < 200 && (pending.size > 0 || Date.now() - heard < 500); i++) await sleep(50);
      await send("Runtime.evaluate", { expression: "document.fonts.ready.then(() => true)", awaitPromise: true });
    };
    await send("Page.enable");
    await send("Runtime.enable");
    await send("Network.enable");
    // Baselines are kept at 1x: smaller files in git, the same layout.
    await send("Emulation.setDeviceMetricsOverride", { width: size.w, height: size.h, deviceScaleFactor: stable ? 1 : size.scale, mobile: false });
    if (stable) {
      await send("Emulation.setTimezoneOverride", { timezoneId: "UTC" });
      await send("Page.addScriptToEvaluateOnNewDocument", { source: FREEZE });
    }
    await send("Page.navigate", { url: `${base}?${query}` });
    let drawn = false;
    for (let w = 0; w < 300 && !drawn; w++) {
      if (pageErrors.length > 0 && w >= 20) break;
      const r = await send("Runtime.evaluate", { expression: "document.getElementById('root')?.childElementCount ?? 0", returnByValue: true }).catch(() => null);
      drawn = (r?.result?.value ?? 0) > 0;
      if (!drawn) await sleep(100);
    }
    // A blank page must never become a baseline.
    if (!drawn) {
      const detail = pageErrors.length ? ` (errors: ${pageErrors.join("; ")})` : ` (pending: ${pending.size})`;
      throw new Error(`the page stayed empty for 30 s${detail}`);
    }
    await sleep(query.includes("theme=glass") ? 2200 : 1500);
    if (stable) {
      await loaded();
      let done = false;
      for (let i = 0; i < 200 && !done; i++) {
        done = (await send("Runtime.evaluate", { expression: "window.__frames()", returnByValue: true })).result.value;
        if (!done) await sleep(50);
      }
    }
    const scheme = new URLSearchParams(query).get("scheme");
    if (scheme) {
      await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: scheme }] });
      await sleep(300);
    }
    const typed = new URLSearchParams(query).get("type");
    if (typed) {
      // Type into the sidebar search (or the field named by typeIn): the results list opens under the field.
      const typeIn = new URLSearchParams(query).get("typeIn") ?? ".sidebar-search-box input";
      await send("Runtime.evaluate", { expression: `document.querySelector(${JSON.stringify(typeIn)})?.focus()` });
      await send("Input.insertText", { text: typed });
      await sleep(500);
    }
    if (click) {
      for (const step of click.split("|")) {
        const r = await send("Runtime.evaluate", { expression: `(() => { const [sel, txt] = ${JSON.stringify(step)}.split("::"); const e = [...document.querySelectorAll(sel)][Number(txt) || 0]; if (!e) return null; const b = e.getBoundingClientRect(); return JSON.stringify([b.x + b.width / 2, b.y + b.height / 2]); })()`, returnByValue: true });
        if (!r.result.value) throw new Error(`${name}: nothing matches ${step}`);
        const [x, y] = JSON.parse(r.result.value);
        await send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
        await send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "left", clickCount: 1 });
        await send("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button: "left", clickCount: 1 });
        await sleep(500);
      }
    }
    const scrollSel = new URLSearchParams(query).get("scrollTo");
    if (scrollSel) {
      await send("Runtime.evaluate", {
        expression: `(() => { const e = document.querySelector(${JSON.stringify(scrollSel)}); if (e) e.scrollIntoView({ block: "start" }); return !!e; })()`,
        returnByValue: true,
      });
      await sleep(300);
    }
    const focusSel = new URLSearchParams(query).get("focus");
    if (focusSel) {
      // Send Tab first so Chromium enters keyboard modality and renders :focus-visible rings.
      await send("Input.dispatchKeyEvent", { type: "keyDown", key: "Tab", code: "Tab", windowsVirtualKeyCode: 9 });
      await send("Input.dispatchKeyEvent", { type: "keyUp", key: "Tab", code: "Tab", windowsVirtualKeyCode: 9 });
      await send("Runtime.evaluate", {
        expression: `(() => { const e = document.querySelector(${JSON.stringify(focusSel)}); if (e) { e.scrollIntoView({ block: "center" }); e.focus({ focusVisible: true }); } return !!e; })()`,
        returnByValue: true,
      });
      await sleep(300);
    }
    const params = { format: "png" };
    if (query.includes("pad=1")) {
      // Crop to the pill with a 40 px margin on every side (T22.1).
      const r = await send("Runtime.evaluate", { expression: "(() => { const b = document.querySelector('.voice-pill-container').getBoundingClientRect(); return JSON.stringify([b.x, b.y, b.width, b.height]); })()", returnByValue: true });
      const [x, y, w, h] = JSON.parse(r.result.value);
      params.clip = { x: Math.floor(x) - 40, y: Math.floor(y) - 40, width: Math.ceil(w) + 80, height: Math.ceil(h) + 80, scale: 1 };
    }
    if (stable) {
      await loaded();
      // GlassLayer creates its blurred canvas asynchronously via canvas.toBlob(), which is invisible to Network.* and rAF.
      for (let i = 0; i < 200; i++) {
        const ready = (await send("Runtime.evaluate", { expression: WALLPAPERS_DRAWN, awaitPromise: true, returnByValue: true })).result?.value;
        if (ready) break;
        await sleep(50);
      }
      await send("Runtime.evaluate", { expression: SETTLE });
      await sleep(400);
    }
    if (iconErrors.length > 0) {
      throw new Error(`${name}: icon failed to load: ${[...new Set(iconErrors)].join(", ")}`);
    }
    if (query.includes("scene=phone")) {
      // DESIGN.md 9: the ring (it is drawn inside its canvas) and the texts and buttons never cross.
      const r = await send("Runtime.evaluate", { expression: `(() => { const c = document.querySelector('.voice-screen .ring-face-canvas'); if (!c) return null; const a = c.getBoundingClientRect(); return [".ring-face-caption", ".voice-screen-heard", ".voice-screen-actions"].filter((s) => { const e = document.querySelector('.voice-screen ' + s); if (!e) return false; const b = e.getBoundingClientRect(); return b.top < a.bottom - 0.5 && b.bottom > a.top + 0.5; }).join(" ") + (a.height < 80 ? " canvas " + Math.round(a.height) + " px" : ""); })()`, returnByValue: true });
      if (r.result.value) throw new Error(`${name}: the ring is crossed by ${r.result.value}`);
    }
    const shot = await send("Page.captureScreenshot", params);
    ws.close();
    const png = Buffer.from(shot.data, "base64");
    if (compare) return png;
    mkdirSync(outDir, { recursive: true });
    const file = join(outDir, `${name}.png`);
    writeFileSync(file, png);
    return file;
  } finally {
    chrome.kill();
    await Promise.race([exited, sleep(3000)]);
    profiles.push(profile);
  }
}

// Chrome's helper processes hold their files for a moment after the exit, so the profiles are removed at the end.
const profiles = [];
function removeProfiles() {
  let left = 0;
  for (const profile of profiles) {
    try {
      rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
    } catch {
      left++;
    }
  }
  if (left) console.warn(`${left} temporary Chrome profiles left in ${tmpdir()}`);
}

async function checkOne(name, spec) {
  const baseline = join(baselineDir, `${name}.png`);
  if (!existsSync(baseline)) return `${name}: no baseline (node tools/voice-shots.mjs --update-baseline)`;
  const png = await shoot(name, spec);
  const result = comparePixels(decodePng(readFileSync(baseline)), decodePng(png));
  if (result.ratio <= THRESHOLD) return null;
  mkdirSync(outDir, { recursive: true });
  writeFileSync(join(outDir, `${name}.png`), png);
  if (result.diff) writeFileSync(join(outDir, `${name}.diff.png`), encodePng(result.diff));
  return `${name}: ${result.size ? "size changed" : `${(result.ratio * 100).toFixed(2)} % of the pixels differ`}`;
}

async function runStable() {
  const names = Object.keys(SHOTS).filter((n) => BASELINE.test(n) && (!only || only.includes(n)));
  if (!names.length) throw new Error("no baseline screen matches ONLY");
  const failures = [];
  const queue = [...names];
  await Promise.all(
    Array.from({ length: Number(process.env.SHOT_JOBS) || 4 }, async () => {
      for (let name = queue.shift(); name; name = queue.shift()) {
        try {
          if (compare) {
            let failure;
            try {
              failure = await checkOne(name, SHOTS[name]);
            } catch (firstErr) {
              // Retry once ONLY on a transient cold-start blank page with no JS errors (never retry diffs or real errors).
              if (/the page stayed empty.*\(pending:/.test(firstErr.message)) {
                console.warn(`${name}: retrying once after transient empty-page stall`);
                failure = await checkOne(name, SHOTS[name]);
              } else throw firstErr;
            }
            if (failure) failures.push(failure);
          } else await shoot(name, SHOTS[name]);
        } catch (e) {
          failures.push(`${name}: ${e.message}`);
        }
      }
    }),
  );
  if (!only) {
    // A baseline without a screen is reported, never deleted here: it leaves the repository with git rm.
    for (const file of existsSync(baselineDir) ? readdirSync(baselineDir) : []) {
      const name = file.replace(/\.png$/, "");
      if (file.endsWith(".png") && !names.includes(name)) failures.push(`${name}: baseline without a screen (git rm tools/visual-baseline/${file})`);
    }
  }
  for (const f of failures.sort()) console.log(f);
  console.log(`${compare ? "compared" : "wrote"} ${names.length} screens, ${failures.length} failed`);
  return failures.length ? 1 : 0;
}

try {
  if (process.env.BENCH_ORB) {
    const profile = mkdtempSync(join(tmpdir(), "aisana-orbbench-"));
    const port = 9390 + Math.floor(Math.random() * 200);
    const chrome = spawn(CHROME, ["--headless=new", `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, "--window-size=400,400", "about:blank"], { stdio: "ignore" });
    try {
      let target;
      for (let i = 0; i < 80 && !target; i++) {
        try { target = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page"); } catch {}
        if (!target) await sleep(200);
      }
      const ws = new WebSocket(target.webSocketDebuggerUrl);
      await new Promise((r) => ws.addEventListener("open", r, { once: true }));
      let id = 0;
      const waiting = new Map();
      ws.addEventListener("message", (ev) => { const m = JSON.parse(String(ev.data)); if (m.id && waiting.has(m.id)) waiting.get(m.id)(m); });
      const send = (method, params = {}) => new Promise((resolve, reject) => {
        const mid = ++id;
        waiting.set(mid, (m) => (m.error ? reject(new Error(`${method}: ${m.error.message}`)) : resolve(m.result)));
        ws.send(JSON.stringify({ id: mid, method, params }));
      });
      await send("Page.enable");
      await send("Performance.enable");
      await send("Emulation.setDeviceMetricsOverride", { width: 400, height: 400, deviceScaleFactor: 1, mobile: false });
      const benchCases = [
        ["size=120 state=listening", "scene=orb-bench&state=listening&size=120"],
        ["size=32 state=speaking fps=20 points=140 amp=0.6", "scene=orb-bench&state=speaking&size=32&fps=20&points=140&amp=0.6&level=0.75"],
      ];
      for (const [label, qStr] of benchCases) {
        await send("Page.navigate", { url: `${base}?${qStr}` });
        await sleep(1500);
        const m1 = await send("Performance.getMetrics");
        const t1 = performance.now();
        await sleep(4000);
        const m2 = await send("Performance.getMetrics");
        const t2 = performance.now();
        const metric = (res, k) => res.metrics.find((x) => x.name === k)?.value ?? 0;
        const taskMs = (metric(m2, "TaskDuration") - metric(m1, "TaskDuration")) * 1000;
        const scriptMs = (metric(m2, "ScriptDuration") - metric(m1, "ScriptDuration")) * 1000;
        const wallMs = t2 - t1;
        console.log(`ORB_BENCH ${label} wallMs=${wallMs.toFixed(1)} taskMs=${taskMs.toFixed(1)} scriptMs=${scriptMs.toFixed(1)} cpuPct=${((taskMs / wallMs) * 100).toFixed(2)}%`);
      }
      ws.close();
    } finally {
      chrome.kill();
    }
  }
  if (stable) process.exitCode = await runStable();
  else {
    for (const [name, spec] of Object.entries(SHOTS)) {
      if (only && !only.includes(name)) continue;
      console.log(await shoot(name, spec));
    }
  }
} finally {
  server.close();
  removeProfiles();
}
process.exit(process.exitCode ?? 0);
