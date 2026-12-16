// The recording page in a real headless Chrome with a fake microphone: Space, two seconds, Space -> a wav that is not silence.
// Also the "Record" button, and the message when the microphone is refused. Skipped where Chrome or Edge is not installed.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const CHROME = [
  process.env.CHROME_PATH,
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
].find((p) => p && existsSync(p));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// Every process this file starts. A child that outlives a failed test keeps `node --test` waiting forever (T67.1b),
// so they are killed after the tests, on exit, and when the whole file takes longer than a minute.
const children = new Set();
function track(child) {
  children.add(child);
  child.once("exit", () => children.delete(child));
  return child;
}
function killAll() {
  for (const child of children) child.kill();
}
const fileTimer = setTimeout(() => {
  console.error("page.test.mjs: not done in 60 s, stopping Chrome and the server");
  killAll();
  process.exit(1);
}, 60_000);
fileTimer.unref();
process.once("exit", killAll);
after(() => {
  clearTimeout(fileTimer);
  killAll();
});

async function until(what, check, ms = 15_000) {
  for (const end = Date.now() + ms; Date.now() < end; await sleep(100)) {
    const value = await check();
    if (value) return value;
  }
  throw new Error(`timeout: ${what}`);
}

/** The server and a headless Chrome on its page, with their own data folders. */
async function open(flags) {
  const work = mkdtempSync(join(tmpdir(), "aisana-rec-"));
  const server = track(spawn(process.execPath, [join(here, "record.mjs"), "ru", "--no-open"], { env: { ...process.env, LOCALAPPDATA: work } }));
  let printed = "";
  server.stdout.on("data", (c) => (printed += c));
  const link = await until("server link", () => printed.match(/http:\/\/127\.0\.0\.1:\S+/)?.[0]);
  const profile = join(work, "profile");
  const chrome = spawn(CHROME, ["--headless=new", "--disable-gpu", "--no-first-run", "--remote-debugging-port=0", `--user-data-dir=${profile}`, ...flags, "about:blank"], { stdio: "ignore" });
  track(chrome);
  const port = await until("debug port", () => {
    try { return readFileSync(join(profile, "DevToolsActivePort"), "utf8").split("\n")[0]; } catch { return null; }
  });
  const target = await until("page target", async () => (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((t) => t.type === "page"));
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((res, rej) => { socket.onopen = res; socket.onerror = rej; });
  let id = 0;
  const waiting = new Map();
  socket.onmessage = (e) => { const m = JSON.parse(e.data); waiting.get(m.id)?.(m); waiting.delete(m.id); };
  const send = (method, params = {}) => new Promise((res) => { waiting.set(++id, res); socket.send(JSON.stringify({ id, method, params })); });
  const js = async (expression) => (await send("Runtime.evaluate", { expression, returnByValue: true })).result?.result?.value;
  await send("Page.navigate", { url: link });
  await until("page script", () => js("document.getElementById('phrase')?.textContent"));
  return {
    js,
    wav: (n) => join(work, "Aisana", "voice-eval", "owner", "ru", `${n}.wav`),
    state: () => js("document.getElementById('state').textContent"),
    async key(code, key, vk) {
      for (const type of ["keyDown", "keyUp"]) await send("Input.dispatchKeyEvent", { type, code, key, windowsVirtualKeyCode: vk, ...(type === "keyDown" && key === " " ? { text: " " } : {}) });
    },
    async click(elementId) {
      const [x, y] = await js(`(() => { const r = document.getElementById('${elementId}').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
      for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
    },
    async close() {
      socket.close();
      const gone = Promise.all([server, chrome].map((p) => new Promise((r) => (p.exitCode === null ? p.once("exit", r) : r()))));
      server.kill(); chrome.kill();
      await Promise.race([gone, sleep(5_000)]);
      try { rmSync(work, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 }); } catch { /* Chrome may hold a file a moment longer */ }
    },
  };
}

/** Length in seconds and the loudest sample (0..1) of a 16 kHz mono 16-bit wav. */
function measure(file) {
  const buf = readFileSync(file);
  let peak = 0;
  for (let at = 44; at + 1 < buf.length; at += 2) peak = Math.max(peak, Math.abs(buf.readInt16LE(at)));
  return { seconds: (buf.length - 44) / 32000, peak: peak / 32767 };
}

const skip = CHROME ? false : "Chrome or Edge not found";

test("Space records and saves a wav with sound; the Record button does the same; Enter goes on", { skip, timeout: 60_000 }, async () => {
  let page;
  try {
    page = await open(["--use-fake-ui-for-media-stream", "--use-fake-device-for-media-stream"]);
    await until("ready", async () => (await page.state()).startsWith("Нажмите пробел"));
    await page.key("Space", " ", 32);
    await until("recording", async () => (await page.state()).startsWith("Идёт запись"));
    await sleep(2000);
    await page.key("Space", " ", 32);
    await until("saved", async () => (await page.state()).startsWith("Сохранено: 01.wav"));
    const first = measure(page.wav("01"));
    assert.ok(first.seconds > 1, `length ${first.seconds} s`);
    assert.ok(first.peak > 0.05, `peak ${first.peak}`);

    await page.key("Enter", "Enter", 13);
    assert.match(await page.js("document.getElementById('count').textContent"), /2 \/ 20/);
    await page.click("record");
    await until("recording by button", async () => (await page.state()).startsWith("Идёт запись"));
    await sleep(1500);
    await page.click("record");
    await until("saved by button", async () => (await page.state()).startsWith("Сохранено: 02.wav"));
    assert.ok(measure(page.wav("02")).seconds > 1);
    await page.click("next");
    assert.match(await page.js("document.getElementById('count').textContent"), /3 \/ 20.*записано 2/);
  } finally {
    if (page) await page.close();
    killAll();
  }
});

test("a refused microphone is said on the page", { skip, timeout: 60_000 }, async () => {
  let page;
  try {
    page = await open(["--deny-permission-prompts", "--use-fake-device-for-media-stream"]);
    await until("refusal", async () => (await page.state()).startsWith("Нет доступа к микрофону"));
  } finally {
    if (page) await page.close();
    killAll();
  }
});
