//! T68.2: the voice of Aisana outside the agent, with the agent's own code and worker process.
//!   aisana_say <folder> install                 the real download from the release `tts-models` (both voices)
//!   aisana_say <folder> unpacked <zips folder>  the same from zip files on this disk, without the network for them
//!   aisana_say <folder> wav <out folder>        the sample phrase of T68.1 in every language of the voice
//!   aisana_say <folder> measure                 first sound and whole answer on ru en de ar kk and Heart, memory
//!   aisana_say <folder> whole                   T68.5: a short and a long answer on ru en kk are played to their end
//! `<folder>` stands for `%LOCALAPPDATA%\Aisana`: the files go into its `ai` and `tools`. A measurement is silent.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(worker) = aisana_core::voice::piper_engine::VoiceFiles::parse(&args) {
        std::process::exit(aisana_core::voice::piper_engine::run_worker(&worker));
    }
    win::main(&args);
}

#[cfg(windows)]
mod win {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use aisana_core::ai::download::{extract_archive, parse_manifest, sha256_file, Downloader};
    use aisana_core::voice::piper_host::{prepare_voice, Dirs, Engine, Piper, ReplySettings};

    /// The phrase of T68.1, in every language of the voice.
    const SAMPLES: [(&str, &str); 10] = [
        ("ru", "Готово, включила музыку. Громкость пятьдесят процентов."),
        ("en", "Done, I turned the music on. Volume is fifty percent."),
        ("de", "Fertig, ich habe die Musik eingeschaltet. Lautstärke fünfzig Prozent."),
        ("ar", "تم، شغّلتُ الموسيقى. مستوى الصوت خمسون بالمئة."),
        ("es", "Listo, he puesto la música. El volumen está al cincuenta por ciento."),
        ("fr", "C'est fait, j'ai mis la musique. Le volume est à cinquante pour cent."),
        ("pt", "Pronto, liguei a música. O volume está em cinquenta por cento."),
        ("hi", "हो गया, मैंने संगीत चला दिया। आवाज़ पचास प्रतिशत है।"),
        ("ja", "できました。音楽をつけました。音量は五十パーセントです。"),
        ("kk", "Дайын, музыканы қостым. Дыбыс деңгейі елу пайыз."),
    ];

    /// The ten short answers of T68.1.
    fn replies(lang: &str) -> [&'static str; 10] {
        match lang {
            "ru" => ["Готово.", "Громкость пятьдесят процентов.", "Открываю калькулятор.", "Сейчас четверть четвёртого.", "Поставила на паузу.", "Не расслышала.", "Таймер на десять минут.", "Следующий трек.", "Звук выключен.", "Скриншот сохранён."],
            "de" => ["Erledigt.", "Lautstärke fünfzig Prozent.", "Ich öffne den Rechner.", "Es ist Viertel nach drei.", "Pausiert.", "Das habe ich nicht verstanden.", "Timer auf zehn Minuten.", "Nächster Titel.", "Der Ton ist aus.", "Screenshot gespeichert."],
            "ar" => ["تم.", "مستوى الصوت خمسون بالمئة.", "أفتح الآلة الحاسبة.", "الساعة الثالثة والربع.", "تم الإيقاف المؤقت.", "لم أسمع جيدًا.", "المؤقت عشر دقائق.", "المقطع التالي.", "الصوت مكتوم.", "تم حفظ لقطة الشاشة."],
            "kk" => ["Дайын.", "Дыбыс деңгейі елу пайыз.", "Калькуляторды ашып жатырмын.", "Қазір сағат үштен он бес минут өтті.", "Кідірттім.", "Естімей қалдым.", "Таймер он минутқа қойылды.", "Келесі ән.", "Дыбыс өшірулі.", "Скриншот сақталды."],
            _ => ["Done.", "Volume is fifty percent.", "Opening the calculator.", "It is a quarter past three.", "Paused.", "I did not catch that.", "Timer set for ten minutes.", "Next track.", "The sound is off.", "Screenshot saved."],
        }
    }

    fn piper(folder: &Path, heart: bool) -> Piper {
        let manifest = parse_manifest(include_str!("../../../shared/ai/manifest.json")).unwrap();
        let settings = move || ReplySettings { engine: Engine::Aisana, heart, ..Default::default() };
        Piper::new(Dirs::of(&folder.join("ai")), manifest, Downloader::default(), Box::new(settings))
    }

