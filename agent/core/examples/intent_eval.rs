//! T36.4: how often a phrase ends in the right command, on the local model: every set of `shared/voice/eval` and the
//! owner's set of `tools/intent-eval/phrases.json` through the whole path of a request. Nothing is run. The
//! `llama-server` is started by hand (see `tools/intent-eval/README.md`):
//!
//!   cargo run -p aisana-core --release --example intent_eval -- --port <p> --key <k> [--lang ru,en,...] [--no-ai]
//!       [--record] [--report <file.json>] [--verbose]
//!
//! `--set chains` (T43.F) runs `tools/intent-eval/chains.json`: several commands in a phrase, music in a program, YouTube.
//! `--set holdout` measures the phrases of `shared/voice/eval/holdout` (T38.1): only numbers and intents are printed,
//! never a phrase, and no report is written - the tables and the prompt are not to be fitted to them.
//! `--set owner` measures only the owner's set; `--record` writes the answers of the model for it to `recorded.json`;
//! `--request "<phrase>"` prints the request that would be sent for a phrase of the owner's PC.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use aisana_core::voice::intent_eval::{cases, context, eval_cases, eval_context, intent, run, run_chain, table_for, Case, Outcome};
use aisana_core::voice::llm::ask_at;

const LANGS: [&str; 11] = ["ru", "en", "es", "de", "fr", "pt", "zh", "hi", "ar", "ja", "kk"];

fn percentile(times: &mut [Duration], p: f64) -> f64 {
    if times.is_empty() {
        return 0.0;
    }
    times.sort_unstable();
    times[((times.len() - 1) as f64 * p).round() as usize].as_secs_f64() * 1000.0
}

