// A run of a test copy (T37.5, T38.4): the island with a (fake) song, a connected phone, a voice request every few
// minutes (from the phone and "from the PC" in turn), the wake word on, the browser process of WebView2 killed once.
// It presses no keys: the request of the PC goes through the test hook of the copy (the file `test-press`).
//
//   node tools/soak-copy.mjs <minutes 10..30> --profile <folder> --wav <16 kHz mono wav> [--every 5] [--port 19280]
//
// The profile holds everything of the copy: `config\`, `AppData\Local\Aisana\ai\` (the voice files) and `token.txt` with
// the token of a paired phone (`node tools/ws-smoke.mjs pair 127.0.0.1:<port> <code>`). The log is `<profile>\soak.log`.
// Only processes of the built exe (`target\release\aisana-agent.exe`) and their children are measured and stopped.
import { spawn, spawnSync } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const option = (name, fallback) => {
  const at = args.indexOf(name);
  return at >= 0 ? args[at + 1] : fallback;
};
const minutes = Number(args[0]);
const profile = option("--profile");
const wav = option("--wav");
const every = Number(option("--every", "5"));
const port = option("--port", "19280");
// Runs are short (the owner's decision): 10 to 30 minutes, 1 minute for trying the script out.
if (!(minutes >= 1 && minutes <= 30) || !profile || !wav || !(every >= 1)) {
  console.error("usage: node tools/soak-copy.mjs <minutes 1..30> --profile <folder> --wav <file> [--every 5] [--port 19280]");
  process.exit(2);
}
const exe = join(repo, "target", "release", "aisana-agent.exe");
const config = join(resolve(profile), "config");
const out = join(resolve(profile), "soak.log");
const token = readFileSync(join(resolve(profile), "token.txt"), "utf8").replace(/^﻿/, "").trim();
mkdirSync(config, { recursive: true });
writeFileSync(out, "");
const log = (line) => {
  appendFileSync(out, `${new Date().toISOString().slice(11, 19)} ${line}\n`);
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const healthy = async () => {
  try {
    return (await fetch(`http://127.0.0.1:${port}/api/health`, { signal: AbortSignal.timeout(1000) })).ok;
  } catch {
    return false;
  }
};
if (await healthy()) {
  console.error(`something answers on port ${port} already: not touching it`);
  process.exit(2);
}

// A hotkey nobody presses, and the wake word on.
writeFileSync(join(config, "voice.json"), JSON.stringify({ version: 1, model: null, hotkey: ["ctrl", "alt", "shift", "f11"], keepLoaded: false, unloadAfterMin: 10, speak: false, phoneButton: true }));
writeFileSync(join(config, "wake.json"), JSON.stringify({ enabled: true, sensitivity: "medium" }));

const root = resolve(profile);
const env = {
  ...process.env,
  USERPROFILE: root,
  LOCALAPPDATA: join(root, "AppData", "Local"),
  APPDATA: join(root, "AppData", "Roaming"),
  AISANA_CONFIG_DIR: config,
  // T43.F: the copy listens on the loopback only.
  AISANA_BIND: "127.0.0.1",
  WEBVIEW2_USER_DATA_FOLDER: join(root, "webview2"),
  AISANA_FAKE_MUSIC: "compact",
  AISANA_VOICE_WAV: resolve(wav),
  AISANA_TEST_PRESS: "1",
};
const logs = () => ["aisana.log", "voice.log"].map((f) => (existsSync(join(config, "logs", f)) ? readFileSync(join(config, "logs", f), "utf8") : ""));
const from = logs().map((t) => t.length);
const fresh = () => logs().map((t, i) => t.slice(from[i]));

const ps = (script) => spawnSync("powershell", ["-NoProfile", "-Command", script], { encoding: "utf8" }).stdout.trim();
/** The process tree of the test agent (only copies of the built exe, never an installed Aisana). */
function tree() {
  const script = `$all = Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,Name,ExecutablePath,PrivatePageCount,CommandLine
$roots = @($all | Where-Object { $_.ExecutablePath -eq '${exe}' })
$ids = New-Object System.Collections.Generic.HashSet[int]
foreach ($r in $roots) { [void]$ids.Add([int]$r.ProcessId) }
do { $n = $ids.Count; foreach ($p in $all) { if ($ids.Contains([int]$p.ParentProcessId)) { [void]$ids.Add([int]$p.ProcessId) } } } while ($ids.Count -gt $n)
$all | Where-Object { $ids.Contains([int]$_.ProcessId) } | ForEach-Object { "$($_.ProcessId);$($_.ParentProcessId);$($_.Name);$([math]::Round($_.PrivatePageCount/1MB));$(if($_.CommandLine -match '--type=([a-z-]+)'){$Matches[1]}elseif($_.CommandLine -match '--(wake|tts)-worker'){$Matches[1]})" }`;
  return ps(script)
    .split(/\r?\n/)
    .filter(Boolean)
    .map((l) => {
      const [pid, parent, name, mb, type] = l.split(";");
      return { pid: Number(pid), parent: Number(parent), name, mb: Number(mb), type };
    });
}
const memory = (list) => {
  const by = {};
  for (const p of list) {
    const key = p.name.startsWith("msedgewebview2") ? "webview" : p.name.startsWith("aisana") ? (p.type === "wake" ? "wake" : "agent") : p.name.replace(".exe", "");
    by[key] = (by[key] ?? 0) + p.mb;
  }
  by.total = list.reduce((s, p) => s + p.mb, 0);
  return by;
};
const mainAgent = (list) => list.find((p) => p.name.startsWith("aisana") && p.type !== "wake" && !list.some((q) => q.pid === p.parent));
const run = (command, timeout) =>
  new Promise((done) => {
    const c = spawn(process.execPath, command, { stdio: ["ignore", "pipe", "pipe"] });
    let text = "";
    c.stdout.on("data", (d) => (text += d));
    c.stderr.on("data", (d) => (text += d));
    const timer = setTimeout(() => c.kill(), timeout);
    c.on("exit", (status) => {
      clearTimeout(timer);
      done({ status, text });
    });
  });

const child = spawn(exe, ["--minimized"], { env, detached: true, stdio: "ignore" });
child.unref();
log(`started pid ${child.pid}`);
for (let i = 0; i < 100 && !(await healthy()); i++) await sleep(200);
let phone = null;
const connect = () => {
  phone = spawn(process.execPath, [join(repo, "tools", "ws-smoke.mjs"), "watch", `127.0.0.1:${port}`, token, String(minutes * 60 + 600)], { stdio: "ignore" });
};
connect();

const began = Date.now();
const elapsed = () => (Date.now() - began) / 60000;
let request = 0;
let nextRequest = Math.min(1, every);
let nextSample = 0;
let killed = false;
let gone = false;
let ok = 0;
let failed = 0;
while (elapsed() < minutes && !gone) {
  if (elapsed() >= nextRequest) {
    nextRequest += every;
    request++;
    const at = Date.now();
    if (request % 2 === 1) {
      const r = await run([join(repo, "tools", "ws-smoke.mjs"), "voice", `127.0.0.1:${port}`, token, resolve(wav)], 180000);
      const good = r.status === 0;
      good ? ok++ : failed++;
      log(`request ${request} phone ${good ? "done" : "FAILED"} ${((Date.now() - at) / 1000).toFixed(1)} s${good ? "" : ` ${r.text.slice(-300)}`}`);
    } else {
      const mark = fresh()[1].length;
      writeFileSync(join(config, "test-press"), "");
      let result = null;
      while (result === null && Date.now() - at < 180000) {
        await sleep(500);
        const added = fresh()[1].slice(mark);
        if (/-> Done/.test(added)) result = "done";
        else if (/-> Failed/.test(added)) result = "FAILED";
      }
      result === "done" ? ok++ : failed++;
      log(`request ${request} pc ${result ?? "FAILED (no end in the log)"} ${((Date.now() - at) / 1000).toFixed(1)} s`);
    }
  }
  if (!killed && elapsed() >= minutes / 2) {
    killed = true;
    const list = tree();
    const agent = mainAgent(list);
    const browser = list.find((p) => p.name.startsWith("msedgewebview2") && p.parent === agent?.pid);
    if (!browser) log("webview kill: no browser process found");
    else {
      const at = Date.now();
      ps(`Stop-Process -Id ${browser.pid} -Force -Confirm:$false`);
      let back = null;
      let next = null;
      while (back === null && Date.now() - at < 60000) {
        await sleep(300);
        const now = tree();
        next = now.find((p) => p.name.startsWith("aisana") && p.type !== "wake" && p.pid !== agent.pid && !now.some((q) => q.pid === p.parent));
        if (next && (await healthy()) && now.some((p) => p.name.startsWith("msedgewebview2") && p.parent === next.pid)) back = (Date.now() - at) / 1000;
      }
      log(`webview kill: browser ${browser.pid}; ${back === null ? "NOT recovered in 60 s" : `recovered in ${back.toFixed(1)} s (agent ${agent.pid} -> ${next.pid})`}`);
      phone.kill();
      connect();
    }
  }
  if (elapsed() >= nextSample) {
    nextSample += 1;
    const list = tree();
    const alive = await healthy();
    log(`sample min=${elapsed().toFixed(0)} ${Object.entries(memory(list)).map(([k, v]) => `${k}=${v}`).join(" ")} processes=${list.length} health=${alive}`);
    // A copy that was quit by hand ends the run: nothing is sent to what is no longer there.
    if (list.length === 0 && !alive) {
      gone = true;
      log(`the test copy is gone at minute ${elapsed().toFixed(0)}`);
    }
  }
  await sleep(1000);
}
const [agentLog, voiceLog] = fresh();
const count = (text, re) => (text.match(re) ?? []).length;
/** Dump files written during the run; folders Windows does not let in are passed by. */
const dumps = (dir) => {
  let n = 0;
  let entries = [];
  try {
    entries = readdirSync(dir, { withFileTypes: true });
  } catch {
    return 0;
  }
  for (const entry of entries) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) n += dumps(path);
    else if (entry.name.endsWith(".dmp") && statSync(path).mtimeMs >= began) n++;
  }
  return n;
};
log(`requests ok=${ok} failed=${failed}; panic lines=${count(agentLog + voiceLog, /panic/gi)}; "did not stop|did not finish" lines=${count(agentLog, /did not (stop|finish)/g)}; capture stalled=${count(voiceLog, /capture stalled/g)}; wake word detections=${count(voiceLog, /^\d+ wake word$/gm)}; new dump files=${dumps(root)}`);
phone.kill();
for (const p of tree().filter((p) => p.name.startsWith("aisana"))) ps(`Stop-Process -Id ${p.pid} -Force -Confirm:$false -ErrorAction SilentlyContinue`);
await sleep(3000);
log(`stopped; processes left=${tree().length}`);
console.log(readFileSync(out, "utf8").split("\n").filter((l) => !/ sample /.test(l)).join("\n"));
process.exit(failed === 0 && !gone ? 0 : 1);
