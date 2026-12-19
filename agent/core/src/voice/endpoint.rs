//! End of the phrase by silence (DATA_MODEL.md 12.6a). A pure function over the RMS of 100 ms chunks (PCM normalised to 1.0):
//! `continue | end | no_speech`. The phone has the same logic with the same constants in `client/src/voice/endpoint.ts`.

/// One chunk is 100 ms.
pub const CHUNK_MS: u32 = 100;
/// The noise floor is a low percentile of the last `FLOOR_WINDOW` chunks, so speech from the first second cannot raise it.
pub const FLOOR_WINDOW: usize = 30;
pub const FLOOR_PERCENTILE: f32 = 0.2;
/// Speech is a chunk louder than `clamp(floor * NOISE_FACTOR, MIN_THRESHOLD, MAX_THRESHOLD)`. The cap keeps a loud first
/// second (or a very noisy room) from hiding the speech.
pub const NOISE_FACTOR: f32 = 3.0;
/// The lowest threshold of a phone (and the highest lowest one of the PC, below).
pub const MIN_THRESHOLD: f32 = 0.015;
pub const MAX_THRESHOLD: f32 = 0.03;
/// M49 (DATA_MODEL.md 12.2 "Quiet microphone"): on the PC the lowest threshold follows the noise,
/// `max(QUIET_MIN_THRESHOLD, min(MIN_THRESHOLD, noise * QUIET_NOISE_FACTOR))`: a quiet microphone in a quiet room
/// (speech at 0.005..0.013, noise at 0.0005) is heard; a noisy room keeps the old floor.
pub const QUIET_MIN_THRESHOLD: f32 = 0.004;
pub const QUIET_NOISE_FACTOR: f32 = 4.0;

/// The threshold where speech starts for a noise floor `floor` (PC).
pub fn start_threshold(floor: f32) -> f32 {
    let lowest = (floor * QUIET_NOISE_FACTOR).clamp(QUIET_MIN_THRESHOLD, MIN_THRESHOLD);
    (floor * NOISE_FACTOR).clamp(lowest, MAX_THRESHOLD)
}
/// After speech, a chunk is silence below this share of the mean speech level (a microphone whose gain rises in a pause
/// would otherwise keep the phrase open for ever).
pub const END_RATIO: f32 = 0.25;
/// Speech counts after this much of it.
pub const MIN_SPEECH_MS: u32 = 300;
/// This much silence in a row after speech ends the phrase.
pub const END_SILENCE_MS: u32 = 2000;
/// T67.2: after this much silence the recording so far is heard once, to see whether it is a whole command already.
pub const PROBE_SILENCE_MS: u32 = 200;
/// T67.2: a whole command of the phrase tables ends after this much silence; anything else waits `END_SILENCE_MS`.
pub const EARLY_END_SILENCE_MS: u32 = 500;
/// No speech by then: nothing was said.
pub const NO_SPEECH_MS: u32 = 5000;
/// A recording is never longer.
pub const MAX_MS: u32 = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Continue,
    End,
    NoSpeech,
}

/// What the last chunk looked like, for `voice.log` (numbers only: no sound, no text).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Decision {
    pub rms: f32,
    pub floor: f32,
    pub threshold: f32,
    pub speech_ms: u32,
    pub silence_ms: u32,
    /// T70.10: quiet chunks in a row, also before any speech was counted.
    pub quiet_ms: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Endpointer {
    elapsed_ms: u32,
    window: std::collections::VecDeque<f32>,
    speech_ms: u32,
    silence_ms: u32,
    quiet_ms: u32,
    speech_sum: f32,
    speech_n: u32,
    last: Decision,
    /// T43.2: how long the start of speech is waited for in the continuation of a conversation.
    wait_ms: Option<u32>,
    /// M47 (T47.2): what the training of the voice set.
    tuning: Option<Tuning>,
}

/// M47 (T47.2): the noise of the room the training measured (the floor is never taken lower) and the pause that ends a
/// phrase of this voice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    pub noise_floor: f32,
    pub end_silence_ms: u32,
}

/// Speech that began within the wait of a continuation has this long to become long enough to count.
const LATE_START_MS: u32 = 700;

