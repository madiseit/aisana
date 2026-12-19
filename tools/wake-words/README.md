# wake-words — candidates for a new wake word (T45.1)

Measures only: how often a word is heard when nobody said it, and how often it is caught when somebody did, in the same
recognizer, gate and settings as "Aisana" (`wake_eval`). Nothing of the product changes. The result of 2026-12-01 is in
`docs/BLOCKERS.md`.

## What is needed (all in `.tmp\t45`, not in git)

| Folder | What goes in |
|---|---|
| `dl-ru`, `dl-en`, `dl-kk` | `test.tar.gz` of Google FLEURS (CC BY 4.0): `https://huggingface.co/datasets/google/fleurs/resolve/main/data/<ru_ru \| en_us \| kk_kz>/audio/test.tar.gz` |
| `dl-music` | MP3 files of music under a free licence (2026-12-01: 19 tracks by Kevin MacLeod, incompetech.com, CC BY 4.0) |
| `dl-bpe` | `bpe.model` from `lang/` of the wake word model (the revision in `shared/ai/manifest.json`) |
| `wake` | a copy of the folders `runtime-*` and `model-*` of `ai\wake` of a downloaded voice package |

A folder for the voices (anywhere): `ai\tts` and `tools\espeak-ng`, as `piper_say <folder> install <voice id>...` makes
them. The measurement used all 11 voices.

## Run

```powershell
cargo build --release -p aisana-core --example wake_eval --example piper_say
python -m venv $env:TEMP\wake-venv; $py = "$env:TEMP\wake-venv\Scripts\python.exe"
& $py -I -m pip install numpy sentencepiece soundfile miniaudio
& $py -I tools\wake-words\measure.py .tmp\t45 prep
& $py -I tools\wake-words\measure.py .tmp\t45 keywords
& $py -I tools\wake-words\measure.py .tmp\t45 say <voices folder>
& $py -I tools\wake-words\measure.py .tmp\t45 run 8 220    # repeat until it says "done"
& $py -I tools\wake-words\measure.py .tmp\t45 table
```

A single run takes under a minute; all 528 take about an hour on 8 cores. Finished runs are kept in `results`, so the
measurement goes on where it stopped.

## How the words are compared

Every word is written the three ways the Russian model may hear it (the stressed vowel as it is, reduced, hard) and cut
into pieces by the model's own `bpe.model` (for "Aisana" this gives exactly the spellings the product ships). Each word
gets the same three levels (bonus and threshold): careful 2.0 / 0.20, medium 2.0 / 0.12, keen 3.0 / 0.08. `aisana-product`
is what the product ships at "medium". The "stop" words are in every keyword file, as in the product.

## T45.2: traps and the owner's voice

```powershell
& $py -I tools\wake-words\measure.py .tmp\t45 traps <voices folder>   # then `run` measures them too
powershell -ExecutionPolicy Bypass -File tools\wake-words\record.ps1 -Part 1   # 2, 3: 12 phrases each, under a minute
& $py -I tools\wake-words\measure.py .tmp\t45 live .tmp\t45\live
Remove-Item -Recurse -Force .tmp\t45\live, .tmp\t45\live-one        # the recordings go after the measurement
```


## T45.3: Sanila, Sanela, Tenza

```powershell
& $py -I tools\wake-words\measure.py .tmp\t45 keywords
& $py -I tools\wake-words\measure.py .tmp\t45 say <voices folder>      # + the Windows voices (sapi-say.ps1), speeds 0.9 / 1.0 / 1.2
& $py -I tools\wake-words\measure.py .tmp\t45 traps3 <voices folder>
& $py -I tools\wake-words\measure.py .tmp\t45 run 8
& $py -I tools\wake-words\measure.py .tmp\t45 table3
```
