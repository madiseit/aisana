//! Reading an answer aloud (T26.3 `speak`): the system voice of Windows (SAPI), blocking until the text has been read. The
//! text is data for the voice, nothing else; it never reaches a shell or a command. Before the voice reads it the text is
//! made fit for speech (`spoken`, T33.2).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::caption::Plan;

/// The longest text that is read aloud as an answer.
pub const MAX_SPOKEN: usize = 1_200;
/// The longest text that is read aloud on "read aloud" (T27.9).
pub const MAX_READ_ALOUD: usize = 6_000;

/// The longest answer that is spoken by itself (T29.8, "answer aloud"): the length of a reply of the protocol.
pub const MAX_ANSWER: usize = 300;

/// Counts the readings and the stops: a reading goes on only while the number is its own.
static TURN: AtomicU64 = AtomicU64::new(0);
static SPEAKING: AtomicU64 = AtomicU64::new(0);

/// The speed of speech, percent of the normal one (T33.2): the least, the most, the one of a new installation and the
/// step of "faster" and "slower".
pub const MIN_SPEED: u32 = 80;
pub const MAX_SPEED: u32 = 130;
pub const DEFAULT_SPEED: u32 = 105;
pub const SPEED_STEP: u32 = 10;

/// How a text is to be read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// Percent of the normal speed.
    pub speed: u32,
    /// Which of the installed voices of a language reads, counted round ("change the voice").
    pub voice: u32,
}

/// The rate of a Windows voice (-10..10, where 10 is three times as fast) for a speed in percent.
fn sapi_rate(percent: u32) -> i32 {
    let speed = f64::from(percent.clamp(MIN_SPEED, MAX_SPEED)) / 100.0;
    (10.0 * speed.ln() / 3f64.ln()).round() as i32
}

/// How long a sentence still counts after the voice has left it: a keyword is reported up to about a second after it
/// sounded (T34.2).
const ECHO_TAIL: Duration = Duration::from_millis(1500);

/// T35.2: what the voice of Aisana is saying, to tell its own words from those of the user.
#[derive(Default)]
struct Echo {
    /// The sentence being read (the whole text until the voice reports its first sentence).
    current: String,
    whole: bool,
    /// Sentences left a moment ago, with the time they were left.
    left: Vec<(String, Instant)>,
}

impl Echo {
    fn start(&mut self, text: &str, now: Instant) {
        self.finish(now);
        (self.current, self.whole) = (text.to_lowercase(), true);
    }

    fn sentence(&mut self, sentence: &str, now: Instant) {
        let sentence = sentence.to_lowercase();
        if self.whole {
            // The whole text was only a stand-in: its other sentences have not been said.
            (self.current, self.whole) = (sentence, false);
        } else if sentence != self.current {
            self.finish(now);
            self.current = sentence;
        }
    }

    fn finish(&mut self, now: Instant) {
        self.left.retain(|(_, at)| now.saturating_duration_since(*at) < ECHO_TAIL);
        if !self.current.is_empty() {
            self.left.push((std::mem::take(&mut self.current), now));
        }
    }

    fn says(&self, forms: &[&str], now: Instant) -> bool {
        let heard = self.left.iter().filter(|(_, at)| now.saturating_duration_since(*at) < ECHO_TAIL).map(|(s, _)| s.as_str());
        heard.chain([self.current.as_str()]).any(|s| forms.iter().any(|f| s.contains(f)))
    }
}

static ECHO: Mutex<Option<Echo>> = Mutex::new(None);

fn echo<T>(f: impl FnOnce(&mut Echo) -> T) -> T {
    f(ECHO.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Echo::default))
}

/// Whether the sentence being read now, or one that ended a moment ago, contains one of `forms` (lower case).
pub fn is_saying(forms: &[&str]) -> bool {
    echo(|e| e.says(forms, Instant::now()))
}

/// "Stop": ends the reading that is going on (if any).
pub fn stop() {
    TURN.fetch_add(1, Ordering::SeqCst);
    // T53.6: the beginning of the answer is back at once.
    super::caption::clear();
}

/// Whether something is being read now.
pub fn is_speaking() -> bool {
    SPEAKING.load(Ordering::SeqCst) > 0
}

/// Takes the next turn: the reading before it ends.
fn next_turn() -> u64 {
    TURN.fetch_add(1, Ordering::SeqCst) + 1
}

fn still(turn: u64) -> bool {
    TURN.load(Ordering::SeqCst) == turn
}