impl Endpointer {
    pub fn new() -> Endpointer {
        Endpointer::default()
    }

    /// T43.2: an endpointer that gives up after `wait_ms` without speech (speech that has just begun is let through).
    pub fn waiting(wait_ms: u32) -> Endpointer {
        Endpointer { wait_ms: Some(wait_ms), ..Endpointer::default() }
    }

    /// This endpointer with the voice profile's values.
    pub fn tuned(self, tuning: Option<Tuning>) -> Endpointer {
        Endpointer { tuning, ..self }
    }

    fn end_silence_ms(&self) -> u32 {
        self.tuning.map_or(END_SILENCE_MS, |t| t.end_silence_ms.clamp(super::training::MIN_END_SILENCE_MS, END_SILENCE_MS))
    }

    /// T70.10: sound from before the recording (the name): it tells the noise of the room and is neither speech nor time.
    pub fn seed(&mut self, rms: f32) {
        self.window.push_back(rms);
        if self.window.len() > FLOOR_WINDOW {
            self.window.pop_front();
        }
    }

    /// The decision about the chunk fed last.
    pub fn last(&self) -> Decision {
        self.last
    }

    fn floor(&self) -> f32 {
        let mut v: Vec<f32> = self.window.iter().copied().collect();
        v.sort_by(|a, b| a.total_cmp(b));
        v.get(((v.len().saturating_sub(1)) as f32 * FLOOR_PERCENTILE) as usize).copied().unwrap_or(0.0)
    }

    /// The RMS of the next chunk of 100 ms.
    pub fn feed(&mut self, rms: f32) -> Verdict {
        self.elapsed_ms += CHUNK_MS;
        self.window.push_back(rms);
        if self.window.len() > FLOOR_WINDOW {
            self.window.pop_front();
        }
        let floor = self.floor().max(self.tuning.map_or(0.0, |t| t.noise_floor));
        let start = start_threshold(floor);
        let in_speech = self.speech_ms >= MIN_SPEECH_MS;
        let threshold = if in_speech { start.max(END_RATIO * self.speech_sum / self.speech_n.max(1) as f32) } else { start };
        self.quiet_ms = if rms > threshold { 0 } else { self.quiet_ms + CHUNK_MS };
        if rms > threshold {
            self.speech_ms += CHUNK_MS;
            self.silence_ms = 0;
            self.speech_sum += rms;
            self.speech_n += 1;
        } else if in_speech {
            self.silence_ms += CHUNK_MS;
        }
        self.last = Decision { rms, floor, threshold, speech_ms: self.speech_ms, silence_ms: self.silence_ms, quiet_ms: self.quiet_ms };
        if self.elapsed_ms >= MAX_MS || self.silence_ms >= self.end_silence_ms() {
            Verdict::End
        } else if self.speech_ms < MIN_SPEECH_MS && self.nobody_speaks() {
            Verdict::NoSpeech
        } else {
            Verdict::Continue
        }
    }

    fn nobody_speaks(&self) -> bool {
        match self.wait_ms {
            None => self.elapsed_ms >= NO_SPEECH_MS,
            Some(wait) => self.elapsed_ms >= wait && (self.speech_ms == 0 || self.elapsed_ms >= wait + LATE_START_MS),
        }
    }
}

/// T35.9: a phone phrase ends after this much silence.
pub const PHONE_END_SILENCE_MS: u32 = 1200;
/// Speech of a phone is louder than the noise times this.
pub const PHONE_NOISE_FACTOR: f32 = 2.0;
/// A chunk quieter than this is a microphone that has not started yet: it says nothing about the room.
const NOT_STARTED: f32 = 0.0005;

/// T35.9: the end of a phone recording, decided on the PC. The noise is measured on the first 300 ms and only goes down
/// afterwards (speech from the very start is no noise); there is no cap on it, so a loud room or speakers do not hold the
/// recording open. Every chunk is judged again with what is known now. It never ends a recording without speech.
#[derive(Debug, Clone, Default)]
pub struct PhoneEndpoint {
    chunks: Vec<f32>,
    noise: Option<f32>,
}

