//! T54.2: commands understood without AI, by recognition model. The phrases of `shared/voice/eval/<lang>.json`, said by
//! Piper voices (`tools/stt-eval/commands.mjs` makes the WAV files and `list.json`), go through the agent's own
//! recognition path (`Supervisor::transcribe_prompted` with the prompt of the phrase table, whisper on the processor)
//! and then through `collapse_command` and the phrase table, as a phrase of the mode `commands` does. Prints one row per
//! language: the share of correct commands among the phrases the table understands as written (the share the rule of
//! T54.2 compares; the eval list also holds questions for the model, which no recognition can bring to the table), the
//! share of all phrases, the average time of recognition and the time the model took to load.
//!
//!   cargo run --release -p aisana-core --example stt_commands -- --whisper <whisper-server.exe> --model <ggml .bin>
//!       --list <list.json> [--verbose]
//!   cargo run -p aisana-core --example stt_commands -- --list <list.json> --text   (the table on the written phrase)
//!
//! T56.1: `--dump <heard.jsonl>` also writes what was heard; `--heard <heard.jsonl>` scores such a file (made by
//! `stt_sherpa`) without any recognition; `--print-prompt <lang>` prints the words of the prompt; `--collapse
//! <heard.jsonl>` prints the file with the repeats removed as in a dictation.
//!
//! T56: `--langs ru,kk,en --sherpa <sherpa-onnx-c-api.dll> --kkru <folder>` goes the way of a speaker of those
//! languages (`Supervisor::transcribe_among`: the model of each language, the language by the first second) and
//! counts the phrases whose language was told wrong. Without `--whisper` only sherpa-onnx is there.
//!
//! T80.19: `--gigaam <folder>` adds GigaAM v4, which hears Russian; `--no-kazakh` says Kazakh is no language of speech.
//!
//! T80.20: with `--langs`, `--rows` prints a line per phrase without its words: the verdict (ok, wrong: another
//! command, miss: none), how many runs of sherpa-onnx, Vosk and whisper aside, the phrase took, and the time.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use aisana_core::ai::supervisor::{SherpaStt, Supervisor, SupervisorConfig};
use aisana_core::voice::host::{is_command, table_text};
use aisana_core::voice::matcher::{Match, Table};
use aisana_core::voice::tools::{validate, RawCall, Resolved};
use serde_json::Value;

/// The same comparison as `voice_eval`: every expected argument is there; text without case and by containment.
fn args_match(expected: &Value, actual: &Value) -> bool {
    let Some(exp) = expected.as_object() else { return true };
    exp.iter().all(|(k, v)| match (v, actual.get(k)) {
        (Value::String(a), Some(Value::String(b))) => {
            let (a, b) = (a.to_lowercase(), b.to_lowercase());
            a == b || (!a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a)))
        }
        (a, Some(b)) => a == b,
        _ => false,
    })
}

