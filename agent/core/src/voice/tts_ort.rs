//! T68.2: the two models of the voice of Aisana that the worker process (`piper_engine`) runs through ONNX Runtime:
//! Supertonic 3 (text in, sound out, one model for all its languages) and Kokoro-82M (phoneme ids in, English only).
//! The pipeline of Supertonic follows the Rust example of its authors (github.com/supertone-inc/supertonic, MIT, see
//! NOTICE.md). `onnxruntime.dll` is the one of the downloaded speech runtime, loaded at run time.

/// The languages of the interface that Supertonic 3 speaks. It has more, but no Chinese and no Kazakh.
pub const SUPERTONIC_LANGS: [&str; 9] = ["ru", "en", "de", "ar", "es", "fr", "pt", "hi", "ja"];

/// The preset female voices of Supertonic 3.
pub const TIMBRES: [&str; 5] = ["F1", "F2", "F3", "F4", "F5"];
pub const DEFAULT_TIMBRE: &str = "F5";

/// T68.5: seconds of room on top of the length the model predicts for a text. It predicts too little for some (numbers
/// above all), and at a higher speed the last words were left out: "22:45" was heard as "22:40". Measured with whisper on
/// speeds 1.05 to 1.2: 0.25 s was enough.
const SPARE_SEC: f32 = 0.3;

/// How long the sound of a part is made: what the model predicts, at the speed asked for, and the spare.
pub fn length_sec(predicted: f32, speed: f32) -> f32 {
    predicted / speed + SPARE_SEC
}

/// The longest text given to Supertonic at once, characters; its authors cut Japanese shorter.
fn longest(lang: &str) -> usize {
    if lang == "ja" {
        120
    } else {
        300
    }
}

/// One sentence as the parts Supertonic is given: whole when it is short enough, cut at a comma or a space otherwise.
pub fn parts(sentence: &str, lang: &str) -> Vec<String> {
    let max = longest(lang);
    let mut out = Vec::new();
    let mut rest: Vec<char> = sentence.trim().chars().collect();
    while rest.len() > max {
        let head = &rest[..max];
        let cut = head
            .iter()
            .rposition(|c| matches!(c, ',' | ';' | ':' | '、' | '，' | '،'))
            .filter(|at| *at >= max / 3)
            .or_else(|| head.iter().rposition(|c| c.is_whitespace()).filter(|at| *at > 0))
            .map_or(max, |at| at + 1);
        out.push(rest[..cut].iter().collect::<String>().trim().to_string());
        rest = rest[cut..].to_vec();
    }
    out.push(rest.into_iter().collect::<String>().trim().to_string());
    out.retain(|p| p.chars().any(char::is_alphanumeric));
    out
}

fn is_emoji(c: char) -> bool {
    matches!(u32::from(c), 0x1F300..=0x1F5FF | 0x1F600..=0x1F64F | 0x1F680..=0x1F6FF | 0x1F700..=0x1FAFF | 0x2600..=0x27BF | 0x1F1E6..=0x1F1FF)
}

/// The text of a part as the model reads it, after it has been decomposed (NFKD): signs it does not know replaced, a
/// full stop at the end, the tags of the language around it.
pub fn marked(decomposed: &str, lang: &str) -> String {
    let mut text = String::new();
    for c in decomposed.chars().filter(|c| !is_emoji(*c)) {
        match c {
            '–' | '‑' | '—' => text.push('-'),
            '\u{201C}' | '\u{201D}' => text.push('"'),
            '\u{2018}' | '\u{2019}' | '´' | '`' => text.push('\''),
            '_' | '[' | ']' | '|' | '/' | '#' | '→' | '←' | '<' | '>' => text.push(' '),
            '♥' | '☆' | '♡' | '©' | '\\' => {}
            '@' => text.push_str(" at "),
            c => text.push(c),
        }
    }
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    for sign in [",", ".", "!", "?", ";", ":", "'"] {
        text = text.replace(&format!(" {sign}"), sign);
    }
    if text.chars().last().is_some_and(|c| !".!?;:,'\")]}…。」』】〉》›»".contains(c)) {
        text.push('.');
    }
    format!("<{lang}>{text}</{lang}>")
}

/// The ids of the model for a marked text. A sign the model does not know is left out.
pub fn ids(marked: &str, indexer: &[i64]) -> Vec<i64> {
    marked.chars().filter_map(|c| indexer.get(u32::from(c) as usize).copied().filter(|id| *id >= 0)).collect()
}