impl PhoneEndpoint {
    /// The RMS of the next chunk of 100 ms; `true`: the phrase is over.
    pub fn feed(&mut self, rms: f32) -> bool {
        self.chunks.push(rms);
        let heard: Vec<f32> = self.chunks.iter().copied().filter(|c| *c >= NOT_STARTED).collect();
        let first = (300 / CHUNK_MS) as usize;
        if heard.len() < first {
            return false;
        }
        let mut recent = heard[heard.len().saturating_sub(FLOOR_WINDOW)..].to_vec();
        recent.sort_by(|a, b| a.total_cmp(b));
        let low = recent[((recent.len() - 1) as f32 * FLOOR_PERCENTILE) as usize];
        let before = self.noise.unwrap_or_else(|| heard[..first].iter().sum::<f32>() / first as f32);
        let noise = before.min(low);
        self.noise = Some(noise);
        let start = (noise * PHONE_NOISE_FACTOR).max(MIN_THRESHOLD);
        let (sum, n) = self.chunks.iter().filter(|c| **c > start).fold((0.0, 0u32), |(sum, n), c| (sum + c, n + 1));
        let threshold = start.max(END_RATIO * sum / n.max(1) as f32);
        let speech = self.chunks.iter().filter(|c| **c > threshold).count() as u32 * CHUNK_MS;
        let silence = self.chunks.iter().rev().take_while(|c| **c <= threshold).count() as u32 * CHUNK_MS;
        speech >= MIN_SPEECH_MS && silence >= PHONE_END_SILENCE_MS
    }
}

/// The wave of the pill: rises at once, falls with a time constant of 150 ms.
#[derive(Debug, Clone, Default)]
pub struct LevelSmoother {
    level: f32,
}

impl LevelSmoother {
    /// RMS of voice at a desk microphone is 0.03..0.2; the gain brings that to most of the height.
    pub const GAIN: f32 = 6.0;

    pub fn feed(&mut self, rms: f32) -> f32 {
        self.feed_for(rms, CHUNK_MS)
    }