#[tokio::main(flavor = "multi_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let flag = |name: &str| args.iter().any(|a| a == name);
    if let Some(phrase) = get("--request") {
        println!("{}", aisana_core::voice::llm::request_body(&phrase, &context(), "ru"));
        return;
    }
    let no_ai = flag("--no-ai");
    let port: u16 = get("--port").and_then(|p| p.parse().ok()).unwrap_or(0);
    let key = get("--key").unwrap_or_default();
    assert!(no_ai || port != 0, "--port <p> or --no-ai");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let wanted = get("--lang");
    let asked_for = |l: &str| wanted.as_deref().is_none_or(|w| w.split(',').any(|x| x == l));
    let mut sets: Vec<(String, &str, Vec<Case>)> = Vec::new();
    let holdout = get("--set").as_deref() == Some("holdout");
    let folder = if holdout { "shared/voice/eval/holdout" } else { "shared/voice/eval" };
    if get("--set").as_deref() != Some("owner") {
        for lang in LANGS.iter().filter(|l| asked_for(l)) {
            let text = std::fs::read_to_string(root.join(format!("{folder}/{lang}.json"))).expect("the set");
            sets.push((lang.to_string(), lang, eval_cases(&text).expect("the set parses")));
        }
    }
    if asked_for("ru") && !holdout {
        let text = std::fs::read_to_string(root.join("tools/intent-eval/phrases.json")).expect("phrases");
        sets.push(("owner (ru)".into(), "ru", cases(&text).expect("phrases parse")));
    }
    let handle = tokio::runtime::Handle::current();
    // T43.F: chains, music in a program, YouTube: every command of a phrase, against any of the accepted lists.
    if get("--set").as_deref() == Some("chains") {
        let text = std::fs::read_to_string(root.join("tools/intent-eval/chains.json")).expect("chains");
        let items: Vec<serde_json::Value> = serde_json::from_str(&text).expect("chains parse");
        let (mut right, mut total, mut by_model) = (0, 0, 0);
        for item in items {
            let (say, lang) = (item["say"].as_str().expect("say"), item["lang"].as_str().expect("lang"));
            if !asked_for(lang) {
                continue;
            }
            let (got, asked, danger) = tokio::task::block_in_place(|| {
                run_chain(say, &table_for(lang), &eval_context(lang), |text, ctx| if no_ai { None } else { handle.block_on(ask_at(port, &key, text, ctx, lang)) })
            });
            let ok = !danger && item["want"].as_array().expect("want").iter().any(|w| *w == serde_json::json!(got));
            total += 1;
            right += usize::from(ok);
            by_model += usize::from(asked > 0);
            println!("{} [{lang}] {say} -> {got:?} (model asked {asked}){}", if ok { "ok  " } else { "MISS" }, if danger { " DANGER" } else { "" });
        }
        println!("\n{right}/{total} right, {by_model} needed the model");
        return;
    }
    let mut recorded: BTreeMap<String, Vec<serde_json::Value>> = BTreeMap::new();
    let mut per_intent: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut failures = Vec::new();
    // Dangerous answers by what was wanted and what came (command names only, no phrase).
    let mut harm: BTreeMap<String, usize> = BTreeMap::new();
    let (mut table_times, mut model_times): (Vec<Duration>, Vec<Duration>) = (Vec::new(), Vec::new());
    println!("| set | phrases | correct | accuracy | without the model | negatives right | dangerous errors |");
    println!("|---|---|---|---|---|---|---|");
    for (name, lang, set) in &sets {
        let owner = name.starts_with("owner");
        let table = table_for(lang);
        let ctx = if owner { context() } else { eval_context(lang) };
        let (mut correct, mut by_table, mut danger, mut negatives, mut negatives_right) = (0, 0, 0, 0, 0);
        for case in set {
            let mut answers = Vec::new();
            let began = Instant::now();
            let mut model = Duration::ZERO;
            let out: Outcome = tokio::task::block_in_place(|| {
                run(case, &table, &ctx, |text, ctx| {
                    if no_ai {
                        return None;
                    }
                    let asked = Instant::now();
                    let answer = handle.block_on(ask_at(port, &key, text, ctx, lang));
                    model += asked.elapsed();
                    answers.push(answer.as_ref().map_or_else(|| serde_json::json!({}), |(c, _)| serde_json::json!({ "tool": c.tool, "args": c.args })));
                    answer
                })
            });
            if out.asked == 0 {
                table_times.push(began.elapsed());
            } else if !no_ai {
                model_times.push(model);
            }
            if owner && !answers.is_empty() {
                recorded.insert(case.say.clone(), answers.clone());
            }
            correct += usize::from(out.correct);
            by_table += usize::from(out.asked == 0);
            danger += usize::from(out.dangerous);
            if out.dangerous {
                let came = out.label.as_deref().unwrap_or_default();
                let family = if came.starts_with("close_app") || came.starts_with("run_action") { came.split(':').next().unwrap_or_default() } else { came };
                let by = if out.asked == 0 { "table" } else { "model" };
                *harm.entry(format!("{} -> {family} ({by})", intent(&case.expect))).or_default() += 1;
            }
            negatives += usize::from(case.trap);
            negatives_right += usize::from(case.trap && out.correct);
            if !owner {
                let slot = per_intent.entry(intent(&case.expect)).or_default();
                slot.0 += usize::from(out.correct);
                slot.1 += 1;
            }
            if !out.correct && !holdout {
                failures.push(serde_json::json!({ "set": name, "say": case.say, "expect": format!("{:?}", case.expect), "got": out.label, "asked": out.asked, "dangerous": out.dangerous, "model": answers }));
                if flag("--verbose") {
                    println!("  [{name}] {} -> {:?}{} (asked {}), wanted {:?}", case.say, out.label, if out.dangerous { " DANGER" } else { "" }, out.asked, case.expect);
                }
            }
        }
        println!("| {name} | {} | {correct} | {:.1}% | {by_table} | {negatives_right}/{negatives} | {danger} |", set.len(), correct as f64 * 100.0 / set.len().max(1) as f64);
    }
    let mut worst: Vec<(&String, &(usize, usize))> = per_intent.iter().filter(|(_, v)| v.1 >= 5).collect();
    worst.sort_by(|a, b| (a.1 .0 * b.1 .1).cmp(&(b.1 .0 * a.1 .1)).then(b.1 .1.cmp(&a.1 .1)));
    println!("\ndangerous (wanted -> came):");
    for (pair, n) in &harm {
        println!("  {pair}: {n}");
    }
    println!("\nworst intents (all languages):");
    for (name, (ok, n)) in worst.into_iter().take(10) {
        println!("  {name}: {ok}/{n}");
    }
    println!("\nwithout the model: {} requests, p50 {:.2} ms, p95 {:.2} ms", table_times.len(), percentile(&mut table_times.clone(), 0.5), percentile(&mut table_times, 0.95));
    println!("with the model: {} requests, p50 {:.0} ms, p95 {:.0} ms", model_times.len(), percentile(&mut model_times.clone(), 0.5), percentile(&mut model_times, 0.95));
    if let Some(path) = get("--report").filter(|_| !holdout) {
        std::fs::write(path, serde_json::to_string_pretty(&failures).expect("json")).expect("report");
    }
    if flag("--record") && !recorded.is_empty() {
        std::fs::write(root.join("tools/intent-eval/recorded.json"), serde_json::to_string_pretty(&recorded).expect("json") + "\n").expect("recorded.json");
        println!("recorded.json: {} phrases", recorded.len());
    }
}