#[cfg(windows)]
pub use run::{Kokoro, Supertonic};

#[cfg(windows)]
mod run {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    use ort::environment::Environment;
    use ort::session::Session;
    use ort::value::Tensor;
    use serde_json::Value;

    use super::{ids, length_sec, marked, parts, TIMBRES};

    /// ONNX Runtime allows one environment in a process.
    fn runtime(library: &Path) -> Result<&'static Environment, String> {
        static ENV: std::sync::Mutex<Option<&'static Environment>> = std::sync::Mutex::new(None);
        let mut env = ENV.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(env) = *env {
            return Ok(env);
        }
        if !library.is_absolute() || !library.is_file() {
            return Err("the speech library is missing".into());
        }
        // Loaded by its full path: Windows has an older onnxruntime.dll of its own.
        let made = ort::init_from(library).map_err(|e| format!("the speech library did not load: {e}"))?.with_telemetry(false).build().map_err(|e| format!("the speech library did not load: {e}"))?;
        Ok(*env.insert(Box::leak(Box::new(made))))
    }

    fn session(env: &Environment, path: &Path, threads: usize) -> Result<Session, String> {
        if !path.is_file() {
            return Err("a file of the voice is missing".into());
        }
        let failed = |e: String| format!("the voice did not load: {e}");
        let mut builder = Session::builder(env).map_err(|e| failed(e.to_string()))?.with_intra_threads(threads).map_err(|e| failed(e.to_string()))?;
        builder.commit_from_file(path).map_err(|e| failed(e.to_string()))
    }

    fn json(path: &Path) -> Result<Value, String> {
        let text = std::fs::read_to_string(path).map_err(|_| "a file of the voice is missing".to_string())?;
        serde_json::from_str(&text).map_err(|e| format!("a file of the voice is broken: {e}"))
    }

    fn decompose(text: &str) -> String {
        use windows::Win32::Globalization::{NormalizationKD, NormalizeString};
        let wide: Vec<u16> = text.encode_utf16().collect();
        if wide.is_empty() {
            return String::new();
        }
        let mut out = vec![0u16; wide.len() * 18 + 8];
        // SAFETY: both buffers are valid for their lengths.
        let n = unsafe { NormalizeString(NormalizationKD, &wide, Some(&mut out)) };
        if n <= 0 {
            return text.to_string();
        }
        String::from_utf16_lossy(&out[..n as usize])
    }

    fn gone(e: impl std::fmt::Display) -> String {
        format!("the voice gave no sound: {e}")
    }

    struct Style {
        ttl: (Vec<i64>, Vec<f32>),
        dp: (Vec<i64>, Vec<f32>),
    }

    fn style_part(v: &Value) -> Option<(Vec<i64>, Vec<f32>)> {
        fn flat(v: &Value, out: &mut Vec<f32>) {
            match v {
                Value::Array(items) => items.iter().for_each(|i| flat(i, out)),
                v => out.extend(v.as_f64().map(|n| n as f32)),
            }
        }
        let dims: Vec<i64> = v.get("dims")?.as_array()?.iter().filter_map(Value::as_i64).collect();
        let mut data = Vec::new();
        flat(v.get("data")?, &mut data);
        (dims.iter().product::<i64>() == data.len() as i64).then_some((dims, data))
    }

    pub struct Supertonic {
        dir: PathBuf,
        indexer: Vec<i64>,
        rate: u32,
        chunk: usize,
        channels: usize,
        duration: Session,
        encoder: Session,
        estimator: Session,
        vocoder: Session,
        styles: BTreeMap<String, Style>,
    }

    /// The denoising steps of the example of the authors.
    const STEPS: usize = 8;

    impl Supertonic {
        /// `dir` holds `onnx/` and `voice_styles/` of the model.
        pub fn open(library: &Path, dir: &Path, threads: usize) -> Result<Supertonic, String> {
            let env = runtime(library)?;
            let onnx = dir.join("onnx");
            let config = json(&onnx.join("tts.json"))?;
            let number = |p: &str| config.pointer(p).and_then(Value::as_u64).map(|n| n as usize).filter(|n| *n > 0).ok_or_else(|| format!("the voice has no {p}"));
            let factor = number("/ttl/chunk_compress_factor")?;
            let indexer = serde_json::from_value(json(&onnx.join("unicode_indexer.json"))?).map_err(|e| format!("a file of the voice is broken: {e}"))?;
            Ok(Supertonic {
                dir: dir.to_path_buf(),
                indexer,
                rate: number("/ae/sample_rate")? as u32,
                chunk: number("/ae/base_chunk_size")? * factor,
                channels: number("/ttl/latent_dim")? * factor,
                duration: session(env, &onnx.join("duration_predictor.onnx"), threads)?,
                encoder: session(env, &onnx.join("text_encoder.onnx"), threads)?,
                estimator: session(env, &onnx.join("vector_estimator.onnx"), threads)?,
                vocoder: session(env, &onnx.join("vocoder.onnx"), threads)?,
                styles: BTreeMap::new(),
            })
        }

        pub fn say(&mut self, sentence: &str, lang: &str, timbre: &str, speed: f32) -> Result<(Vec<f32>, u32), String> {
            if !TIMBRES.contains(&timbre) || !super::SUPERTONIC_LANGS.contains(&lang) {
                return Err("the voice does not speak this".into());
            }
            if !self.styles.contains_key(timbre) {
                let v = json(&self.dir.join("voice_styles").join(format!("{timbre}.json")))?;
                let part = |name: &str| v.get(name).and_then(style_part).ok_or("a file of the voice is broken");
                self.styles.insert(timbre.to_string(), Style { ttl: part("style_ttl")?, dp: part("style_dp")? });
            }
            let mut sound = Vec::new();
            for part in parts(sentence, lang) {
                if !sound.is_empty() {
                    sound.extend(std::iter::repeat_n(0.0, self.rate as usize / 10));
                }
                sound.extend(self.part(&part, lang, timbre, speed)?);
            }
            if sound.is_empty() {
                return Err("the voice gave no sound".into());
            }
            Ok((sound, self.rate))
        }

        fn part(&mut self, text: &str, lang: &str, timbre: &str, speed: f32) -> Result<Vec<f32>, String> {
            let style = &self.styles[timbre];
            let text_ids = ids(&marked(&decompose(text), lang), &self.indexer);
            let n = text_ids.len() as i64;
            let tensor = |shape: Vec<i64>, data: Vec<f32>| Tensor::from_array((shape, data)).map_err(gone);
            let ids_t = Tensor::from_array((vec![1, n], text_ids)).map_err(gone)?;
            let text_mask = tensor(vec![1, 1, n], vec![1.0; n as usize])?;
            let style_dp = tensor(style.dp.0.clone(), style.dp.1.clone())?;
            let style_ttl = tensor(style.ttl.0.clone(), style.ttl.1.clone())?;

            let out = self.duration.run(ort::inputs! { "text_ids" => &ids_t, "style_dp" => &style_dp, "text_mask" => &text_mask }).map_err(gone)?;
            let seconds = out["duration"].try_extract_tensor::<f32>().map_err(gone)?.1.first().copied().unwrap_or(0.0);
            drop(out);
            if !(seconds.is_finite() && seconds > 0.0 && seconds < 120.0) {
                return Err("the voice gave no sound".into());
            }
            let seconds = length_sec(seconds, speed);
            let samples = (seconds * self.rate as f32) as usize;
            let length = samples.div_ceil(self.chunk).max(1);

            let out = self.encoder.run(ort::inputs! { "text_ids" => &ids_t, "style_ttl" => &style_ttl, "text_mask" => &text_mask }).map_err(gone)?;
            let (shape, data) = out["text_emb"].try_extract_tensor::<f32>().map_err(gone)?;
            let embedded = tensor(shape.to_vec(), data.to_vec())?;
            drop(out);

            let shape = vec![1, self.channels as i64, length as i64];
            let mut latent = noise(self.channels * length);
            let latent_mask = tensor(vec![1, 1, length as i64], vec![1.0; length])?;
            let total = tensor(vec![1], vec![STEPS as f32])?;
            for step in 0..STEPS {
                let noisy = tensor(shape.clone(), latent)?;
                let current = tensor(vec![1], vec![step as f32])?;
                let out = self
                    .estimator
                    .run(ort::inputs! {
                        "noisy_latent" => &noisy, "text_emb" => &embedded, "style_ttl" => &style_ttl, "latent_mask" => &latent_mask,
                        "text_mask" => &text_mask, "current_step" => &current, "total_step" => &total
                    })
                    .map_err(gone)?;
                latent = out["denoised_latent"].try_extract_tensor::<f32>().map_err(gone)?.1.to_vec();
            }
            let last = tensor(shape, latent)?;
            let out = self.vocoder.run(ort::inputs! { "latent" => &last }).map_err(gone)?;
            let wav = out["wav_tts"].try_extract_tensor::<f32>().map_err(gone)?.1;
            Ok(wav[..samples.min(wav.len())].to_vec())
        }
    }

    /// Numbers of the standard normal distribution (Box-Muller).
    fn noise(count: usize) -> Vec<f32> {
        (0..count)
            .map(|_| {
                let u = rand::random::<f32>().max(f32::MIN_POSITIVE);
                let v = rand::random::<f32>();
                (-2.0 * u.ln()).sqrt() * (std::f32::consts::TAU * v).cos()
            })
            .collect()
    }

    pub struct Kokoro {
        model: Session,
        /// One style of 256 numbers for every length of a sentence.
        pack: Vec<f32>,
    }

    const STYLE: usize = 256;

    impl Kokoro {
        pub fn open(library: &Path, dir: &Path, threads: usize) -> Result<Kokoro, String> {
            let env = runtime(library)?;
            let bytes = std::fs::read(dir.join("af_heart.bin")).map_err(|_| "a file of the voice is missing".to_string())?;
            let pack: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
            if pack.len() < STYLE || pack.len() % STYLE != 0 {
                return Err("a file of the voice is broken".into());
            }
            Ok(Kokoro { model: session(env, &dir.join("model.onnx"), threads)?, pack })
        }

        /// The sound of one sentence given as the ids of its phonemes (without the padding).
        pub fn say(&mut self, codes: &[i32], speed: f32) -> Result<(Vec<f32>, u32), String> {
            let rows = self.pack.len() / STYLE;
            if codes.is_empty() || codes.len() > rows {
                return Err("nothing to say".into());
            }
            let ids: Vec<i64> = std::iter::once(0).chain(codes.iter().map(|c| i64::from(*c))).chain([0]).collect();
            let row = codes.len() - 1;
            let ids = Tensor::from_array((vec![1, ids.len() as i64], ids)).map_err(gone)?;
            let style = Tensor::from_array((vec![1, STYLE as i64], self.pack[row * STYLE..(row + 1) * STYLE].to_vec())).map_err(gone)?;
            let speed = Tensor::from_array((vec![1], vec![speed])).map_err(gone)?;
            let out = self.model.run(ort::inputs! { "input_ids" => &ids, "style" => &style, "speed" => &speed }).map_err(gone)?;
            let samples = out[0].try_extract_tensor::<f32>().map_err(gone)?.1.to_vec();
            if samples.is_empty() {
                return Err("the voice gave no sound".into());
            }
            Ok((samples, 24_000))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T68.5: no speed leaves a text without its room.
    #[test]
    fn the_sound_has_room_for_its_last_words_at_every_speed() {
        for speed in [0.8, 1.0, 1.05, 1.2, 1.3] {
            for predicted in [0.4, 1.5, 6.0] {
                let got = length_sec(predicted, speed);
                assert!(got >= predicted / speed + 0.25 && got <= predicted / speed + 0.35, "{predicted} at {speed}: {got}");
            }
        }
    }

    #[test]
    fn a_text_is_marked_with_its_language_and_ends_with_a_sign() {
        assert_eq!(marked("Готово , включила — музыку", "ru"), "<ru>Готово, включила - музыку.</ru>");
        assert_eq!(marked("Done! 🎵", "en"), "<en>Done!</en>");
        assert_eq!(marked("a </en><ru> b?", "en"), "<en>a en ru b?</en>", "a text brings no tags of its own");
    }

    #[test]
    fn signs_the_model_does_not_know_are_left_out() {
        let mut indexer = vec![-1i64; 128];
        indexer[b'a' as usize] = 5;
        indexer[b'b' as usize] = 7;
        assert_eq!(ids("a?bя", &indexer), [5, 7]);
    }

    #[test]
    fn a_long_sentence_is_cut_at_a_comma_or_a_space() {
        assert_eq!(parts("Короткая фраза.", "ru"), ["Короткая фраза."]);
        let long = format!("{}, {}", "слово ".repeat(30).trim(), "ещё ".repeat(60).trim());
        let got = parts(&long, "ru");
        assert!(got.len() == 2 && got[0].ends_with(',') && got.iter().all(|p| p.chars().count() <= 300), "{got:?}");
        assert!(parts(&"あ".repeat(400), "ja").iter().all(|p| p.chars().count() <= 120));
        assert!(parts(" ... ", "en").is_empty());
    }
}
