// T54.2: the phrases of `shared/voice/eval/<lang>.json` said by the Piper voices of each language, for the measurement of
// the recognition models without AI (`cargo run --release -p aisana-core --example stt_commands`).
//
//   node tools/stt-eval/commands.mjs --work <folder> --piper <folder with ai/tts> [--langs ru,en,kk] [--n 100]
//
// Every n-th phrase of a language (the same ones on every run), the voices of the language in turn, speed 1.0.
// Writes <work>/wav/<lang>-<i>.wav and <work>/list.json. Nothing goes into the repository.
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";

const REPO = join(dirname(fileURLToPath(import.meta.url)), "..", "..");

/** `n` phrases spread evenly over the list (all of them when it is shorter). */
export function sample(items, n) {
  if (items.length <= n) return items.map((item, i) => ({ item, i }));
  const step = items.length / n;
  return Array.from({ length: n }, (_, k) => {
    const i = Math.floor(k * step);
    return { item: items[i], i };
  });
}

function main() {
  const arg = (name, fallback) => {
    const i = process.argv.indexOf(name);
    return i > 0 ? process.argv[i + 1] : fallback;
  };
  const work = arg("--work");
  const piper = arg("--piper");
  const langs = arg("--langs", "ru,en,kk").split(",");
  const n = Number(arg("--n", "100"));
  if (!work || !piper) {
    console.error("usage: node tools/stt-eval/commands.mjs --work <folder> --piper <folder with ai/tts> [--langs ru,en,kk] [--n 100]");
    process.exit(2);
  }
  const exe = join(REPO, "target", "release", "examples", "piper_say.exe");
  const voices = readdirSync(join(piper, "ai", "tts", "voices"));
  mkdirSync(join(work, "wav"), { recursive: true });
  const list = [];
  for (const lang of langs) {
    const mine = voices.filter((v) => v.startsWith(`${lang}_`)).sort();
    if (mine.length === 0) throw new Error(`no Piper voice of ${lang} in ${piper}`);
    const items = JSON.parse(readFileSync(join(REPO, "shared", "voice", "eval", `${lang}.json`), "utf8"));
    for (const [k, { item, i }] of sample(items, n).entries()) {
      const wav = join(work, "wav", `${lang}-${i}.wav`);
      if (!existsSync(wav)) {
        const done = spawnSync(exe, [piper, "wav", mine[k % mine.length], wav, item.say, "1.0"], { encoding: "utf8" });
        if (done.status !== 0) throw new Error(`piper_say ${lang} ${i}: ${done.stderr}`);
      }
      list.push({ lang, wav, say: item.say, tool: item.tool, args: item.args ?? {} });
    }
    console.log(`${lang}: ${list.filter((x) => x.lang === lang).length} phrases by ${mine.join(", ")}`);
  }
  writeFileSync(join(work, "list.json"), JSON.stringify(list, null, 1));
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) main();