/// A PCM16 or float32 WAV (FLEURS is float) of any rate as 16 kHz mono PCM16 bytes, what the recording of the agent
/// hands to the recognition.
fn pcm16k(path: &std::path::Path) -> Vec<u8> {
    let buf = std::fs::read(path).expect("wav");
    let (mut at, mut rate, mut channels, mut data) = (12usize, 16_000u32, 1u16, &buf[0..0]);
    let mut bits = 16u16;
    while at + 8 <= buf.len() {
        let size = u32::from_le_bytes(buf[at + 4..at + 8].try_into().unwrap()) as usize;
        let body = &buf[at + 8..(at + 8 + size).min(buf.len())];
        match &buf[at..at + 4] {
            b"fmt " => {
                channels = u16::from_le_bytes([body[2], body[3]]);
                rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
                bits = u16::from_le_bytes([body[14], body[15]]);
            }
            b"data" => data = body,
            _ => {}
        }
        at += 8 + size + (size & 1);
    }
    // Samples on the scale of PCM16 whatever the file holds.
    let samples: Vec<f64> = match bits {
        16 => data.as_chunks::<2>().0.iter().map(|b| f64::from(i16::from_le_bytes([b[0], b[1]]))).collect(),
        32 => data.as_chunks::<4>().0.iter().map(|b| f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])) * 32768.0).collect(),
        other => panic!("{}: {other}-bit wav", path.display()),
    };
    let mono: Vec<f64> = samples.chunks_exact(channels as usize).map(|f| f.iter().sum::<f64>() / f64::from(channels)).collect();
    let frames = mono.len();
    let n = frames * 16_000 / rate as usize;
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let x = i as f64 * rate as f64 / 16_000.0;
        let k = x as usize;
        let v = mono[k] + (mono[(k + 1).min(frames - 1)] - mono[k]) * (x - k as f64);
        out.extend_from_slice(&(v.round().clamp(-32768.0, 32767.0) as i16).to_le_bytes());
    }
    out
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(worker) = aisana_core::voice::stt_engine::WorkerArgs::parse(&args) {
        std::process::exit(aisana_core::voice::stt_engine::run_worker(&worker));
    }
    if let Some(worker) = aisana_core::voice::vosk_engine::WorkerArgs::parse(&args) {
        std::process::exit(aisana_core::voice::vosk_engine::run_worker(&worker));
    }
    let get = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let verbose = args.iter().any(|a| a == "--verbose");
    // `--text`: the table reads the written phrase instead of the recognised one: the ceiling of the table path, the
    // share any recognition can reach on this list (some phrases of the eval list are for the model, not the table).
    let text_only = args.iter().any(|a| a == "--text");
    if let Some(lang) = get("--print-prompt") {
        println!("{}", Table::parse(table_text(&lang)).expect("the phrase table parses").stt_prompt());
        return;
    }
    // `--collapse <heard.jsonl>`: prints the lines with `heard` cleaned as a dictation of the agent is (`host.rs`).
    if let Some(file) = get("--collapse") {
        for line in std::fs::read_to_string(file).expect("--collapse <heard.jsonl>").lines() {
            let mut v: Value = serde_json::from_str(line).expect("a line of the heard file");
            v["heard"] = Value::String(aisana_core::voice::transcript::collapse_repeats(v["heard"].as_str().unwrap_or_default()));
            println!("{v}");
        }
        return;
    }
    // M56: `--false ru,kk --heard <heard.jsonl>`: the lines of another language that the cascade would take for a command
    // of these ones. 0 is the only good number.
    if let (Some(langs), Some(file)) = (get("--false"), get("--heard")) {
        let lines = std::fs::read_to_string(file).expect("--heard <heard.jsonl>");
        let (mut heard_lines, mut taken) = (0u32, 0u32);
        for line in lines.lines() {
            let v: Value = serde_json::from_str(line).expect("a line of the heard file");
            let text = aisana_core::voice::transcript::collapse_command(v["heard"].as_str().unwrap_or_default());
            heard_lines += 1;
            for l in langs.split(',') {
                let table = Table::parse(table_text(l)).expect("the phrase table parses");
                let ctx = aisana_core::voice::tools::Context { lang: l.into(), ..eval_context() };
                if is_command(&table, &ctx, &text) {
                    taken += 1;
                    println!("taken for a command of {l}: {text:?} ({})", v["wav"].as_str().unwrap_or_default());
                }
            }
        }
        println!("{heard_lines} phrases, {taken} taken for a command of {langs}");
        return;
    }
    let list: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(get("--list").expect("--list <list.json>")).expect("list")).expect("list parses");
    if let Some(file) = get("--heard") {
        let lines = std::fs::read_to_string(file).expect("--heard <heard.jsonl>");
        let heard: BTreeMap<String, (String, f64)> = lines
            .lines()
            .map(|l| {
                let v: Value = serde_json::from_str(l).expect("a line of the heard file");
                (v["wav"].as_str().unwrap_or_default().into(), (v["heard"].as_str().unwrap_or_default().into(), v["ms"].as_f64().unwrap_or(0.0)))
            })
            .collect();
        print_rows(score(&list, verbose, None, Some(&heard)).await);
        return;
    }
    if text_only {
        let rows = score(&list, verbose, None, None).await;
        println!("written text, no recognition");
        print_rows(rows);
        return;
    }
    let model = get("--model").map(PathBuf::from).unwrap_or_default();
    let sherpa = get("--sherpa").map(|library| {
        let folder = PathBuf::from(get("--kkru").expect("--kkru <folder>"));
        SherpaStt { exe: std::env::current_exe().expect("this program"), library: library.into(), model: folder.join("model.int8.onnx"), tokens: folder.join("tokens.txt"), gigaam: get("--gigaam").map(PathBuf::from), kazakh: !args.iter().any(|a| a == "--no-kazakh") }
    });
    let sup = Supervisor::new(tokio::runtime::Handle::current()).expect("supervisor");
    sup.configure(Some(SupervisorConfig {
        llama_exe: PathBuf::from("none"),
        llama_model: PathBuf::from("none"),
        mmproj: None,
        ngl: 0,
        whisper_exe: get("--whisper").map(PathBuf::from).unwrap_or_default(),
        whisper_model: model.clone(),
        unload_after_ms: 0,
        whisper_gpu: false,
        commands_only: true,
        no_card: true,
        sherpa,
        // T64.5: `--vosk <libvosk.dll> --vosk-model <folder>` adds the Kazakh commands of Vosk (the grammar is made here).
        vosk: get("--vosk").map(|library| {
            let grammar = std::env::temp_dir().join("aisana-vosk-grammar.json");
            let phrases = aisana_core::voice::kk_grammar::phrases(aisana_core::voice::host::table_text("kk"));
            std::fs::write(&grammar, aisana_core::voice::vosk_engine::grammar_json(&phrases)).expect("grammar written");
            aisana_core::ai::supervisor::VoskStt { exe: std::env::current_exe().expect("exe"), library: PathBuf::from(library), model: PathBuf::from(get("--vosk-model").expect("--vosk-model <folder>")), grammar }
        }),
    }));
    let t = Instant::now();
    sup.ensure_stt().await.expect("the recognition starts");
    let load = t.elapsed();
    // T56: the times of a set of languages are of models already in the memory.
    if args.iter().any(|a| a == "--langs") {
        let (silence, table) = (vec![0u8; 32_000], |_: &str, _: &str| false);
        let langs: Vec<String> = get("--langs").expect("--langs").split(',').map(str::to_string).collect();
        let _ = sup.transcribe_among(&silence, &langs[0], &langs[1..], None, &table).await;
    }
    let rows = score(&list, verbose, Some(&sup), None).await;
    println!("model {}, loaded in {:.2} s", model.file_name().map_or_else(|| "stt-kkru".into(), |n| n.to_string_lossy()), load.as_secs_f64());
    print_rows(rows);
}

