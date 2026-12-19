// T56.1: every "language x model" pair on the processor: commands understood (T54.2 phrases), word error rate on 100
// FLEURS phrases, time per phrase and the Private Working Set of the recognizer. Nothing goes into the repository and
// nothing is downloaded here: <work> holds the models and the sounds (layout below).
//
//   cargo build --release -p aisana-core --example stt_commands --example stt_sherpa
//   node tools/voice-eval/bench.mjs --work <folder> [--only whisper-small,parakeet] [--set fleurs] [--owner] [--rescore]
//
//   <work>/cmd/list.json                  tools/stt-eval/commands.mjs
//   <work>/fleurs/fleurs.json             [{ lang, wav, text }], test split
//   <work>/whisper/**/whisper-server.exe  and ggml-{base,small}-q5_1.bin, ggml-large-v3-turbo-q5_0.bin in <work>/whisper
//   <work>/piper/**/sherpa-onnx-c-api.dll the pinned sherpa-onnx (piper_say install)
//   <work>/models/{parakeet,omnilingual,kkru}/  encoder/decoder/joiner or model.int8.onnx, tokens.txt
//
// `--owner` adds the owner's recordings (record/record.mjs) as a second command set. Results: <work>/results.json.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "../..");

export const words = (text) => text.normalize("NFC").toLowerCase().replaceAll("ё", "е").replace(/['’`]/g, "").replace(/[\p{P}\p{S}]+/gu, " ").split(/\s+/).filter(Boolean);

/** Substitutions, insertions and deletions that turn `heard` into `said`. */
export function edits(said, heard) {
  let row = Array.from({ length: heard.length + 1 }, (_, j) => j);
  for (let i = 1; i <= said.length; i++) {
    const next = [i];
    for (let j = 1; j <= heard.length; j++) next[j] = Math.min(next[j - 1] + 1, row[j] + 1, row[j - 1] + (said[i - 1] === heard[j - 1] ? 0 : 1));
    row = next;
  }
  return row[heard.length];
}

/** The grades of M56 (docs/TASKS.md): commands by the share understood, dictation by the word error rate (percent). */
export const commandGrade = (share) => (share >= 97 ? "A" : share >= 93 ? "B+" : share >= 88 ? "B" : "C");
export const dictationGrade = (wer) => (wer <= 8 ? "A" : wer <= 12 ? "B+" : wer <= 18 ? "B" : "C");

/** Word error rate (percent, one decimal) of the heard lines against the reference texts. */
export function errorRate(items, got) {
  const by = Object.fromEntries(got.map((x) => [x.wav, x.heard]));
  let wrong = 0;
  let total = 0;
  for (const item of items) {
    const said = words(item.text);
    wrong += edits(said, words(by[item.wav] ?? ""));
    total += said.length;
  }
  return Math.round((wrong / total) * 1000) / 10;
}

const ALL = ["ru", "kk", "en", "de", "fr"];
export const MODELS = [
  { id: "whisper-base", whisper: "ggml-base-q5_1.bin", langs: ALL },
  { id: "whisper-small", whisper: "ggml-small-q5_1.bin", langs: ALL },
  // T64.3: akuzdeuov/whisper-base.kk converted by convert-h5-to-ggml.py of whisper.cpp, then whisper-quantize q5_1.
  { id: "whisper-base-kk", whisper: "kk/ggml-model-q5_1.bin", langs: ["kk"] },
  { id: "whisper-turbo", whisper: "ggml-large-v3-turbo-q5_0.bin", langs: ALL },
  { id: "parakeet", kind: "parakeet", dir: "parakeet", langs: ["ru", "en", "de", "fr"] },
  { id: "parakeet+words", kind: "parakeet", dir: "parakeet", langs: ["ru", "en", "de", "fr"], hotwords: true },
  { id: "kk-ru-fastconformer", kind: "nemo-ctc", dir: "kkru", langs: ["kk", "ru"] },
  { id: "omnilingual-300m", kind: "omnilingual", dir: "omnilingual", langs: ALL },
];

function find(folder, name) {
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) {
      const inner = find(path, name);
      if (inner) return inner;
    } else if (entry.name === name) return path;
  }
  return null;
}