    pub fn main(args: &[String]) {
        let folder = PathBuf::from(args.first().expect("a folder"));
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let voices = piper(&folder, false);
        match args.get(1).map(String::as_str) {
            Some("install") => {
                for id in ["aisana", "heart"] {
                    let began = Instant::now();
                    runtime.block_on(voices.download(id)).unwrap_or_else(|e| panic!("{id}: {e}"));
                    println!("{id}: installed in {:.0} s", began.elapsed().as_secs_f64());
                }
                let state = voices.state();
                println!("aisana {} ({} MB, {}), heart {} ({} MB, {})", state.aisana.installed, state.aisana.size_mb, state.aisana.license, state.heart.installed, state.heart.size_mb, state.heart.license);
            }
            Some("unpacked") => {
                let zips = PathBuf::from(args.get(2).expect("the folder of the zips"));
                let manifest = parse_manifest(include_str!("../../../shared/ai/manifest.json")).unwrap();
                for e in manifest.iter().filter(|e| e.kind == "tts-pack") {
                    let zip = zips.join(e.url.rsplit('/').next().unwrap());
                    assert_eq!(sha256_file(&zip).unwrap(), e.sha256, "{}", e.id);
                    let target = folder.join("ai").join("tts").join(format!("{}-{}", e.id, &e.sha256[..8]));
                    if e.id == "tts-issai-kk" {
                        let raw = folder.join("issai-raw");
                        extract_archive(&zip, &raw).unwrap();
                        prepare_voice(&raw.join("model.onnx"), &raw.join("voice.json"), &target).unwrap();
                    } else {
                        extract_archive(&zip, &target).unwrap();
                    }
                    println!("{}: {}", e.id, target.display());
                }
            }
            Some("wav") => {
                let out = PathBuf::from(args.get(2).expect("the out folder"));
                std::fs::create_dir_all(&out).unwrap();
                let mut jobs: Vec<(String, String, &str)> = SAMPLES
                    .iter()
                    .map(|(lang, text)| match *lang {
                        "kk" => ("aisana-kk".to_string(), "kk-piper-issai-raya.wav".to_string(), *text),
                        lang => (format!("aisana:{lang}:F5"), format!("{lang}-supertonic3-F5.wav"), *text),
                    })
                    .collect();
                jobs.push(("heart".into(), "en-kokoro-af_heart.wav".into(), SAMPLES[1].1));
                for (id, file, text) in jobs {
                    let mut say = voices.renderer(&id, 1.05).unwrap_or_else(|e| panic!("{id}: {e}"));
                    let (samples, rate) = say(text).unwrap_or_else(|e| panic!("{id}: {e}"));
                    write_wav(&out.join(&file), &samples, rate);
                    println!("{file}: {:.1} s at {rate} Hz", samples.len() as f64 / f64::from(rate));
                }
            }
            Some("measure") => measure(&folder),
            Some("whole") => whole(&folder),
            _ => panic!("install | unpacked | wav | measure | whole"),
        }
    }