/// Per language: phrases, phrases the table understands as written (the ceiling), correct ones, correct ones among the
/// ceiling, time of recognition.
#[derive(Default)]
struct Row {
    phrases: u32,
    ceiling: u32,
    correct: u32,
    correct_of_ceiling: u32,
    time: Duration,
}

type Rows = BTreeMap<String, Row>;

/// The command of a phrase without the model, as the agent reads it (pipeline.rs `understand`): a template, else the
/// names and the desktop phrases.
fn read(table: &Table, ctx: &aisana_core::voice::tools::Context, text: &str) -> Option<RawCall> {
    match table.matches(text) {
        Match::Hit(i) => Some(RawCall { tool: i.tool, args: Value::Object(i.args) }),
        Match::None => aisana_core::voice::guard::named(text, ctx, table),
        Match::Ambiguous(_) => None,
    }
}

/// What the table makes of `text`, checked and normalised as the agent does; whether it is the expected command.
fn understood(table: &Table, ctx: &aisana_core::voice::tools::Context, text: &str, item: &Value) -> (bool, Option<String>) {
    let got = read(table, ctx, text).filter(|raw| !matches!(validate(raw, ctx), Resolved::Reject(_)));
    let got = got.map(|mut c| {
        if let Value::Object(m) = &c.args {
            c.args = Value::Object(aisana_core::voice::tools::normalize(&c.tool, m, &aisana_core::assistant::Local::now()));
        }
        c
    });
    let tool = item["tool"].as_str().unwrap_or_default();
    let ok = got.as_ref().is_some_and(|c| c.tool == tool && args_match(&item["args"], &c.args));
    (ok, got.map(|c| c.tool))
}

