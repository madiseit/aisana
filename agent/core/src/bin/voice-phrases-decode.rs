//! `voice-phrases-decode <in.m4a|wav> <out.wav>`: a kept sound of the phrase journal as a WAV of 16 kHz (Media Foundation
//! reads what it wrote). Used by `tools/voice-phrases-report --replay`.

use aisana_core::voice::{audio::encode_wav_pcm16, phrases::decode_audio};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output] = args.as_slice() else {
        eprintln!("usage: voice-phrases-decode <in> <out.wav>");
        std::process::exit(2);
    };
    match decode_audio(std::path::Path::new(input)) {
        Ok(pcm) => {
            let samples: Vec<i16> = pcm.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
            if let Err(e) = std::fs::write(output, encode_wav_pcm16(&samples, 16_000)) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