    fn write_wav(path: &Path, samples: &[f32], rate: u32) {
        let data = (samples.len() * 2) as u32;
        let mut out = Vec::with_capacity(44 + samples.len() * 2);
        out.extend(b"RIFF");
        out.extend((36 + data).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * 2).to_le_bytes());
        out.extend(2u16.to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(b"data");
        out.extend(data.to_le_bytes());
        for s in samples {
            out.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
        std::fs::write(path, out).unwrap();
    }

    /// The memory of the worker processes this process has started, MB, and how many there are.
    fn workers() -> (u64, usize) {
        let mut system = sysinfo::System::new().expect("processes");
        system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let me = std::process::id();
        let mine: Vec<u64> = system.processes().values().filter(|p| p.thread_kind().is_none() && p.parent().is_some_and(|x| x.as_u32() == me) && p.name().to_string_lossy().starts_with("aisana_say")).map(|p| p.memory()).collect();
        (mine.iter().sum::<u64>() / 1_000_000, mine.len())
    }

    fn median(mut values: Vec<u128>) -> u128 {
        values.sort();
        values[values.len() / 2]
    }

    /// T68.5: what the worker says each sentence sounds is what was synthesized (+-50 ms), and the reading does not end
    /// before that has passed. Silent; the speed is the owner's 120 %, where words were lost.
    fn whole(folder: &Path) {
        std::env::set_var("AISANA_TTS_SILENT", "1");
        let voices = piper(folder, false);
        let mut failed = false;
        for (lang, long) in [
            ("ru", "Процессор загружен на шестьдесят четыре процента. Память занята на сорок один процент. Сейчас двадцать два часа сорок пять минут."),
            ("en", "The processor is at sixty four percent. Memory is at forty one percent. It is twenty-two forty-five."),
            ("kk", "Процессор алпыс төрт пайызға жүктелген. Жад қырық бір пайыз бос емес. Қазір сағат жиырма екі қырық бес."),
        ] {
            let id = voices.voice_for(lang).expect("the voice is installed");
            for text in [replies(lang)[0], long] {
                // The pause the renderer and the worker put after every sentence is not speech.
                let mut say = voices.renderer(&id, 1.2).unwrap();
                let (samples, rate) = say(text).unwrap();
                let sentences = aisana_core::voice::piper::sentences(text).len();
                let made = samples.len() as f64 / f64::from(rate) - 0.125 * sentences as f64;
                drop(say);
                let (mut told, mut first) = (0.0, None);
                voices
                    .read_pieces(&id, &[text], 1.2, &|| true, &mut |_, _, length| {
                        first.get_or_insert_with(Instant::now);
                        told += length.map_or(0.0, |l| l.as_secs_f64());
                    })
                    .unwrap_or_else(|f| panic!("{id}: {}", f.why));
                let played = first.expect("a sound").elapsed().as_secs_f64();
                // Piper (kk) varies its pace from one synthesis to the next; Supertonic does not.
                let allowed = if lang == "kk" { 0.15 * made } else { 0.05 };
                let ok = (told - made).abs() <= allowed && played >= told - 0.05;
                failed |= !ok;
                println!("{} {lang} {sentences} sentence(s): made {made:.2} s, played {told:.2} s, reading ended {played:.2} s after the first sound", if ok { "ok  " } else { "FAIL" });
            }
        }
        assert!(!failed, "a reading did not sound whole");
    }

    fn measure(folder: &Path) {
        std::env::set_var("AISANA_TTS_SILENT", "1");
        println!("| voice | first sound, short p50 (max) | whole short answer p50 (max) | sample: first sound | sample: whole | load | memory while speaking | after 2 min 10 s |");
        println!("|---|---|---|---|---|---|---|---|");
        for (label, lang) in [("ru F5", "ru"), ("en F5", "en"), ("de F5", "de"), ("ar F5", "ar"), ("kk issai Raya", "kk"), ("en Heart", "en")] {
            let heart = label.contains("Heart");
            let voices = piper(folder, heart);
            let id = voices.voice_for(lang).expect("the voice is installed");
            let sample = SAMPLES.iter().find(|s| s.0 == lang).unwrap().1;
            let first_of = |text: &str| -> (u128, u128) {
                let began = Instant::now();
                let mut first = None;
                voices.read(&id, text, 1.05, &|| true, &mut |_| {
                    first.get_or_insert_with(|| began.elapsed().as_millis());
                }).unwrap_or_else(|f| panic!("{id}: {}", f.why));
                (first.expect("a sound"), began.elapsed().as_millis())
            };
            let cold = first_of(replies(lang)[0]).0;
            let peak = Arc::new(AtomicU64::new(0));
            let over = Arc::new(AtomicBool::new(false));
            let watcher = {
                let (peak, over) = (peak.clone(), over.clone());
                std::thread::spawn(move || {
                    while !over.load(Ordering::SeqCst) {
                        peak.fetch_max(workers().0, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(200));
                    }
                })
            };
            for text in &replies(lang)[..3] {
                first_of(text);
            }
            let firsts: Vec<u128> = replies(lang).iter().map(|text| first_of(text).0).collect();
            let sample_first = first_of(sample).0;
            over.store(true, Ordering::SeqCst);
            watcher.join().unwrap();
            // What the worker takes to make the whole answer, without playing it.
            let mut say = voices.renderer(&id, 1.05).unwrap();
            say(replies(lang)[0]).unwrap();
            let fulls: Vec<u128> = replies(lang)
                .iter()
                .map(|text| {
                    let t = Instant::now();
                    say(text).unwrap();
                    t.elapsed().as_millis()
                })
                .collect();
            let t = Instant::now();
            say(sample).unwrap();
            let sample_full = t.elapsed().as_millis();
            drop(say);
            let after = if label == "ru F5" || heart || lang == "kk" {
                first_of(replies(lang)[0]);
                std::thread::sleep(Duration::from_secs(130));
                match workers() {
                    (_, 0) => "0 MB (the process has ended)".to_string(),
                    (mb, n) => format!("{mb} MB, {n} processes"),
                }
            } else {
                "—".to_string()
            };
            voices.unload();
            println!(
                "| {label} | {} ms ({}) | {} ms ({}) | {sample_first} ms | {sample_full} ms | {cold} ms | {} MB | {after} |",
                median(firsts.clone()), firsts.iter().max().unwrap(), median(fulls.clone()), fulls.iter().max().unwrap(), peak.load(Ordering::SeqCst)
            );
        }
    }
}