/// Every phrase of the list through the recognition (`sup`) or as written (`None`), then the table. The heard text goes
/// through `collapse_command` first, as in the agent (`host.rs`): whisper may say a short command two or more times.
async fn score(list: &[Value], verbose: bool, sup: Option<&Supervisor>, written: Option<&BTreeMap<String, (String, f64)>>) -> Rows {
    let dump = std::env::args().skip_while(|a| a != "--dump").nth(1);
    let mut dumped = String::new();
    let mut tables: BTreeMap<String, (Table, String)> = BTreeMap::new();
    let mut rows = Rows::new();
    let langs: Vec<String> = std::env::args().skip_while(|a| a != "--langs").nth(1).map(|l| l.split(',').map(str::to_string).collect()).unwrap_or_default();
    let mut wrong_language: BTreeMap<String, u32> = BTreeMap::new();
    for item in list {
        let lang = item["lang"].as_str().unwrap_or("en").to_string();
        let (table, prompt) = tables.entry(lang.clone()).or_insert_with(|| {
            let table = Table::parse(table_text(&lang)).expect("the phrase table parses");
            let prompt = table.stt_prompt();
            (table, prompt)
        });
        let mut ctx = aisana_core::voice::tools::Context { lang: lang.clone(), ..eval_context() };
        if lang == "ru" {
            ctx.ha = vec![("light.bedroom".into(), "Свет в спальне".into()), ("light.kitchen".into(), "Свет на кухне".into())];
        }
        let said = item["say"].as_str().unwrap_or_default();
        // T56.1: a phrase without "tool" (the owner's recordings) expects what the table makes of the written words.
        let mut item = item.clone();
        if item["tool"].is_null() {
            if let Some(raw) = read(table, &ctx, said) {
                item["tool"] = Value::String(raw.tool);
                item["args"] = raw.args;
            }
        }
        let item = &item;
        let (in_ceiling, _) = understood(table, &ctx, said, item);
        let t = Instant::now();
        let mut given = None;
        let heard = match sup {
            Some(sup) => {
                let pcm = pcm16k(std::path::Path::new(item["wav"].as_str().expect("wav")));
                let prompt = (!std::env::args().any(|a| a == "--no-prompt")).then_some(prompt.as_str());
                let (raw, told) = match langs.split_first() {
                    Some((main, others)) => {
                        let words = |l: &String| Table::parse(table_text(l)).expect("the phrase table parses").stt_prompt();
                        let mut told_to: Vec<&String> = std::iter::once(main).chain(others).collect();
                        if told_to.iter().any(|l| !sup.sherpa_for(l)) {
                            told_to.retain(|l| !sup.sherpa_for(l));
                        }
                        let words = told_to[1..].iter().fold(words(told_to[0]), |w, l| aisana_core::voice::matcher::joined_prompt(&w, &words(l)));
                        let command = |text: &str, l: &str| {
                            let table = Table::parse(table_text(l)).expect("the phrase table parses");
                            let ctx = aisana_core::voice::tools::Context { lang: l.into(), ..eval_context() };
                            is_command(&table, &ctx, &aisana_core::voice::transcript::collapse_command(text))
                        };
                        let said = sup.transcribe_command_among(&pcm, main, others, Some(&words), &command).await.expect("recognised");
                        // Whisper does not say which of two of its languages it heard when it was not asked to choose.
                        *wrong_language.entry(lang.clone()).or_default() += u32::from(said.language != lang);
                        (said.text, said.language)
                    }
                    None => (sup.transcribe_prompted(&pcm, &lang, prompt).await.unwrap_or_default(), lang.clone()),
                };
                if dump.is_some() {
                    let line = serde_json::json!({ "lang": lang, "told": told, "wav": item["wav"], "heard": raw.trim(), "ms": t.elapsed().as_secs_f64() * 1000.0 });
                    dumped.push_str(&format!("{line}\n"));
                }
                aisana_core::voice::transcript::collapse_command(&raw)
            }
            None => match written {
                Some(map) => {
                    let (raw, ms) = map.get(item["wav"].as_str().unwrap_or_default()).expect("every file of the list was heard");
                    given = Some(Duration::from_secs_f64(ms / 1000.0));
                    aisana_core::voice::transcript::collapse_command(raw)
                }
                None => said.to_string(),
            },
        };
        let took = given.unwrap_or_else(|| t.elapsed());
        let (ok, got) = understood(table, &ctx, &heard, item);
        if std::env::args().any(|a| a == "--rows") {
            // GigaAM hears a second time what `stt-kkru` heard, unless that is a command, nothing or Kazakh.
            let sup = sup.expect("--rows with a recognition");
            let (main, others) = langs.split_first().expect("--rows with --langs");
            let pcm = pcm16k(std::path::Path::new(item["wav"].as_str().expect("wav")));
            let (first, told) = sup.hear_first(&pcm, main, others).await.expect("heard");
            let first = aisana_core::voice::transcript::collapse_command(&first);
            let of = Table::parse(table_text(&told)).expect("the phrase table parses");
            let of_ctx = aisana_core::voice::tools::Context { lang: told.clone(), ..eval_context() };
            let once = first.trim().is_empty() || aisana_core::voice::stt_engine::kazakh(&first) || is_command(&of, &of_ctx, &first);
            let verdict = if ok { "ok" } else if got.is_some() { "wrong" } else { "miss" };
            let number = std::path::Path::new(item["wav"].as_str().unwrap_or_default()).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            println!("row {lang} {number} {verdict} {} {:.0}", if once { 1 } else { 2 }, took.as_secs_f64() * 1000.0);
        }
        if show_all() {
            println!("[{lang}] {}{} | {said:?} -> {heard:?} | {}", if ok { "ok" } else { "MISS" }, if in_ceiling { "" } else { " (not a table phrase)" }, got.as_deref().unwrap_or("-"));
        } else if !ok && verbose {
            eprintln!("[{lang}] said {said:?} heard {heard:?}: expected {}, got {got:?}", item["tool"]);
        }
        let row = rows.entry(lang).or_default();
        row.phrases += 1;
        row.ceiling += u32::from(in_ceiling);
        row.correct += u32::from(ok);
        row.correct_of_ceiling += u32::from(ok && in_ceiling);
        row.time += took;
    }
    if !wrong_language.is_empty() {
        println!("language told wrong: {wrong_language:?}");
    }
    if let Some(path) = dump {
        std::fs::write(path, dumped).expect("--dump <file>");
    }
    rows
}

