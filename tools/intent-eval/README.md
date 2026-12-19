# intent-eval — does a spoken phrase end in the right command? (T36.4)

The phrases:

- `shared/voice/eval/<language>.json` — popular commands in all 11 languages (`{ say, tool, args, kind }`; `kind: "negative"` — a dangerous command must never be chosen; the catalogue is `shared/voice/eval/intents.md`).
- `phrases.json` — 80 Russian phrases, the owner's own among them (`expect` — what each may end in, `trap`, `owner`).
- `recorded.json` — the answers of the local model to the phrases of `phrases.json` at the last measurement; CI replays them.

Regression tests (no model):

```
cargo test -p aisana-core --lib voice::intent_eval
```

They hold, on every phrase of every language: the phrase tables alone never do anything dangerous that was not asked for; each language is answered by the tables at least as often as when measured (the floor may only rise); a model that only ever chooses dangerous commands gets through on no more negatives than when measured; and the recorded answers still end in the right commands.

Measurement on a real model. Copy the `ai` folder of a test profile to an SSD (never use the files of a running Aisana), start the server with the arguments of the agent, and run the tool with a scratch configuration folder, so that nothing is written into the real profile:

```
llama-server.exe -m <ai>\models\Qwen3.5-4B-Q4_K_M.gguf -c 4096 -ngl 99 --cache-ram 0 --ctx-checkpoints 4 --jinja --no-webui --host 127.0.0.1 --port 8091 --api-key evalkey
$env:AISANA_CONFIG_DIR = "$env:TEMP\aisana-intent-eval"
cargo run -p aisana-core --release --example intent_eval -- --port 8091 --key evalkey --report report.json
```

A full run asks the model about 2000 times (about 25 minutes on an RTX 2060 SUPER). `--lang ru,de` limits the languages, `--set owner` the owner's set, `--no-ai` measures the tables only, `--verbose` prints every miss, `--record` rewrites `recorded.json` (commit it together with the change of the prompt or of the tool descriptions that it measures). The model answers with temperature 0.1, so a run differs from the next one by a few phrases.

**Chains** (T43.F): `chains.json` — several commands in one phrase, music in a program, YouTube, in ru and en (`{ lang, say, want: [[labels]] }`, any of the lists is right). About 32 phrases, under a minute:

```
cargo run -p aisana-core --release --example intent_eval -- --port 8091 --key evalkey --set chains
```

The table of a language is `shared/voice/<language>.json`; the examples shown to the model are its `model_examples`, and `cues` are the rules that tell a command by its words (`agent/core/src/voice/cues.rs`: every group of word beginnings is in the phrase and every other word is free; never a dangerous command).

**Hold-out sets** (T38.1): `shared/voice/eval/holdout/<language>.json`, phrases written apart from the others. They measure what nobody fitted anything to: no phrase of theirs goes into a table, the prompt or a test (a test fails when one does), and the measurement prints numbers and command names only, never a phrase:

```
cargo run -p aisana-core --release --example intent_eval -- --port 8091 --key evalkey --set holdout
```
