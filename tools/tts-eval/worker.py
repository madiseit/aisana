"""T68.1: one voice model in a process of its own, like `--vosk-worker` of the agent.

  python worker.py <model: kokoro | kokoro-ru | supertonic3 | piper-raya | piper-iseke | piper-issai> <cpu | cuda> <models folder>

A line of JSON in, lines of JSON out. Request: {"text", "voice", "lang", "wav"?}. The text is made sentence by sentence,
as the agent reads an answer: {"event": "sound"} as soon as the first sentence is ready, {"event": "done"} at the end.
"""

import json
import os
import re
import sys
import time
from pathlib import Path

name, device, root = sys.argv[1], sys.argv[2], Path(sys.argv[3])
began = time.perf_counter()

# Only the protocol goes to stdout; whatever the libraries print goes to stderr.
out = os.fdopen(os.dup(1), "w", encoding="utf-8")
os.dup2(2, 1)
sys.stdin.reconfigure(encoding="utf-8")


def emit(**message):
    out.write(json.dumps(message) + "\n")
    out.flush()


import numpy as np  # noqa: E402
import onnxruntime as ort  # noqa: E402
import soundfile as sf  # noqa: E402

if device == "cuda":
    # cuDNN loads parts of itself by name later: the folders of the pip packages must be on PATH.
    nvidia = Path(ort.__file__).resolve().parents[1] / "nvidia"
    os.environ["PATH"] = os.pathsep.join([*map(str, nvidia.glob("*/bin")), os.environ["PATH"]])
    ort.preload_dlls()
providers = ["CUDAExecutionProvider", "CPUExecutionProvider"] if device == "cuda" else ["CPUExecutionProvider"]
ort.set_default_logger_severity(3)


def session(path):
    s = ort.InferenceSession(str(path), providers=providers)
    if s.get_providers()[0] != providers[0]:
        raise RuntimeError(f"{providers[0]} did not start")
    # A card that fails must be reported, not quietly measured on the processor.
    s.disable_fallback()
    return s


def kokoro_like(folder, phonemize):
    sess = session(folder / "onnx" / "model.onnx")
    vocab = json.loads((root / "kokoro-ru" / "kokoro-config.json").read_text(encoding="utf-8"))["vocab"]
    packs = {}

    def say(text, voice, lang):
        ps = phonemize(text, voice)[:510]
        ids = [vocab[c] for c in ps if c in vocab]
        if voice not in packs:
            packs[voice] = np.fromfile(folder / "voices" / f"{voice}.bin", dtype=np.float32).reshape(510, 256)
        audio = sess.run(None, {
            "input_ids": np.array([[0, *ids, 0]], np.int64),
            "style": packs[voice][max(len(ids) - 1, 0)][None],
            "speed": np.ones(1, np.float32),
        })[0]
        return np.asarray(audio).reshape(-1), 24000

    return say


def load():
    if name == "kokoro":
        from kokoro_onnx.tokenizer import Tokenizer
        tokenizer = Tokenizer()
        return kokoro_like(root / "kokoro", lambda text, voice: tokenizer.phonemize(text, "en-gb" if voice[0] == "b" else "en-us"))
    if name == "kokoro-ru":
        sys.path.insert(0, str(root / "kokoro-ru"))
        from ru_g2p import RuG2P
        g2p = RuG2P()
        return kokoro_like(root / "kokoro-ru", lambda text, voice: g2p(text)[0])
    if name == "supertonic3":
        os.environ["SUPERTONIC_CACHE_DIR"] = str(root / "supertonic3")
        import supertonic.loader
        supertonic.loader.DEFAULT_ONNX_PROVIDERS = providers
        from supertonic import TTS
        tts = TTS(model="supertonic-3", auto_download=True)
        styles = {}

        def say(text, voice, lang):
            if voice not in styles:
                styles[voice] = tts.get_voice_style(voice)
            wav, _ = tts.synthesize(text, voice_style=styles[voice], lang=lang)
            return np.asarray(wav).reshape(-1), tts.sample_rate

        return say
    if name.startswith("piper-"):
        import espeakng_loader
        from phonemizer.backend import EspeakBackend
        from phonemizer.backend.espeak.wrapper import EspeakWrapper
        EspeakWrapper.set_library(espeakng_loader.get_library_path())
        EspeakWrapper.set_data_path(espeakng_loader.get_data_path())
        model = next((root / name).glob("*.onnx"))
        config = json.loads(Path(f"{model}.json").read_text(encoding="utf-8"))
        sess = session(model)
        backend = EspeakBackend(config["espeak"]["voice"], preserve_punctuation=True, with_stress=True, language_switch="remove-flags")
        table = config["phoneme_id_map"]
        inf = config["inference"]

        def say(text, voice, lang):
            ps = backend.phonemize([text], strip=True)[0]
            ids = list(table["^"]) + list(table["_"])
            for c in ps:
                if c in table:
                    ids += list(table[c]) + list(table["_"])
            ids += list(table["$"])
            feeds = {
                "input": np.array([ids], np.int64),
                "input_lengths": np.array([len(ids)], np.int64),
                "scales": np.array([inf["noise_scale"], inf["length_scale"], inf["noise_w"]], np.float32),
            }
            if config.get("num_speakers", 1) > 1:
                feeds["sid"] = np.array([int(voice)], np.int64)
            return sess.run(None, feeds)[0].reshape(-1), config["audio"]["sample_rate"]

        return say
    raise SystemExit(f"unknown model {name}")


try:
    say = load()
except Exception as e:  # the parent reports why this pair of model and device is missing
    emit(event="failed", error=f"{type(e).__name__}: {e}"[:600])
    raise
emit(event="ready", load_ms=round((time.perf_counter() - began) * 1000))

for line in sys.stdin:
    request = json.loads(line)
    t = time.perf_counter()
    parts, rate = [], 24000
    try:
        for sentence in [s for s in re.split(r"(?<=[.!?؟])\s+", request["text"].strip()) if s]:
            samples, rate = say(sentence, request["voice"], request["lang"])
            if not parts:
                emit(event="sound", ms=round((time.perf_counter() - t) * 1000))
            parts += [samples.astype(np.float32), np.zeros(rate // 8, np.float32)]
    except Exception as e:
        emit(event="failed", error=f"{type(e).__name__}: {e}"[:600])
        continue
    took = time.perf_counter() - t
    audio = np.concatenate(parts)
    if request.get("wav"):
        sf.write(request["wav"], np.clip(audio, -1, 1), rate, subtype="PCM_16")
    emit(event="done", ms=round(took * 1000), audio_s=round(len(audio) / rate, 2))