/** Runs `exe`; the peak Private Working Set (MB) of the process named `watch` among it and its children. */
function run(exe, args, watch) {
  return new Promise((done, fail) => {
    const child = spawn(exe, args, { stdio: ["ignore", "pipe", "pipe"] });
    let out = "";
    let err = "";
    child.stdout.on("data", (c) => (out += c));
    child.stderr.on("data", (c) => (err = (err + c).slice(-4000)));
    const poll = `$root=${child.pid}; $peak=0
while (Get-Process -Id $root -ErrorAction SilentlyContinue) {
  $ids = @(Get-CimInstance Win32_Process -Filter "Name='${watch}'" | Where-Object { $_.ProcessId -eq $root -or $_.ParentProcessId -eq $root } | ForEach-Object ProcessId)
  foreach ($id in $ids) { $v = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$id" -Property WorkingSetPrivate).WorkingSetPrivate; if ($v -gt $peak) { $peak = $v } }
  Start-Sleep -Milliseconds 200
}
[math]::Round($peak / 1MB)`;
    let memory = "";
    const poller = spawn("powershell", ["-NoProfile", "-Command", poll]);
    poller.stdout.on("data", (c) => (memory += c));
    const polled = new Promise((r) => poller.on("close", r));
    child.on("error", fail);
    child.on("close", async (code) => {
      await polled;
      if (code !== 0) fail(new Error(`${exe} ${code}: ${err}`));
      else done({ out, pws: Number(memory.trim()) || 0 });
    });
  });
}

const json = (file) => JSON.parse(readFileSync(file, "utf8"));
const lines = (file) => readFileSync(file, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l));
/** The rows of the table `stt_commands` prints: lang -> { ofTable, ofAll, ms }. */
const rows = (out) =>
  Object.fromEntries(
    out.split("\n").map((l) => l.match(/^\| (\w\w) \| \d+ \| \d+ \| \d+ \| ([\d.]+)% \| ([\d.]+)% \| (\d+) \|/)).filter(Boolean)
      .map((m) => [m[1], { ofTable: Number(m[2]), ofAll: Number(m[3]), ms: Number(m[4]) }]),
  );

