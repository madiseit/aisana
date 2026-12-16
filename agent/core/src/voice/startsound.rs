//! T43.3: the short soft signal that says "I am listening": two sine tones going up (660 Hz, then 880 Hz), 200 ms in all,
//! with smooth edges, at -20 dB of full scale. The sound is worked out here; no file of anybody else. The recording
//! starts with it, so the two tones are taken out of the first moment of what the microphone hears (`Cleaner`).

use std::f32::consts::TAU;

pub const RATE: u32 = 48_000;
pub const TONES_HZ: [f32; 2] = [660.0, 880.0];
/// Each tone.
const TONE_MS: u32 = 100;
pub const LENGTH_MS: u32 = TONE_MS * 2;
/// -20 dB of full scale.
pub const PEAK: f32 = 0.1;
/// Each tone comes and goes over this long.
const FADE_MS: u32 = 25;

/// The signal, mono, 16 bit.
pub fn samples() -> Vec<i16> {
    tones(TONES_HZ)
}

fn tones(hz: [f32; 2]) -> Vec<i16> {
    let (length, fade) = ((RATE * TONE_MS / 1000) as usize, (RATE * FADE_MS / 1000) as usize);
    hz.iter()
        .flat_map(|hz| {
            (0..length).map(move |i| {
                let edge = (i.min(length - 1 - i) as f32 / fade as f32).min(1.0);
                // A raised cosine: no click at either end.
                let envelope = 0.5 - 0.5 * (edge * std::f32::consts::PI).cos();
                ((TAU * hz * i as f32 / RATE as f32).sin() * envelope * PEAK * f32::from(i16::MAX)) as i16
            })
        })
        .collect()
}

/// The signal as a WAV file in memory.
pub fn wav() -> Vec<u8> {
    wav_of(&samples())
}

fn wav_of(samples: &[i16]) -> Vec<u8> {
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut out = Vec::with_capacity(44 + data.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    out
}

/// Plays the signal without waiting for its end.
pub fn play() {
    static WAV: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    play_wav(WAV.get_or_init(wav));
}

/// T65.7: "done" for an answer in a language no voice reads (Kazakh): the two tones coming down.
pub fn play_done() {
    static WAV: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    play_wav(WAV.get_or_init(|| wav_of(&tones([TONES_HZ[1], TONES_HZ[0]]))));
}

#[cfg_attr(not(windows), allow(unused_variables))]
fn play_wav(wav: &'static [u8]) {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
        // SAFETY: with SND_MEMORY the pointer is the WAV file itself; the buffer lives as long as the program, as an
        // asynchronous sound needs.
        let _ = unsafe { PlaySoundW(PCWSTR(wav.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
    }
}

/// The signal may be heard this long after the recording began: its own length, the delay of the speakers and the echo.
pub const CLEAN_MS: u32 = 450;

/// One notch filter (a biquad), narrow around `hz`.
#[derive(Debug, Clone)]
struct Notch {
    b: [f32; 3],
    a: [f32; 2],
    x: [f32; 2],
    y: [f32; 2],
}

impl Notch {
    const Q: f32 = 6.0;

    fn new(hz: f32, rate: u32) -> Notch {
        let w = TAU * hz / rate as f32;
        let alpha = w.sin() / (2.0 * Notch::Q);
        let a0 = 1.0 + alpha;
        let middle = -2.0 * w.cos() / a0;
        Notch { b: [1.0 / a0, middle, 1.0 / a0], a: [middle, (1.0 - alpha) / a0], x: [0.0; 2], y: [0.0; 2] }
    }

    fn step(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1] - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

/// Takes the two tones out of the beginning of a recording; what comes later passes untouched. Speech keeps all but two
/// narrow bands for that moment.
#[derive(Debug, Clone)]
pub struct Cleaner {
    left: usize,
    // Twice each: one pass leaves too much of a tone that is still rising.
    filters: [Notch; 4],
}

impl Cleaner {
    /// For mono samples at `rate`.
    pub fn new(rate: u32) -> Cleaner {
        let [low, high] = TONES_HZ;
        Cleaner { left: (rate * CLEAN_MS / 1000) as usize, filters: [Notch::new(low, rate), Notch::new(low, rate), Notch::new(high, rate), Notch::new(high, rate)] }
    }

    pub fn clean(&mut self, samples: &mut [i16]) {
        for s in samples.iter_mut().take(self.left) {
            let out = self.filters.iter_mut().fold(f32::from(*s), |v, f| f.step(v));
            *s = out.clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
        }
        self.left = self.left.saturating_sub(samples.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(s: &[i16]) -> f32 {
        (s.iter().map(|v| (f32::from(*v) / 32768.0).powi(2)).sum::<f32>() / s.len() as f32).sqrt()
    }

    #[test]
    fn the_signal_is_200_ms_at_minus_20_db_with_soft_edges() {
        let s = samples();
        assert_eq!(s.len() as u32 * 1000 / RATE, LENGTH_MS);
        assert!((180..=220).contains(&LENGTH_MS));
        let peak = s.iter().map(|v| v.unsigned_abs()).max().unwrap();
        let db = 20.0 * (f32::from(peak) / f32::from(i16::MAX)).log10();
        assert!((-20.5..=-19.5).contains(&db), "{db} dB");
        assert!(s[0].unsigned_abs() < 30 && s[s.len() - 1].unsigned_abs() < 30, "no click at the ends");
        // Going up: the second half crosses zero more often than the first.
        let crossings = |half: &[i16]| half.windows(2).filter(|w| (w[0] < 0) != (w[1] < 0)).count();
        let (a, b) = s.split_at(s.len() / 2);
        assert!((125..=137).contains(&crossings(a)), "660 Hz: {}", crossings(a));
        assert!((169..=181).contains(&crossings(b)), "880 Hz: {}", crossings(b));
        let file = wav();
        assert_eq!((&file[0..4], file.len()), (&b"RIFF"[..], 44 + s.len() * 2));
    }

    /// The signal as a 16 kHz microphone hears it, as loud as it was played: after the cleaning it is below what counts
    /// as speech, and the recording after that moment is untouched.
    #[test]
    fn the_signal_is_taken_out_of_the_recording_and_later_sound_stays() {
        let mut heard: Vec<i16> = samples().into_iter().step_by(3).collect();
        assert!(rms(&heard) > 0.05);
        let mut cleaner = Cleaner::new(16_000);
        for chunk in heard.chunks_mut(1600) {
            cleaner.clean(chunk);
            // M49: below the lowest threshold of a quiet microphone in a quiet room, too.
            assert!(rms(chunk) < crate::voice::endpoint::QUIET_MIN_THRESHOLD, "{}", rms(chunk));
        }
        // 450 ms are over: a tone of the same pitch passes as it is.
        let mut silence = vec![0i16; (16_000 * CLEAN_MS / 1000) as usize - heard.len()];
        cleaner.clean(&mut silence);
        let mut later: Vec<i16> = (0..1600).map(|i| ((TAU * 660.0 * i as f32 / 16_000.0).sin() * 3000.0) as i16).collect();
        let before = later.clone();
        cleaner.clean(&mut later);
        assert_eq!(later, before);
    }

    #[test]
    fn a_voice_of_another_pitch_passes_the_cleaning() {
        let mut voice: Vec<i16> = (0..4800).map(|i| ((TAU * 220.0 * i as f32 / 16_000.0).sin() * 3000.0) as i16).collect();
        let before = rms(&voice);
        Cleaner::new(16_000).clean(&mut voice);
        assert!(rms(&voice) > before * 0.9);
    }
}
