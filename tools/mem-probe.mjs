// T54.3: the memory of Aisana by process (Private Working Set, Working Set and Private Bytes): at rest, during a command
// and 70 s after it, in the mode `commands` or `ai`. DATA_MODEL.md 12.2: the budget of `commands` is the sum of the
// Private Working Set of all processes: <= 300 MB at rest, <= 850 MB during a command, at most rest + 50 MB 70 s after
// it. Then the command is given five more times, and the time from the press to the first change of the screen where the
// island stands is measured (the ring: <= 300 ms; keep that part of the primary screen still while it runs). A test copy
// (docs/TESTING.md 4) with its own folders; no key is pressed: the command goes through the test hook of the copy
// (`AISANA_TEST_PRESS`, the file `test-press`) with a WAV instead of the microphone.
//
//   node tools/mem-probe.mjs --mode commands|ai --profile <folder> --wav <16 kHz mono wav> [--lang ru,kk,en] [--port 19281] [--rest 40] [--stt small|base]
//
// The profile holds `AppData\Local\Aisana\ai\` (a copy of the voice files) and gets `config\` here. Only processes of
// the built exe (`target\release\aisana-agent.exe`) and their children are measured and stopped.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** The group of a process in the table: the agent, its WebView2, the wake word, the recognition, the model. */
export function group(p) {
  if (p.name.startsWith("msedgewebview2")) return "webview2";
  if (p.name.startsWith("whisper-server")) return "recognition";
  if (p.name.startsWith("llama-server")) return "llama-server";
  if (p.name.startsWith("aisana") || p.name.startsWith("aisana")) return p.type === "wake" ? "wake word" : p.type === "tts" ? "voice reply" : p.type === "stt" ? "stt-kkru" : "agent";
  return p.name.replace(/\.exe$/, "");
}

/**
 * MB per group, and `total`: `pws` the Private Working Set (pages in memory that no other process shares, the budget of
 * 12.2), `ws` the Working Set and `private` the Private Bytes (for information).
 */
export function sum(list) {
  const out = {};
  for (const [kind, field] of [["pws", "pws"], ["ws", "ws"], ["private", "mb"]]) {
    const by = {};
    for (const p of list) by[group(p)] = (by[group(p)] ?? 0) + (p[field] ?? 0);
    by.total = list.reduce((s, p) => s + (p[field] ?? 0), 0);
    out[kind] = by;
  }
  return out;
}

/** The press, and the ms until the top middle of the primary screen differs from what it showed before it. */
const RING_SCRIPT = (file) => `Add-Type -AssemblyName System.Drawing
Add-Type -Name Dpi -Namespace Probe -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);'
[void][Probe.Dpi]::SetProcessDPIAware()
$w = 600; $h = 120
$x = [int](([Probe.Dpi]::GetSystemMetrics(0) - $w) / 2)
$bmp = New-Object System.Drawing.Bitmap($w, $h)
$g = [System.Drawing.Graphics]::FromImage($bmp)
function Get-Dots { $g.CopyFromScreen($x, 0, 0, 0, $bmp.Size); $d = New-Object System.Collections.Generic.List[int]; for ($i = 4; $i -lt $w; $i += 12) { for ($j = 4; $j -lt $h; $j += 12) { $d.Add($bmp.GetPixel($i, $j).ToArgb()) } }; ,$d }
$before = Get-Dots
Set-Content -Path '${file}' -Value ''
while (Test-Path '${file}') { Start-Sleep -Milliseconds 2 }
$sw = [System.Diagnostics.Stopwatch]::StartNew()
while ($sw.ElapsedMilliseconds -lt 5000) { $now = Get-Dots; $n = 0; for ($k = 0; $k -lt $now.Count; $k++) { if ($now[$k] -ne $before[$k]) { $n++ } }; if ($n -gt $now.Count / 20) { break } }
$sw.ElapsedMilliseconds`;