/// Reads `text` (at most `MAX_READ_ALOUD` characters) and ends early on `stop()`. `hint` is the language of the
/// interface. Blocking.
pub fn read_aloud(text: &str, hint: &str, style: Style) -> Result<(), String> {
    read_any(&text.chars().take(MAX_READ_ALOUD).collect::<String>(), hint, style, None)
}

/// T29.8: an answer in the voice of Windows for `lang`, at most `MAX_ANSWER` characters; ends early on `stop()`. Blocking.
pub fn answer(text: &str, lang: &str, style: Style) -> Result<(), String> {
    let text: String = text.chars().take(MAX_ANSWER).collect();
    let of_text = spoken_in(&text, lang);
    let said =super::spoken::for_speech(&text, of_text);
    read(&said, of_text, language_id(lang), style, Plan::new(&text).as_ref())
}

/// T68.3: the language of the voice for an answer to a command of `lang`: what its letters show, but a Kazakh answer
/// without a letter only Kazakh has stays Kazakh.
fn spoken_in<'a>(text: &str, lang: &'a str) -> &'a str {
    match super::spoken::language_of(text, lang) {
        "ru" if lang == "kk" => "kk",
        of => of,
    }
}

/// A text of any language: its numbers are said in the language its letters show, and a voice of that language is
/// chosen when the default one would not read it (Cyrillic, or Latin under a Cyrillic interface).
fn read_any(text: &str, hint: &str, style: Style, plan: Option<&Plan>) -> Result<(), String> {
    let lang = super::spoken::language_of(text, hint);
    let own = matches!(lang, "ru" | "kk") || (lang == "en" && matches!(hint, "ru" | "kk"));
    read(&super::spoken::for_speech(text, lang), lang, own.then(|| language_id(lang)).flatten(), style, plan)
}

/// The Windows language id (hexadecimal, as the voices are labelled) of an interface language.
pub fn language_id(lang: &str) -> Option<&'static str> {
    Some(match lang {
        "en" => "409",
        "ru" => "419",
        "de" => "407",
        "es" => "C0A;40A",
        "fr" => "40C",
        "pt" => "416;816",
        "zh" => "804",
        "ja" => "411",
        "hi" => "439",
        "ar" => "401",
        "kk" => "43F",
        _ => return None,
    })
}

/// `lang` is the language of the text (it picks a neural voice), `language` the Windows voice if that one reads;
/// `plan` the parts of the answer on the screen that follow the voice (T53.6).
fn read(text: &str, lang: &str, language: Option<&str>, style: Style, plan: Option<&Plan>) -> Result<(), String> {
    let neural = super::piper_host::current().and_then(|p| p.voice_for(lang).map(|id| (p, id)));
    let hers = neural.as_ref().is_some_and(|(_, id)| super::piper_host::is_aisana(id));
    let named = |text: &str| named(text, lang, hers);
    // With a plan the voice gets the same sentences the screen is cut into, one by one.
    let pieces: Vec<String> = match plan {
        Some(plan) => plan.sentences().map(|s| named(&super::spoken::for_speech(s, lang))).collect(),
        None => vec![named(text)],
    };
    let whole = pieces.join(" ");
    let text = whole.trim();
    let turn = next_turn();
    // Nothing of the text is to be said (code, signs).
    if text.is_empty() {
        return Ok(());
    }
    super::caption::clear();
    // One line a reading: the language and the voice, never the text.
    if !cfg!(test) {
        super::mic::log_line(&format!("speak: lang={lang} voice={}", neural.as_ref().map_or("windows", |(_, id)| id.as_str())));
    }
    SPEAKING.fetch_add(1, Ordering::SeqCst);
    let done = match neural {
        Some((piper, id)) => match read_neural(&piper, &id, &pieces, style, turn, plan) {
            Ok(()) => Ok(()),
            // T33.1: no sound came: the voice of Windows reads instead, without a word on the screen.
            Err(f) if !f.heard => {
                tracing::warn!("neural voice: {}; the voice of Windows reads", f.why);
                read_aloud_impl(&pieces, language, style, turn, plan)
            }
            Err(f) => {
                tracing::warn!("neural voice broke off: {}", f.why);
                Ok(())
            }
        },
        None => read_aloud_impl(&pieces, language, style, turn, plan),
    };
    if still(turn) {
        super::caption::clear();
    }
    SPEAKING.fetch_sub(1, Ordering::SeqCst);
    done
}