/// `--all`: one line per phrase, "said -> heard", to read what the recognition made of it.
fn show_all() -> bool {
    std::env::args().any(|a| a == "--all")
}

/// "of the table" is the share the rule of T54.2 compares: among the phrases the table understands as written, the
/// ones it also understands as heard; "of all" counts the phrases meant for the model too.
fn print_rows(rows: Rows) {
    println!("| lang | phrases | table phrases | correct of the table | share of the table | share of all | recognition, ms |");
    println!("|---|---|---|---|---|---|---|");
    for (lang, r) in rows {
        let pct = |a: u32, b: u32| a as f64 * 100.0 / b.max(1) as f64;
        println!(
            "| {lang} | {} | {} | {} | {:.1}% | {:.1}% | {:.0} |",
            r.phrases,
            r.ceiling,
            r.correct_of_ceiling,
            pct(r.correct_of_ceiling, r.ceiling),
            pct(r.correct, r.phrases),
            r.time.as_secs_f64() * 1000.0 / r.phrases.max(1) as f64
        );
    }
}

/// The context of the eval PC of `voice_eval` (programs, pages, devices the eval phrases name).
fn eval_context() -> aisana_core::voice::tools::Context {
    use aisana_core::voice::tools::{ActionRef, AppRef, ButtonRef, Context, PageRef};
    let app = |n: &str| AppRef { name: n.into(), program: format!("C:\\Apps\\{}.exe", n.to_lowercase().replace(' ', "")) };
    Context {
        lang: String::new(),
        ui_lang: String::new(),
        actions: vec![ActionRef { id: "mute-mic".into(), name: "Mute mic".into() }],
        buttons: vec![ButtonRef { label: "Mute mic".into(), action_id: "mute-mic".into() }],
        apps: ["Calculator", "Spotify", "Discord", "Google Chrome", "Notepad", "Steam", "Telegram"].iter().map(|n| app(n)).collect(),
        pages: ["Main", "Streaming", "Media"].iter().map(|n| PageRef { id: n.to_lowercase(), name: (*n).into() }).collect(),
        confirm_actions: vec![],
        vision_ready: false,
        vision_off: false,
        ha: vec![("light.bedroom".into(), "Bedroom light".into()), ("light.kitchen".into(), "Kitchen light".into())],
        no_reply: true,
        heavy: vec![],
        memory: vec![],
        weather_place: None,
        guide_running: false, guide_recording: false, folder_front: false, show_recording: false,
        lyrics_open: false, chat_waits: false, pick_waits: false, timers: vec![], schedule_waits: false, reminder_asks: false, smart_coming: false,
        smart_left: 0, smart: false, smart_task: None, smart_offer: false, smart_question: None,
        speech_interrupted: false,
        full_pages: vec![],
        current_page: None,
        guarded: Vec::new(),
        show_desktop: None,
        without: None,
        lists: Vec::new(),
        last_done: None,
    }
}
