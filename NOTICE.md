# Notice

Aisana is licensed under the MIT License (see LICENSE).

Logo © Madi Seit, part of this repository, MIT.

## Acknowledgements

Aisana was designed after studying the projects below. Ideas only, no code copied: not one line of code from any of them is used in Aisana.

| Project | License | Idea taken |
|---|---|---|
| [Macro Deck](https://github.com/Macro-Deck-App/Macro-Deck) | Apache-2.0 (code; name and logo not covered) | The PC runs actions and the device only shows buttons; variables that drive button looks; multi-state buttons; a browser client |
| [Desko](https://github.com/typewriter03/Desko) | Desko Noncommercial License 1.0 (non-commercial) | Collectors write named sections of a shared state; broadcast only when a section changes; a collector publishes 
ull` when its source is absent |
| [OpenDeck](https://github.com/nekename/OpenDeck) | GPL-3.0-or-later | Confirmation that Tauri + Rust suits this class of application; toggle actions with a separate look per state |
| [ODeck](https://github.com/willianrod/ODeck) | MIT | Pairing by a QR code shown on the PC; a minimal action set (launch, hotkeys, media, open URL, pages) |
| [Xenon](https://github.com/marcimastro98/Xenon) | Custom non-commercial (source-available) | Pairing a phone with a code on the home network without an account; stating privacy boundaries in the README |
| [PhoneBox](https://github.com/ersinkoc/phonebox) | MIT | Idea of AI usage limits and phone approvals inspired by PhoneBox (github.com/ersinkoc/phonebox, MIT); no code copied |
| [Bitfocus Companion](https://github.com/bitfocus/companion) | MIT (not verified on the repository page) | "Feedback": a button's look is computed from external state, not from the local press |
| [Nixi](https://heynixi.com) (heynixi) | not applicable (idea only) | Voice control of the PC with a small floating pill and a local model |
| [VoiceOrbs](https://voiceorbs.vercel.app/orbs/particles-orb) | not applicable (idea only) | 3D Fibonacci-sphere particle orb visualization across voice states |
| JARVIS (a voice assistant for Windows) | proprietary (closed license) | Ideas for the list of voice commands only; its code and phrases were not used (the phrases of Aisana are written anew) |

Voice control ideas inspired by Nixi (heynixi); no code copied. llama.cpp and whisper.cpp (MIT), Qwen3.5 (Apache-2.0), Whisper models (MIT) are downloaded at the user's request.

### Ideas under review (M71–M74, 2026-12-19)

Design references only. No code or media incorporated into Aisana.

| Project | Source | Ideas considered |
|---|---|---|
| [NuboBot](https://siteglade.com/NuboBot) | Siteglade [launch film](https://siteglade.com/siteglade/marketing/nubo-film/nubobot-launch.mp4) | Call transcript alongside task results, scheduled and event-driven routines |
| [Opensky](https://github.com/saadkamal/opensky#readme) | MIT, [shopping demo](https://saadkamal.github.io/opensky/demo/shopping.mp4) | Movable voice bar, numbered targets, action preview and approval |
| [Freefall](https://github.com/walidboulanouar/freefall#readme) | MIT, [Directory demo](https://raw.githubusercontent.com/walidboulanouar/freefall/main/assets/freefall-hook-talk-small.gif) | Guide and dry-run modes, per-application notes, interruption and shared tool safeguards |

### M72 screen assistant (2026-12-21)

These projects informed the M72 design. No source code or assets were copied.

| Project | License | Ideas adapted for Aisana |
|---|---|---|
| [Freefall](https://github.com/walidboulanouar/freefall) | [MIT](https://github.com/walidboulanouar/freefall/blob/main/LICENSE) | Preview the next target, rehearse steps without sending input, and stop the task with two presses of Escape. |
| [Opensky](https://github.com/saadkamal/opensky) | [MIT](https://github.com/saadkamal/opensky/blob/main/LICENSE) | Refer to numbered controls by voice, show the proposed action and ask for approval before sensitive steps. |
| [DeskDive](https://github.com/lymvista/DeskDive) | [MIT](https://github.com/lymvista/DeskDive/blob/main/LICENSE-MIT) OR [Apache-2.0](https://github.com/lymvista/DeskDive/blob/main/LICENSE-APACHE) | Pause automation when the user takes control of the mouse or keyboard. Reject synthetic input at the local confirmation prompt. |

## Smart mode (sample, T80.0)

Ideas only, no code copied: [BUA Dive](https://github.com/AliSharjeell/BUADive) (MIT) - a big model of the user's own plan writes a short plan from the elements of the window, and only the changes are sent after it.

Recognition of Russian (downloaded when ru is a language of speech): GigaAM v4 (MIT, (c) 2026 Giga), the int8 export of [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx), file by file from [csukuangfj/sherpa-onnx-nemo-transducer-punct-giga-am-v4-ru-en-2026-11-28](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-transducer-punct-giga-am-v4-ru-en-2026-11-28), revision `963201ca`:

| File | SHA-256 |
|---|---|
| `encoder.int8.onnx` | `fb46dc31e87e4984dae9a2505dceb2cb9bf7b45dc12992dd09425dc0a773ce9d` |
| `decoder.onnx` | `af4b2b18119edd8886f7f1707e425fdf6d33b04fecee10694946c097b75073d2` |
| `joiner.onnx` | `5dd00da87105cefba92ee239a04d6e1fdb8b22c3e8240223aa435da732828aee` |
| `tokens.txt` | `4af4f59269ff664ea6a55838b12fa0cb5e07bd5e019202b4d38b3fbc9275e923` |

## Speech recognition of Russian and Kazakh (downloaded when ru or kk is a language of speech)

| Part | Name | License | SHA-256 |
|---|---|---|---|
| Model | [stt_kk_ru_fastconformer_hybrid_large](https://huggingface.co/nvidia/stt_kk_ru_fastconformer_hybrid_large) by NVIDIA; ONNX int8 CTC export by [OpenVoiceOS](https://huggingface.co/OpenVoiceOS/stt_kk_ru_fastconformer_hybrid_large_onnx), revision `489c2d5b`, `model.int8.onnx` | CC-BY-4.0 | `1d0ca50eee342d8ebfecd39e3ca60c7fd8ea650f0bf860d773d860683e56a1ec` |
| | `vocab.txt` | CC-BY-4.0 | `d296e1a77da9cfd3934dff6bd496b4e5f03850c18a9c528ada96fc749b2b3599` |

The hash is that of the published file; after it is checked, four metadata entries that sherpa-onnx needs are appended on the PC. It runs with the sherpa-onnx runtime of the wake word (below).

## Kazakh commands (downloaded when Kazakh is a language of speech)

Commands in Kazakh are heard by Vosk limited to a closed list of phrases made of the table of Kazakh phrases (D-57). The Vosk code is not copied: the agent loads the published library at run time and calls its C API (`vosk_api.h`). Licenses checked at the sources (alphacephei.com/vosk/models, github.com/alphacep/vosk-api `COPYING`) on 2026-12-15.

| Part | Name | License | SHA-256 |
|---|---|---|---|
| Library | [vosk-api](https://github.com/alphacep/vosk-api) 0.3.45, `vosk-win64-0.3.45.zip` (Alpha Cephei); with `libstdc++-6.dll`, `libgcc_s_seh-1.dll` (GCC Runtime Library Exception) and `libwinpthread-1.dll` (MinGW-w64) | Apache-2.0 | `f1dcc9cca460630f81ea8f71794f69c80bed6556d2a4e6237b5785e1d2dff34b` |
| Model | [vosk-model-small-kz-0.42](https://alphacephei.com/vosk/models) (Alpha Cephei), `vosk-model-small-kz-0.42.zip` (unchanged file, mirrored in the GitHub pre-release `models-kk-1`) | Apache-2.0 | `b6d6bfe6195c866805bd18b1f56723e4d2ba4866e81df1481006d0c5704fda4f` |

## Wake word (downloaded when the user turns it on)

| Part | Name | License | SHA-256 |
|---|---|---|---|
| Model | [alphacep/vosk-model-small-streaming-ru](https://huggingface.co/alphacep/vosk-model-small-streaming-ru), revision `e18123ee` (Alpha Cephei), `encoder.int8.onnx` | Apache-2.0 | `e0db705e94ec35d803b1df4f40cda23d064e1142977c80ab288430b109777a9d` |
| | `decoder.onnx` | Apache-2.0 | `89b3088a9e20e1ef7f2e85ce1a3478afe6a9c4ac57369cabcc4beb8e95328ea0` |
| | `joiner.int8.onnx` | Apache-2.0 | `b55784b071ab7512eab4c7c44e4f5478284ef33c83562cc6a249b972515a31e5` |
| | `tokens.txt` | Apache-2.0 | `93bbbc0bae6b78c0bbb743d4aa9fded3bb5ff3aac5f0200e3a769a5a05e0fdf6` |
| Runtime | [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) 2.0.3, `win-x64-shared-MT-Release-no-tts-lib` (k2-fsa) | Apache-2.0; contains ONNX Runtime (MIT, Microsoft) | `06bfa330d96cba1963fc7f43df1049db785e0662724a15ff8eb8467d3086db16` |

## Voice of Aisana (downloaded when the user asks for it)

Three packages from the release [`tts-models`](https://github.com/madiseit/aisana/releases/tag/tts-models) of this repository, each with its license and a card naming the source and revision. The weights are unmodified; each package is pinned by its SHA-256 in `shared/ai/manifest.json`. They run in a process of their own through the ONNX Runtime (MIT, Microsoft) of the sherpa-onnx runtime below, called with the [`ort`](https://github.com/pykeio/ort) crate (MIT or Apache-2.0).

| Voice | Model | License | SHA-256 of the package |
|---|---|---|---|
| Aisana | [Supertonic 3](https://huggingface.co/Supertone/supertonic-3) by Supertone Inc., revision `3cadd1ee` | OpenRAIL-M (with use restrictions) | `29e2de375f471493bf0e20b47a700994789a7d7636097157e248d83a4b4b66f8` |
| Aisana, Kazakh | [Piper kk_KZ-issai-high](https://huggingface.co/rhasspy/piper-voices/tree/7d1912925c997866f80a3948d2122926c87a6058/kk/kk_KZ/issai/high), trained on [KazakhTTS](https://github.com/IS2AI/Kazakh_TTS) by ISSAI; speaker 3 "Raya" | CC-BY-4.0 | `45b41a227aa239999ded373c486988117dea3e0e1180f7441335f77742f050d4` |
| Heart (English) | [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) by hexgrad, ONNX export by [onnx-community](https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX), revision `1939ad2a`, voice `af_heart`; phonemes from the separate program espeak-ng (below) | Apache-2.0 | `a75f973313b470cfedb92c7a335189897f4c9d3fa03a44356354870ca00cb34e` |

The code that runs Supertonic 3 (`agent/core/src/voice/tts_ort.rs`) is adapted from the Rust example of [supertone-inc/supertonic](https://github.com/supertone-inc/supertonic/tree/main/rust), MIT License, Copyright (c) 2025 Supertone Inc.

## Neural voices of the answers (downloaded when the user asks for a voice)

Speech synthesis: [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) 2.0.3, `win-x64-shared-MT-Release` (k2-fsa), Apache-2.0; contains ONNX Runtime (MIT, Microsoft). SHA-256 `1d2414ac8921f718ba3188782f80475f525a3d82eeb59cef75ceb9360fbf8182`.

**espeak-ng** 1.52.0, **GPL-3.0**, a separate program: the official `espeak-ng.msi` is downloaded from the author's releases (<https://github.com/espeak-ng/espeak-ng/releases/tag/1.52.0>, source in the same repository), unpacked without installing into `%LOCALAPPDATA%\Aisana\tools\espeak-ng\` and run as its own process that turns text into phonemes. Aisana neither links to it nor contains any of its code or data. SHA-256 `7f673c709ea5dd579d3b5ebb98688cc575328a6ab7438d2bc405b88cedaeafb9`.

Voices: [Piper voices](https://huggingface.co/rhasspy/piper-voices), revision `7d191292`. The license is that of the recordings and of the base model the voice was trained from; each file is pinned by its SHA-256 in `shared/ai/manifest.json`. The model gets a few metadata entries appended on the PC so that sherpa-onnx can read it.

| Voice | Language | License | Size, MB | Credit |
|---|---|---|---|---|
| ru_RU-denis-medium | ru | CC0-1.0 | 63 | OHF-Voice voice-datasets (CC0); base model rdh by r-dh (CC0) |
| ru_RU-dmitri-medium | ru | CC-BY-4.0 | 63 | OHF-Voice voice-datasets (CC0); base model hifi_tts_92 from Hi-Fi TTS, reader Cori Samuel (CC BY 4.0) |
| kk_KZ-raya-x_low | kk | CC-BY-4.0 | 28 | Kazakh_TTS dataset by ISSAI, Nazarbayev University (CC BY 4.0) |
| kk_KZ-iseke-x_low | kk | CC-BY-4.0 | 28 | Kazakh_TTS dataset by ISSAI, Nazarbayev University (CC BY 4.0) |
| en_US-joe-medium | en | CC0-1.0 | 63 | OHF-Voice voice-datasets (CC0); base model rdh by r-dh (CC0) |
| en_GB-alba-medium | en | CC-BY-4.0 | 63 | Alba corpus, University of Edinburgh (CC BY 4.0); base model hifi_tts_92 (CC BY 4.0) |
| de_DE-thorsten-medium | de | CC0-1.0 | 63 | Thorsten-Voice by Thorsten Mueller (CC0); base model rdh by r-dh (CC0) |
| fr_FR-siwis-medium | fr | CC-BY-4.0 | 63 | SIWIS French speech database, University of Edinburgh (CC BY 4.0); base model hifi_tts_92 (CC BY 4.0) |
| es_ES-davefx-medium | es | CC0-1.0 | 63 | OHF-Voice voice-datasets (CC0); base model rdh by r-dh (CC0) |
| pt_BR-faber-medium | pt | CC-BY-4.0 | 63 | OHF-Voice voice-datasets (CC0); base model hifi_tts_92 (CC BY 4.0) |
| pt_BR-jeff-medium | pt | CC0-1.0 | 63 | OHF-Voice voice-datasets (CC0); base model rdh by r-dh (CC0) |

## Main dependencies

| Dependency | License |
|---|---|
| Tauri | MIT or Apache-2.0 |
| React | MIT |
| Capacitor | MIT |
| Lucide | ISC |
| Simple Icons (brand logos) | CC0-1.0; the logos are trademarks of their owners |
| axum | MIT |
| enigo | MIT |

Other dependencies keep their own licenses; see `Cargo.lock` and `package-lock.json` for the full list.