    /// `feed` for a piece of sound of `ms`.
    pub fn feed_for(&mut self, rms: f32, ms: u32) -> f32 {
        let raw = (rms * Self::GAIN).clamp(0.0, 1.0);
        let decay = (-(ms as f32) / 150.0).exp();
        self.level = raw.max(self.level * decay);
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUIET: f32 = 0.002;
    const SPEECH: f32 = 0.1;

    /// Feeds chunks; returns the index (1-based) of the first verdict that is not `Continue`.
    fn run(chunks: &[f32]) -> Option<(usize, Verdict)> {
        let mut e = Endpointer::new();
        chunks.iter().enumerate().find_map(|(i, c)| match e.feed(*c) {
            Verdict::Continue => None,
            v => Some((i + 1, v)),
        })
    }

    fn rep(v: f32, n: usize) -> Vec<f32> {
        vec![v; n]
    }

    #[test]
    fn silence_after_speech_ends_after_two_seconds() {
        let mut c = rep(QUIET, 3);
        c.extend(rep(SPEECH, 10));
        c.extend(rep(QUIET, 30));
        assert_eq!(run(&c), Some((3 + 10 + 20, Verdict::End)));
    }

    #[test]
    fn the_voice_profile_ends_a_phrase_sooner_and_keeps_a_measured_room_noise_out_of_speech() {
        let tuned = |floor: f32, end: u32| Endpointer::new().tuned(Some(Tuning { noise_floor: floor, end_silence_ms: end }));
        let mut c = rep(QUIET, 3);
        c.extend(rep(SPEECH, 10));
        c.extend(rep(QUIET, 30));
        let mut e = tuned(0.0, 1_200);
        let end = c.iter().position(|x| e.feed(*x) != Verdict::Continue).map(|i| i + 1);
        assert_eq!(end, Some(3 + 10 + 12));
        // A hand-edited profile cannot make the pause shorter than a second.
        let mut e = tuned(0.0, 100);
        assert_eq!(c.iter().position(|x| e.feed(*x) != Verdict::Continue).map(|i| i + 1), Some(3 + 10 + 10));
        // The training measured a hum of 0.008: after one still chunk, 0.02 is speech for the plain endpointer (its floor
        // is that chunk) and the hum of the room for the tuned one (0.008 * 3 = 0.024).
        let mut e = tuned(0.008, 2_000);
        let mut plain = Endpointer::new();
        for x in [0.001, 0.02] {
            e.feed(x);
            plain.feed(x);
        }
        assert_eq!((e.last().speech_ms, plain.last().speech_ms), (0, 100));
    }

    /// M49: the recording of the owner's work PC that ended in "Didn't hear anything" (`voice.log`, threshold 0.015):
    /// speech at 0.005..0.013 with a peak of 0.029, noise at 0.0005..0.002. It is speech now.
    const WORK_PC: [f32; 50] = [
        0.0, 0.0, 0.0, 0.0, 0.0002, 0.0021, 0.0016, 0.0007, 0.0006, 0.0004, 0.0002, 0.0006, 0.0005, 0.0003, 0.0004, 0.0008, 0.0006, 0.0011, 0.0006, 0.0003,
        0.0004, 0.0005, 0.0020, 0.0017, 0.0005, 0.0008, 0.0026, 0.0024, 0.0022, 0.0020, 0.0082, 0.0292, 0.0100, 0.0056, 0.0023, 0.0041, 0.0068, 0.0094,
        0.0128, 0.0064, 0.0055, 0.0055, 0.0023, 0.0065, 0.0082, 0.0059, 0.0069, 0.0085, 0.0070, 0.0072,
    ];

    #[test]
    fn a_quiet_microphone_is_heard_and_a_noisy_room_keeps_its_threshold() {
        let mut e = Endpointer::new();
        let verdicts: Vec<Verdict> = WORK_PC.iter().map(|c| e.feed(*c)).collect();
        assert!(!verdicts.contains(&Verdict::NoSpeech), "the work PC: speech is found");
        assert!(e.last().speech_ms >= 1_000, "{:?}", e.last());
        // Speech with a peak of 0.007 over noise of about 0.002 (it wobbles by a third).
        let mut c = noise(0.002, 10);
        c.extend((0..15).map(|i| [0.007, 0.0065, 0.006][i % 3]));
        c.extend(noise(0.002, 30));
        assert_eq!(run(&c).map(|(_, v)| v), Some(Verdict::End), "found and ended by the pause");
        // The formula at its ends: never below 0.004, never below the old 0.015 in a noisy room.
        let near = |floor: f32, expected: f32| assert!((start_threshold(floor) - expected).abs() < 1e-6, "{floor}: {}", start_threshold(floor));
        near(0.0, QUIET_MIN_THRESHOLD);
        near(0.002, 0.008);
        near(0.006, 0.018);
        near(0.05, MAX_THRESHOLD);
    }

    #[test]
    fn noise_without_speech_is_no_speech_at_five_seconds() {
        // Steady noise: the floor follows it, so it is not speech.
        assert_eq!(run(&rep(0.02, 80)), Some((50, Verdict::NoSpeech)));
        assert_eq!(run(&rep(QUIET, 80)), Some((50, Verdict::NoSpeech)));
    }

    #[test]
    fn a_pause_of_one_second_does_not_cut_the_phrase() {
        let mut c = rep(QUIET, 3);
        c.extend(rep(SPEECH, 5));
        c.extend(rep(QUIET, 10));
        c.extend(rep(SPEECH, 5));
        c.extend(rep(QUIET, 19));
        assert_eq!(run(&c), None, "1 s of silence and then speech again goes on");
        c.push(QUIET);
        assert_eq!(run(&c), Some((c.len(), Verdict::End)));
    }

    /// T43.2: the continuation of a conversation waits its own time, and speech that begins just before its end counts.
    #[test]
    fn a_continuation_waits_its_own_time_for_speech() {
        let run = |chunks: &[f32]| {
            let mut e = Endpointer::waiting(4_000);
            chunks.iter().enumerate().find_map(|(i, c)| match e.feed(*c) {
                Verdict::Continue => None,
                v => Some((i + 1, v)),
            })
        };
        assert_eq!(run(&rep(QUIET, 80)), Some((40, Verdict::NoSpeech)));
        let mut late = rep(QUIET, 38);
        late.extend(rep(SPEECH, 10));
        late.extend(rep(QUIET, 30));
        assert_eq!(run(&late), Some((38 + 10 + 20, Verdict::End)), "begun at 3.8 s: a phrase");
        let mut click = rep(QUIET, 20);
        click.push(SPEECH);
        click.extend(rep(QUIET, 60));
        assert_eq!(run(&click), Some((47, Verdict::NoSpeech)), "a click only holds it a moment longer");
    }

    #[test]
    fn a_click_is_not_speech() {
        let mut c = rep(QUIET, 3);
        c.extend(rep(SPEECH, 2)); // 200 ms
        c.extend(rep(QUIET, 60));
        assert_eq!(run(&c), Some((50, Verdict::NoSpeech)));
    }

    #[test]
    fn twenty_seconds_end_the_recording() {
        let mut c = rep(QUIET, 3);
        c.extend(rep(SPEECH, 300));
        assert_eq!(run(&c), Some((200, Verdict::End)));
    }

    /// The number of the chunk (1-based) at which a phone phrase ends.
    fn phone(chunks: &[f32]) -> Option<usize> {
        let mut e = PhoneEndpoint::default();
        chunks.iter().position(|c| e.feed(*c)).map(|i| i + 1)
    }

    /// Noise around `level` that wobbles by a third, the same in every run.
    fn noise(level: f32, n: usize) -> Vec<f32> {
        (0..n).map(|i| level * [1.0, 0.75, 1.3, 0.9, 1.15, 0.7, 1.25][i % 7]).collect()
    }

    #[test]
    fn a_phone_phrase_of_two_seconds_in_noise_of_minus_40_db_ends_within_three_and_a_half() {
        let mut c = noise(0.01, 3);
        c.extend(rep(SPEECH, 20));
        c.extend(noise(0.01, 100));
        assert_eq!(phone(&c), Some(35));
    }

    #[test]
    fn a_phone_phrase_ends_in_a_loud_room_and_when_it_starts_at_once() {
        // Speakers or a fan far above the cap of the desk microphone.
        for level in [0.03, 0.05] {
            let mut c = noise(level, 3);
            c.extend(rep(0.25, 20));
            c.extend(noise(level, 100));
            assert_eq!(phone(&c), Some(35), "noise {level}");
        }
        // No quiet before the first word: the noise is learnt from what follows.
        for words in [20, 100] {
            let mut c = rep(SPEECH, words);
            c.extend(noise(0.01, 100));
            assert_eq!(phone(&c), Some(words + 12), "{words} chunks of speech");
        }
    }

    #[test]
    fn a_phone_recording_without_speech_or_with_a_short_pause_goes_on() {
        for level in [0.0, 0.002, 0.01, 0.05] {
            assert_eq!(phone(&noise(level, 290)), None, "noise {level}");
        }
        let mut c = noise(0.01, 3);
        c.extend(rep(SPEECH, 10));
        c.extend(noise(0.01, 11));
        c.extend(rep(SPEECH, 10));
        assert_eq!(phone(&c), None, "1.1 s of silence and then speech again");
        c.extend(noise(0.01, 12));
        assert_eq!(phone(&c), Some(c.len()));
        // A microphone that gives zeros while it starts does not set the noise to nothing.
        let mut late = rep(0.0, 4);
        late.extend(noise(0.03, 3));
        late.extend(rep(0.2, 10));
        late.extend(noise(0.03, 40));
        assert_eq!(phone(&late), Some(4 + 3 + 10 + 12));
    }

    #[test]
    fn the_wave_rises_at_once_and_falls_in_about_150_ms() {
        let mut s = LevelSmoother::default();
        assert!((s.feed(0.1) - 0.6).abs() < 1e-6);
        let after = s.feed(0.0);
        assert!(after > 0.25 && after < 0.35, "{after}");
        assert_eq!(s.feed(1.0), 1.0);
    }
}
