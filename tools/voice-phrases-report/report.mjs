#!/usr/bin/env node
// tools/voice-phrases-report — reads the phrase journal of this PC (DATA_MODEL.md 12.4b) and prints
//   1. what share of the commands was done, by day;
//   2. the most frequent failures;
//   3. candidates for `fixes` in shared/voice/<lang>.json: pairs "heard -> taught" and first words that are close to a verb.
// It never changes a table: suggestions are applied by hand.
//
//   node tools/voice-phrases-report/report.mjs [--file <phrases.jsonl>] [--top 15] [--json]
//   node tools/voice-phrases-report/report.mjs --replay <out-dir>   (decodes the kept sounds to 16 kHz WAV for tools/stt-eval)

import { readFileSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";

const here = dirname(fileURLToPath(import.meta.url));
const VOICE = resolve(here, "..", "..", "shared", "voice");

export function defaultFile() {
  const own = process.env.AISANA_CONFIG_DIR ?? process.env.DECKA_CONFIG_DIR;
  const base = own ? join(own, "voice") : join(process.env.LOCALAPPDATA ?? ".", "Aisana", "voice");
  return join(base, "phrases.jsonl");
}

export function parse(text) {
  return text
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean)
    .flatMap((l) => {
      try {
        const e = JSON.parse(l);
        return e && typeof e.heard === "string" && typeof e.result === "string" ? [e] : [];
      } catch {
        return [];
      }
    });
}

export function norm(s) {
  return s.toLowerCase().replace(/[^\p{L}\p{N}\s]/gu, " ").replace(/\s+/g, " ").trim();
}

/** Levenshtein distance. */
export function distance(a, b) {
  const x = [...a];
  const y = [...b];
  let prev = Array.from({ length: y.length + 1 }, (_, i) => i);
  for (let i = 1; i <= x.length; i++) {
    const cur = [i];
    for (let j = 1; j <= y.length; j++) cur[j] = Math.min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (x[i - 1] === y[j - 1] ? 0 : 1));
    prev = cur;
  }
  return prev[y.length];
}

/** The share of done requests per day: [{ day, total, done, share }]. */
export function byDay(entries) {
  const days = new Map();
  for (const e of entries) {
    const day = String(e.at).slice(0, 10);
    const d = days.get(day) ?? { day, total: 0, done: 0 };
    d.total++;
    if (e.result === "done") d.done++;
    days.set(day, d);
  }
  return [...days.values()].sort((a, b) => a.day.localeCompare(b.day)).map((d) => ({ ...d, share: d.total ? d.done / d.total : 0 }));
}

/** Frequent failures: the same words said (and not done) again and again. */
export function frequent(entries, top = 15) {
  const m = new Map();
  for (const e of entries.filter((x) => x.result === "failed" || x.result === "not_understood")) {
    const key = `${e.lang}\t${norm(e.heard)}`;
    m.set(key, (m.get(key) ?? 0) + 1);
  }
  return [...m.entries()]
    .map(([k, n]) => ({ lang: k.split("\t")[0], heard: k.split("\t")[1], n }))
    .filter((x) => x.heard)
    .sort((a, b) => b.n - a.n || a.heard.localeCompare(b.heard))
    .slice(0, top);
}

/** Verb groups and the words of every template of a table (a word that is one of them is never a mishearing). */
export function loadTable(lang, dir = VOICE) {
  const file = join(dir, `${lang}.json`);
  if (!existsSync(file)) return { verbs: {}, known: new Set() };
  const json = JSON.parse(readFileSync(file, "utf8"));
  const known = new Set();
  const walk = (v) => {
    if (typeof v === "string") v.replace(/[{}]/g, " ").split(/\s+/).forEach((w) => w && known.add(norm(w)));
    else if (Array.isArray(v)) v.forEach(walk);
    else if (v && typeof v === "object") Object.entries(v).forEach(([k, x]) => k !== "lang" && k !== "fixes" && walk(x));
  };
  walk(json);
  return { verbs: json.verbs ?? {}, known };
}