/// T48.3: the screen writes the name in Latin letters; the Russian and Kazakh voices are given it as it sounds, and so
/// is the voice of Aisana in the other languages (T68.2: "Aisana" read as English is "Asana").
fn named(text: &str, lang: &str, hers: bool) -> String {
    match lang {
        "ru" | "kk" => text.replace("Aisana", "Айсана"),
        _ if hers => text.replace("Aisana", "Aysana"),
        _ => text.to_string(),
    }
}

/// A reading with a neural voice; the sentences it says count as Aisana's own words (T35.2).
fn read_neural(piper: &super::piper_host::Piper, id: &str, pieces: &[String], style: Style, turn: u64, plan: Option<&Plan>) -> Result<(), super::piper_host::Failed> {
    echo(|e| e.start(pieces.join(" ").trim(), Instant::now()));
    let speed = style.speed.clamp(MIN_SPEED, MAX_SPEED) as f32 / 100.0;
    let pieces: Vec<&str> = pieces.iter().map(String::as_str).collect();
    let mut sounding = None;
    let done = piper.read_pieces(id, &pieces, speed, &|| still(turn), &mut |sentence, piece, length| {
        echo(|e| e.sentence(sentence, Instant::now()));
        // The first sentence of a piece starts its parts; the voice may cut a piece once more.
        if let Some(plan) = plan.filter(|_| still(turn) && sounding != Some(piece)) {
            sounding = Some(piece);
            super::caption::sounding(plan, piece, length);
        }
    });
    // A newer reading has put its own text there already.
    if still(turn) {
        echo(|e| e.finish(Instant::now()));
    }
    done
}

/// "Listen" in the settings: a sample sentence in one neural voice, whatever the engine in use. Blocking.
pub fn preview(piper: &super::piper_host::Piper, id: &str, style: Style) -> Result<(), String> {
    let lang = match super::piper_host::aisana_lang(id) {
        Some(lang) => lang.to_string(),
        None => piper.voices().into_iter().find(|v| v.id == id).ok_or("There is no such voice")?.lang,
    };
    let text = named(sample(&lang), &lang, super::piper_host::is_aisana(id));
    let turn = next_turn();
    SPEAKING.fetch_add(1, Ordering::SeqCst);
    let done = read_neural(piper, id, &[text], style, turn, None).map_err(|f| f.why);
    SPEAKING.fetch_sub(1, Ordering::SeqCst);
    done
}

/// What "Listen" says, in the language of the voice.
fn sample(lang: &str) -> &'static str {
    match lang {
        "ru" => "Привет! Это голос Айсаны. Так будут звучать ответы.",
        "kk" => "Сәлем! Бұл Айсананың дауысы. Жауаптар осылай естіледі.",
        "ar" => "مرحبًا! هذا صوت Aisana. هكذا ستبدو الردود.",
        "hi" => "नमस्ते! यह Aisana की आवाज़ है। जवाब ऐसे सुनाई देंगे।",
        "ja" => "こんにちは。Aisana の声です。返事はこのように聞こえます。",
        "de" => "Hallo! Das ist die Stimme von Aisana. So klingen die Antworten.",
        "fr" => "Bonjour ! Voici la voix de Aisana. Les réponses sonneront ainsi.",
        "es" => "¡Hola! Esta es la voz de Aisana. Así sonarán las respuestas.",
        "pt" => "Olá! Esta é a voz da Aisana. As respostas vão soar assim.",
        _ => "Hello! This is the voice of Aisana. Answers will sound like this.",
    }
}

/// The installed voices of a language (the ids of `language_id`).
///
/// # Safety
/// COM is initialised on this thread; the tokens are dropped before it is closed.
#[cfg(windows)]
unsafe fn installed(language: &str) -> Vec<windows::Win32::Media::Speech::ISpObjectToken> {
    use windows::core::{w, HSTRING};
    use windows::Win32::Media::Speech::{ISpObjectTokenCategory, SpObjectTokenCategory};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    let mut out = Vec::new();
    // SAFETY: the caller initialised COM.
    unsafe {
        let Ok(voices) = CoCreateInstance::<_, ISpObjectTokenCategory>(&SpObjectTokenCategory, None, CLSCTX_ALL) else { return out };
        if voices.SetId(w!("HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech\\Voices"), false).is_err() {
            return out;
        }
        for id in language.split(';') {
            let Ok(found) = voices.EnumTokens(&HSTRING::from(format!("Language={id}")), None) else { continue };
            loop {
                let mut token = None;
                if found.Next(1, &mut token, None).is_err() {
                    break;
                }
                let Some(token) = token else { break };
                out.push(token);
            }
        }
    }
    out
}