async function main() {
  const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
  const args = process.argv.slice(2);
  const option = (name, fallback) => {
    const at = args.indexOf(name);
    return at >= 0 ? args[at + 1] : fallback;
  };
  const mode = option("--mode");
  const profile = option("--profile");
  const wav = option("--wav");
  const port = option("--port", "19281");
  const rest = Number(option("--rest", "40"));
  if (!["commands", "ai"].includes(mode) || !profile || !wav) {
    console.error("usage: node tools/mem-probe.mjs --mode commands|ai --profile <folder> --wav <file> [--port 19281] [--rest 40]");
    process.exit(2);
  }
  const exe = join(repo, "target", "release", "aisana-agent.exe");
  const root = resolve(profile);
  const config = join(root, "config");
  mkdirSync(config, { recursive: true });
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
  // The voice on in the mode asked for, the wake word on (it always runs), a hotkey nobody presses. No follow-up
  // listening: the test copy would hear its WAV again after every answer and never fall quiet.
  writeFileSync(join(config, "config.json"), JSON.stringify({ port: Number(port), bind: "127.0.0.1" }));
  writeFileSync(join(config, "voice.json"), JSON.stringify({ mode, hotkey: ["ctrl", "alt", "shift", "f11"], keepLoaded: false, unloadAfterMin: 10, speak: false, followUpSec: 0, lighterStt: option("--stt", "small") === "base", speechLangs: option("--lang", "ru").split(",") }));
  writeFileSync(join(config, "wake.json"), JSON.stringify({ enabled: true, sensitivity: "medium" }));
  const env = {
    ...process.env,
    USERPROFILE: root,
    LOCALAPPDATA: join(root, "AppData", "Local"),
    APPDATA: join(root, "AppData", "Roaming"),
    AISANA_CONFIG_DIR: config,
    AISANA_BIND: "127.0.0.1",
    WEBVIEW2_USER_DATA_FOLDER: join(root, "webview2"),
    AISANA_VOICE_WAV: resolve(wav),
    AISANA_TEST_PRESS: "1",
  };
  const voiceLog = () => (existsSync(join(config, "logs", "voice.log")) ? readFileSync(join(config, "logs", "voice.log"), "utf8") : "");
  const ps = (script) => spawnSync("powershell", ["-NoProfile", "-Command", script], { encoding: "utf8" }).stdout.trim();
  const tree = () => {
    const script = `$all = Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,Name,ExecutablePath,PrivatePageCount,WorkingSetSize,CommandLine
$roots = @($all | Where-Object { $_.ExecutablePath -eq '${exe}' })
$ids = New-Object System.Collections.Generic.HashSet[int]
foreach ($r in $roots) { [void]$ids.Add([int]$r.ProcessId) }
do { $n = $ids.Count; foreach ($p in $all) { if ($ids.Contains([int]$p.ParentProcessId)) { [void]$ids.Add([int]$p.ProcessId) } } } while ($ids.Count -gt $n)
$all | Where-Object { $ids.Contains([int]$_.ProcessId) } | ForEach-Object { $pws = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($_.ProcessId)" -Property WorkingSetPrivate).WorkingSetPrivate; "$($_.ProcessId);$($_.ParentProcessId);$($_.Name);$([math]::Round($_.PrivatePageCount/1MB));$([math]::Round($_.WorkingSetSize/1MB));$(if($_.CommandLine -match '--(wake|tts|stt)-worker'){$Matches[1]});$([math]::Round($pws/1MB))" }`;
    return ps(script)
      .split(/\r?\n/)
      .filter(Boolean)
      .map((l) => {
        const [pid, parent, name, mb, ws, type, pws] = l.split(";");
        return { pid: Number(pid), parent: Number(parent), name, mb: Number(mb), ws: Number(ws), type, pws: Number(pws) };
      });
  };

  const child = spawn(exe, ["--minimized"], { env, detached: true, stdio: "ignore" });
  child.unref();
  for (let i = 0; i < 150 && !(await healthy()); i++) await sleep(200);
  const rows = [];
  const rings = [];
  try {
    await sleep(rest * 1000);
    rows.push(["at rest", sum(tree())]);
    // The command: the peak while it runs (the recognition loads, hears, the command is done).
    const mark = voiceLog().length;
    const began = Date.now();
    writeFileSync(join(config, "test-press"), "");
    let peak = { pws: { total: 0 }, ws: {}, private: {} };
    let end = null;
    while (end === null && Date.now() - began < 180_000) {
      const now = sum(tree());
      if (now.pws.total > peak.pws.total) peak = now;
      const added = voiceLog().slice(mark);
      if (/-> Done/.test(added)) end = "done";
      else if (/-> Failed/.test(added)) end = "failed";
      await sleep(250);
    }
    // A look takes about a second: one more while the recognition and the island are still there.
    const last = sum(tree());
    if (last.pws.total > peak.pws.total) peak = last;
    rows.push([`during the command (${end ?? "no end"}, ${((Date.now() - began) / 1000).toFixed(1)} s)`, peak]);
    await sleep(70_000);
    rows.push(["70 s after", sum(tree())]);
    // Five rings: the hidden window of the island is shown again. The first press loads the recognition anew.
    for (let n = 0; n < 5; n++) {
      const again = voiceLog().length;
      rings.push(Number(ps(RING_SCRIPT(join(config, "test-press")))));
      for (let i = 0; i < 240 && !/-> (Done|Failed)/.test(voiceLog().slice(again)); i++) await sleep(250);
      await sleep(8_000);
    }
  } finally {
    for (const p of tree()) ps(`Stop-Process -Id ${p.pid} -Force -Confirm:$false -ErrorAction SilentlyContinue`);
  }
  const groups = ["agent", "webview2", "wake word", "recognition", "llama-server", "voice reply"];
  for (const [kind, title] of [["pws", "Private Working Set (the budget)"], ["ws", "Working Set"], ["private", "Private Bytes"]]) {
    const extra = [...new Set(rows.flatMap(([, r]) => Object.keys(r[kind])))].filter((k) => k !== "total" && !groups.includes(k));
    const columns = [...groups, ...extra, "total"];
    console.log(`mode ${mode}: ${title}, MB`);
    console.log(`| moment | ${columns.join(" | ")} |`);
    console.log(`|---|${columns.map(() => "---").join("|")}|`);
    for (const [moment, r] of rows) console.log(`| ${moment} | ${columns.map((c) => r[kind][c] ?? 0).join(" | ")} |`);
  }
  console.log(`ring after the press, ms: ${rings.join(", ")}`);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  main().catch((e) => {
    console.error(e.message);
    process.exit(1);
  });
}