/** The nearest verb of a word (a one-word verb of any group); `null` when two different verbs are equally near. */
export function nearestVerb(word, verbs) {
  const limit = [...word].length <= 6 ? 1 : 2;
  let best = null;
  let tie = false;
  for (const [group, words] of Object.entries(verbs)) {
    for (const w of words) {
      const v = norm(w);
      if (v.includes(" ")) continue;
      const d = distance(word, v);
      if (d === 0 || d > limit) continue;
      if (!best || d < best.d) {
        best = { d, group, verb: v };
        tie = false;
      } else if (d === best.d && v !== best.verb) tie = true;
    }
  }
  return best && !tie ? best : null;
}

/** Candidates for `fixes`: taught pairs, and first words of failed phrases that sit next to a verb of a group. */
export function candidates(entries, tables = {}) {
  const out = new Map();
  const add = (lang, heard, meant, why) => {
    const k = `${lang}\t${heard}`;
    const c = out.get(k) ?? { lang, heard, meant, why, n: 0 };
    c.n++;
    out.set(k, c);
  };
  for (const e of entries) {
    if (e.taught) add(e.lang, norm(e.heard), norm(e.taught), "taught");
  }
  for (const e of entries.filter((x) => x.result === "not_understood" && !x.taught)) {
    const t = (tables[e.lang] ??= loadTable(e.lang));
    const first = norm(e.heard).split(" ")[0];
    if (!first || t.known.has(first)) continue;
    const near = nearestVerb(first, t.verbs);
    if (near) add(e.lang, first, near.verb, `near the verb of "${near.group}"`);
  }
  return [...out.values()].sort((a, b) => b.n - a.n).filter((c) => c.heard !== c.meant);
}

export function report(entries, top = 15) {
  const lines = [];
  const by = {};
  for (const e of entries) by[e.result] = (by[e.result] ?? 0) + 1;
  lines.push(`# Phrase journal: ${entries.length} requests`, "", Object.entries(by).map(([k, n]) => `${k}: ${n}`).join(", "), "");
  lines.push("## Done, by day");
  for (const d of byDay(entries)) lines.push(`- ${d.day}: ${d.done} of ${d.total} (${Math.round(d.share * 100)} %)`);
  lines.push("", "## Frequent failures");
  for (const f of frequent(entries, top)) lines.push(`- [${f.lang}] x${f.n}: ${f.heard}`);
  lines.push("", "## Candidates for fixes (apply by hand to shared/voice/<lang>.json)");
  for (const c of candidates(entries).slice(0, top)) lines.push(`- [${c.lang}] "${c.heard}": "${c.meant}"  (x${c.n}, ${c.why})`);
  return lines.join("\n");
}

/** `--replay`: every kept sound as a WAV of 16 kHz, through the same Media Foundation that wrote it. */
function replay(entries, journalDir, outDir) {
  mkdirSync(outDir, { recursive: true });
  let n = 0;
  for (const e of entries.filter((x) => x.audio)) {
    const src = join(journalDir, "audio", e.audio);
    const dst = join(outDir, `${e.audio.replace(/\.[^.]+$/, "")}.wav`);
    const r = spawnSync("cargo", ["run", "-q", "-p", "aisana-core", "--bin", "voice-phrases-decode", "--", src, dst], { stdio: "inherit" });
    if (r.status === 0) {
      n++;
      writeFileSync(dst.replace(/\.wav$/, ".txt"), e.heard);
    }
  }
  console.log(`${n} sounds decoded to ${outDir} (the text beside each is what was heard)`);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const arg = (name, def) => (args.includes(name) ? args[args.indexOf(name) + 1] : def);
  const file = arg("--file", defaultFile());
  if (!existsSync(file)) {
    console.error(`No journal at ${file}. Turn on "Save phrases to improve recognition" in the voice window first.`);
    process.exit(1);
  }
  const entries = parse(readFileSync(file, "utf8"));
  if (args.includes("--replay")) replay(entries, dirname(file), arg("--replay", "replay"));
  else if (args.includes("--json")) console.log(JSON.stringify({ byDay: byDay(entries), frequent: frequent(entries), candidates: candidates(entries) }, null, 2));
  else console.log(report(entries, Number(arg("--top", "15"))));
}