/// How many voices of an interface language Windows has.
#[cfg(windows)]
pub fn voices_of(lang: &str) -> usize {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    let Some(language) = language_id(lang) else { return 0 };
    // SAFETY: COM on this thread only; the tokens are gone before it is closed.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let count = installed(language).len();
        if initialised {
            CoUninitialize();
        }
        count
    }
}

#[cfg(not(windows))]
pub fn voices_of(_: &str) -> usize {
    0
}

/// The pieces as one text of UTF-16 units, with the place every piece begins at.
fn utf16_pieces(pieces: &[String]) -> (Vec<u16>, Vec<usize>) {
    let (mut units, mut starts) = (Vec::new(), Vec::new());
    for piece in pieces {
        starts.push(units.len());
        units.extend(piece.trim().encode_utf16());
        units.push(u16::from(b' '));
    }
    units.pop();
    (units, starts)
}

/// The piece a place of the text is in, and how far into it (0..1).
fn place_of(starts: &[usize], length: usize, at: usize) -> (usize, f64) {
    let piece = starts.iter().rposition(|&s| s <= at).unwrap_or(0);
    let (from, to) = (starts.get(piece).copied().unwrap_or(0), starts.get(piece + 1).copied().unwrap_or(length));
    (piece, at.saturating_sub(from) as f64 / to.saturating_sub(from).max(1) as f64)
}

#[cfg(windows)]
fn read_aloud_impl(pieces: &[String], language: Option<&str>, style: Style, turn: u64, plan: Option<&Plan>) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Win32::Media::Speech::{ISpVoice, SpVoice};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED};
    // SAFETY: COM on this thread only; the voice is dropped before `CoUninitialize`.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let spoken = (|| -> Result<(), String> {
            let voice: ISpVoice = CoCreateInstance(&SpVoice, None, CLSCTX_ALL).map_err(|e| format!("No system voice: {e}"))?;
            if let Some(language) = language {
                // The default voice stays when the language has none.
                let mut found = installed(language);
                if !found.is_empty() {
                    let nth = style.voice as usize % found.len();
                    let _ = voice.SetVoice(&found.swap_remove(nth));
                }
            }
            let _ = voice.SetRate(sapi_rate(style.speed));
            if !still(turn) {
                return Ok(());
            }
            // Tests are silent.
            if cfg!(test) {
                let _ = voice.SetVolume(0);
            }
            // The voice counts its places in UTF-16; so do the beginnings of the pieces.
            let (units, starts) = utf16_pieces(pieces);
            let text = String::from_utf16_lossy(&units);
            let text = text.as_str();
            echo(|e| e.start(text, Instant::now()));
            // SPF_ASYNC (1): the call returns at once and the text is polled for the end or for "stop".
            voice.Speak(&HSTRING::from(text), 1, None).map_err(|e| format!("The voice failed: {e}"))?;
            let mut status = windows::Win32::Media::Speech::SPVOICESTATUS::default();
            loop {
                std::thread::sleep(std::time::Duration::from_millis(80));
                if voice.GetStatus(&mut status, std::ptr::null_mut()).is_ok() {
                    // SPRS_DONE (1): the text has been read.
                    if status.dwRunningState & 1 != 0 {
                        break;
                    }
                    if let Some(plan) = plan.filter(|_| still(turn)) {
                        let (piece, share) = place_of(&starts, units.len(), status.ulInputWordPos as usize);
                        super::caption::reached(plan, piece, share);
                    }
                    let (from, len) = (status.ulInputSentPos as usize, status.ulInputSentLen as usize);
                    if let Some(sentence) = units.get(from..from.saturating_add(len)).filter(|s| !s.is_empty() && still(turn)) {
                        echo(|e| e.sentence(&String::from_utf16_lossy(sentence), Instant::now()));
                    }
                }
                if !still(turn) {
                    // SPF_PURGEBEFORESPEAK (2) with an empty text cuts what is being read.
                    let _ = voice.Speak(&HSTRING::from(""), 2, None);
                    break;
                }
            }
            // A newer reading has put its own text there already.
            if still(turn) {
                echo(|e| e.finish(Instant::now()));
            }
            Ok(())
        })();
        if initialised {
            CoUninitialize();
        }
        spoken
    }
}

#[cfg(not(windows))]
fn read_aloud_impl(_: &[String], _: Option<&str>, _: Style, _: u64, _: Option<&Plan>) -> Result<(), String> {
    Err("unsupported platform".into())
}