async function main() {
  const arg = (name) => (process.argv.includes(name) ? process.argv[process.argv.indexOf(name) + 1] : undefined);
  const work = resolve(arg("--work") ?? "");
  if (!arg("--work")) throw new Error("usage: node tools/voice-eval/bench.mjs --work <folder> [--only a,b] [--owner]");
  const only = arg("--only")?.split(",");
  const out = join(work, "run");
  mkdirSync(out, { recursive: true });
  const exe = (name) => join(repo, "target/release/examples", `${name}.exe`);
  const server = find(join(work, "whisper"), "whisper-server.exe");
  const library = find(join(work, "piper"), "sherpa-onnx-c-api.dll");
  const sets = { synthetic: json(join(work, "cmd/list.json")), fleurs: json(join(work, "fleurs/fleurs.json")).map((x) => ({ ...x, say: "" })) };
  if (process.argv.includes("--owner")) {
    const root = join(process.env.LOCALAPPDATA, "Aisana/voice-eval/owner");
    const phrases = json(join(here, "record/phrases.json"));
    // No "tool" here: stt_commands expects what the table makes of the written phrase.
    sets.owner = Object.entries(phrases).flatMap(([lang, list]) =>
      list.map((say, i) => ({ lang, say, wav: join(root, lang, `${String(i + 1).padStart(2, "0")}.wav`) })).filter((x) => existsSync(x.wav)),
    );
  }
  const resultsFile = join(work, "results.json");
  const results = existsSync(resultsFile) ? json(resultsFile) : {};
  const listFile = (name, items) => {
    const file = join(out, `${name}.json`);
    writeFileSync(file, JSON.stringify(items));
    return file;
  };

  for (const model of MODELS.filter((m) => !only || only.includes(m.id))) {
    for (const [set, all] of Object.entries(sets).filter(([name]) => !arg("--set") || name === arg("--set"))) {
      // Hotwords are one file per recognizer, so a run per language; the words are for commands only, never for dictation.
      if (model.hotwords && set === "fleurs") continue;
      for (const lang of model.langs) {
        const items = all.filter((x) => x.lang === lang);
        if (!items.length) continue;
        const tag = `${model.id.replace("+", "-")}-${set}-${lang}`;
        const list = listFile(tag, items);
        const heard = join(out, `${tag}.jsonl`);
        const row = (((results[model.id] ??= {})[lang] ??= {}));
        // `werRaw`: as recognized; `wer`: after the repeats are removed, what a dictation of the agent types.
        const score = () => {
          const cleaned = spawnSync(exe("stt_commands"), ["--collapse", heard], { encoding: "utf8" });
          if (cleaned.status !== 0) throw new Error(`--collapse: ${cleaned.stderr}`);
          const got = cleaned.stdout.split("\n").filter(Boolean).map((l) => JSON.parse(l));
          Object.assign(row, { wer: errorRate(items, got), werRaw: errorRate(items, lines(heard)) });
        };
        // `--rescore`: the word error rate again from the saved recognitions, nothing is recognized.
        if (process.argv.includes("--rescore")) {
          if (set === "fleurs" && existsSync(heard)) {
            score();
            writeFileSync(resultsFile, JSON.stringify(results, null, 1));
            console.log(tag, row.wer, row.werRaw);
          }
          continue;
        }
        try {
          let pws;
          let scored;
          if (model.whisper) {
            const extra = set === "fleurs" ? ["--no-prompt"] : [];
            const r = await run(exe("stt_commands"), ["--whisper", server, "--model", join(work, "whisper", model.whisper), "--list", list, "--dump", heard, ...extra], "whisper-server.exe");
            [pws, scored] = [r.pws, rows(r.out)[lang]];
          } else {
            const extra = [];
            if (model.hotwords) {
              const prompt = spawnSync(exe("stt_commands"), ["--list", list, "--print-prompt", lang], { encoding: "utf8" }).stdout;
              const file = join(out, `words-${lang}.txt`);
              writeFileSync(file, prompt.split(/[,.;\n]+/).map((w) => w.trim()).filter(Boolean).join("\n") + "\n");
              extra.push("--hotwords", file);
            }
            const r = await run(exe("stt_sherpa"), [library, "--kind", model.kind, "--model", join(work, "models", model.dir), "--list", list, "--out", heard, ...extra], "stt_sherpa.exe");
            pws = r.pws;
            if (set !== "fleurs") scored = rows(spawnSync(exe("stt_commands"), ["--list", list, "--heard", heard], { encoding: "utf8" }).stdout)[lang];
          }
          const got = lines(heard);
          // A recognizer that hears nothing means broken input (wrong sample format), not a bad model.
          if (got.filter((x) => !x.heard).length > got.length / 2) throw new Error("more than half of the files were heard as nothing");
          const ms = Math.round(got.reduce((s, x) => s + x.ms, 0) / got.length);
          if (set === "fleurs") {
            score();
            Object.assign(row, { dictationMs: ms, dictationPws: pws });
          } else {
            Object.assign(row, { [set]: { ...scored, count: items.length }, [`${set}Ms`]: ms, [`${set}Pws`]: pws });
          }
          console.log(tag, JSON.stringify(row));
        } catch (e) {
          row[`${set}Error`] = String(e.message).slice(-600);
          console.log(tag, "FAILED", row[`${set}Error`]);
        }
        writeFileSync(resultsFile, JSON.stringify(results, null, 1));
      }
    }
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) await main();