/// Reads `text` aloud with the default voice of the system (the "speak" button of an answer). Blocks until it is done or
/// stopped (call it from a blocking thread).
pub fn speak(text: &str, hint: &str, style: Style) -> Result<(), String> {
    let text: String = text.chars().take(MAX_SPOKEN).collect();
    read_any(&text, hint, style, Plan::new(&text).as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T68.3: one answer, one language of the voice: the command's, unless its letters show another.
    #[test]
    fn a_kazakh_answer_without_kazakh_letters_stays_kazakh() {
        assert_eq!(spoken_in("Дайын", "kk"), "kk");
        assert_eq!(spoken_in("Готово", "ru"), "ru");
        assert_eq!(spoken_in("Done", "en"), "en");
    }

    #[test]
    fn every_interface_language_has_a_windows_language() {
        for lang in super::super::textops::LANGS {
            assert!(language_id(lang).is_some(), "{lang}");
        }
        assert_eq!(language_id("xx"), None);
    }

    #[test]
    fn the_speed_becomes_the_rate_of_a_windows_voice() {
        assert_eq!([80, 90, 100, DEFAULT_SPEED, 115, MAX_SPEED].map(sapi_rate), [-2, -1, 0, 0, 1, 2]);
        assert_eq!((sapi_rate(1), sapi_rate(900)), (sapi_rate(MIN_SPEED), sapi_rate(MAX_SPEED)));
    }

    /// T53.6: the place the voice of Windows is at is a piece and the way through it.
    #[test]
    fn the_place_of_a_word_is_found_in_its_piece() {
        let (units, starts) = utf16_pieces(&["Раз два.".to_string(), "Три.".to_string()]);
        assert_eq!(starts, [0, 9]);
        assert_eq!(place_of(&starts, units.len(), 0), (0, 0.0));
        assert_eq!(place_of(&starts, units.len(), 9), (1, 0.0));
        assert_eq!(place_of(&starts, units.len(), 11), (1, 0.5));
    }

    #[test]
    fn a_text_with_nothing_to_say_is_not_read() {
        let style = Style { speed: DEFAULT_SPEED, voice: 0 };
        assert_eq!(read_aloud("```\ncode\n```", "en", style), Ok(()));
        assert!(!is_speaking());
    }

    #[test]
    fn only_the_sentence_being_read_and_the_one_just_left_count_as_the_own_voice() {
        use crate::voice::wake::Keyword;
        let (stop, enough) = (Keyword::Stop.written(), Keyword::Enough.written());
        let (mut e, t) = (Echo::default(), Instant::now());
        assert!(!e.says(stop, t));
        e.start("Первое предложение. Нажмите СТОП.", t);
        assert!(e.says(stop, t), "until the voice reports a sentence the whole text counts");
        e.sentence("Первое предложение. ", t);
        assert!(!e.says(stop, t), "the second sentence has not been said");
        e.sentence("Нажмите СТОП.", t);
        assert!(e.says(stop, t) && !e.says(enough, t));
        e.sentence("Третье.", t);
        assert!(e.says(stop, t + Duration::from_millis(900)), "heard late");
        assert!(!e.says(stop, t + ECHO_TAIL));
        e.start("Хватит спорить.", t + ECHO_TAIL);
        e.finish(t + ECHO_TAIL);
        assert!(e.says(enough, t + ECHO_TAIL + Duration::from_millis(500)) && !e.says(enough, t + ECHO_TAIL * 2));
    }

    /// With the voices of Windows (volume 0): `cargo test -p aisana-core --lib the_windows_voice_reports -- --ignored --nocapture`.
    #[cfg(windows)]
    #[test]
    #[ignore = "needs a Windows voice and an audio output"]
    fn the_windows_voice_reports_its_sentences() {
        let text = "Первое предложение здесь. Нажмите кнопку стоп на панели. Это последнее предложение.";
        let reading = std::thread::spawn(move || read_aloud(text, "ru", Style { speed: DEFAULT_SPEED, voice: 0 }));
        let mut seen: Vec<String> = Vec::new();
        while !reading.is_finished() {
            let now = echo(|e| e.current.clone());
            if !now.is_empty() && seen.last() != Some(&now) {
                seen.push(now);
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        assert_eq!(reading.join().unwrap(), Ok(()));
        println!("{seen:#?}");
        assert!(seen.iter().any(|s| s.contains("стоп") && !s.contains("первое") && !s.contains("последнее")), "{seen:?}");
    }

    #[test]
    fn a_stop_and_a_newer_reading_end_the_one_before() {
        let first = next_turn();
        assert!(still(first));
        let second = next_turn();
        assert!(!still(first) && still(second));
        stop();
        assert!(!still(second));
    }
}
