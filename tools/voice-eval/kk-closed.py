#!/usr/bin/env python3
"""T64.1: Kazakh commands from a closed list, two ways, measured on saved sounds. A measuring tool only.

  <work>/vosk-venv/Scripts/python tools/voice-eval/kk-closed.py --work <work>

(a) what the current recognizer (kk-ru FastConformer) heard, already saved by bench.mjs in <work>/run, matched to the
    phrase list by the distance of letters and of sounds;
(b) Vosk kz small with a grammar made of the same list.

Sounds: the owner's 20 recordings and 100 synthetic phrases (commands), 100 FLEURS kk phrases (no commands).
The list is made of the templates of shared/voice/kk.json; templates with free text are not part of a closed list.
"""
import argparse
import array
import itertools
import json
import os
import re
import statistics
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
# The programs the list is made for: what a PC would have among its installed ones.
APPS = ["калькулятор", "youtube", "браузер"]
APPS_ACC = ["калькуляторды", "youtube", "браузерді"]
LATIN = [("youtube", "ютуб"), ("discord", "дискорд"), ("spotify", "спотифай"), ("google", "гугл"), ("chrome", "хром"),
         ("wifi", "вайфай"), ("bluetooth", "блютуз"), ("windows", "виндовс"), ("steam", "стим"), ("telegram", "телеграм")]


def norm(text):
    text = text.lower().replace("ё", "е")
    for a, b in LATIN:
        text = text.replace(a, b)
    return " ".join(re.sub(r"[^\w\s]|_", " ", text).split())


# Letters that a recognizer mixes up in Kazakh: one sound for each group.
SOUNDS = str.maketrans({
    "қ": "к", "ғ": "к", "г": "к", "ә": "а", "і": "ы", "и": "ы", "й": "ы", "ң": "н", "ө": "о", "ұ": "у", "ү": "у",
    "һ": "х", "б": "п", "д": "т", "ж": "ш", "щ": "ш", "з": "с", "ц": "с", "в": "ф", "э": "е", "ь": None, "ъ": None,
})


def sounds(text):
    out = text.translate(SOUNDS).replace(" ", "")
    return "".join(c for i, c in enumerate(out) if i == 0 or c != out[i - 1])


def distance(a, b):
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        prev, row[0] = row[0], i
        for j, y in enumerate(b, 1):
            prev, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, prev + (x != y))
    return row[-1]


def closeness(heard, phrase):
    """0 = the same; letters (with spaces left out) and sounds, half each."""
    letters = distance(heard.replace(" ", ""), phrase.replace(" ", "")) / max(len(phrase.replace(" ", "")), 1)
    a, b = sounds(heard), sounds(phrase)
    return 0.5 * letters + 0.5 * distance(a, b) / max(len(b), 1)


def phrase_list():
    table = json.loads((REPO / "shared/voice/kk.json").read_text(encoding="utf-8"))
    verbs = table["verbs"]
    out = {}
    for intent in table["intents"]:
        label = intent["tool"] + json.dumps(intent.get("args", {}), sort_keys=True, ensure_ascii=False)
        for pattern in intent["patterns"]:
            parts = re.split(r"(\{[^}]*\})", pattern)
            choices = []
            for part in parts:
                if part.startswith("{v:"):
                    choices.append(verbs[part[3:-1]])
                elif part == "{app}":
                    choices.append(APPS + APPS_ACC)
                elif part.startswith("{"):
                    break  # free text or a number: not a closed list
                else:
                    choices.append([part])
            else:
                for combo in itertools.product(*choices):
                    text = norm("".join(combo))
                    if text:
                        out.setdefault(text, label)
    return out


def match(heard, phrases, limit, margin):
    """The label of the closest phrase, or None when nothing is close enough or two commands are alike."""
    heard = norm(heard)
    if not heard:
        return None, 1.0
    best = {}
    for phrase, label in phrases.items():
        if abs(len(phrase) - len(heard)) > max(4, len(phrase) // 2):
            continue
        score = closeness(heard, phrase)
        if score < best.get(label, 9):
            best[label] = score
    ranked = sorted(best.items(), key=lambda kv: kv[1])
    if not ranked or ranked[0][1] > limit:
        return None, ranked[0][1] if ranked else 1.0
    if len(ranked) > 1 and ranked[1][1] - ranked[0][1] < margin:
        return None, ranked[0][1]
    return ranked[0][0], ranked[0][1]


def lines(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]


def pcm16(path):
    """Rate and mono 16-bit samples of a PCM16 or float32 WAV."""
    raw = Path(path).read_bytes()
    at, chunks = 12, {}
    while at + 8 <= len(raw):
        size = int.from_bytes(raw[at + 4:at + 8], "little")
        chunks[raw[at:at + 4]] = raw[at + 8:at + 8 + size]
        at += 8 + size + size % 2
    kind, channels = (int.from_bytes(chunks[b"fmt "][i:i + 2], "little") for i in (0, 2))
    rate = int.from_bytes(chunks[b"fmt "][4:8], "little")
    data = chunks[b"data"]
    if kind == 3:
        data = array.array("h", (int(max(-1.0, min(1.0, x)) * 32767) for x in array.array("f", data))).tobytes()
    if channels > 1:
        data = array.array("h", data)[::channels].tobytes()
    return rate, data


def table_row(name, results):
    """results: {set: [(wanted label or None, got label or None)]}."""
    cells = [name]
    for key in ("owner", "synthetic"):
        all_ = results[key]
        listed = [(w, g) for w, g in all_ if w is not None]
        right = sum(1 for w, g in listed if w == g)
        wrong = sum(1 for w, g in all_ if g is not None and g != w)
        cells.append(f"{right}/{len(listed)} ({round(100 * right / max(len(listed), 1))} %), всего {right}/{len(all_)}, не та {wrong}")
    cells.append(f"{sum(1 for _, g in results['none'] if g is not None)}/{len(results['none'])}")
    return "| " + " | ".join(cells) + " |"


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--work", required=True)
    args.add_argument("--only", choices=["a", "b"])
    args = args.parse_args()
    work = Path(args.work)
    phrases = phrase_list()
    print(f"phrases in the list: {len(phrases)}, commands: {len(set(phrases.values()))}")

    owner_said = json.loads((REPO / "tools/voice-eval/record/phrases.json").read_text(encoding="utf-8"))["kk"]
    owner_dir = Path(os.environ["LOCALAPPDATA"]) / "Aisana/voice-eval/owner/kk"
    synthetic = [x for x in json.loads((work / "cmd/list.json").read_text(encoding="utf-8")) if x["lang"] == "kk"]
    fleurs = [x for x in json.loads((work / "fleurs/fleurs.json").read_text(encoding="utf-8")) if x["lang"] == "kk"]
    sets = {
        "owner": [(str(owner_dir / f"{i + 1:02}.wav"), say) for i, say in enumerate(owner_said)],
        "synthetic": [(x["wav"], x["say"]) for x in synthetic],
        "none": [(x["wav"], None) for x in fleurs],
    }
    wanted = {key: [phrases.get(norm(say)) if say else None for _, say in items] for key, items in sets.items()}
    print("in the list: " + ", ".join(f"{k} {sum(1 for w in wanted[k] if w)}/{len(sets[k])}" for k in ("owner", "synthetic")))
    print("\n| Способ | Команды владельца: из списка | Синтетика: из списка | Ложные на некомандной речи |")
    print("|---|---|---|---|")

    if args.only != "b":
        saved = {"owner": "owner", "synthetic": "synthetic", "none": "fleurs"}
        heard = {key: {os.path.basename(r["wav"]) if key == "owner" else r["wav"]: r for r in lines(work / "run" / f"kk-ru-fastconformer-{saved[key]}-kk.jsonl")} for key in sets}
        pick = lambda key, wav: heard[key][os.path.basename(wav) if key == "owner" else wav]
        spent = []
        for limit in (0.0, 0.2, 0.3, 0.4, 0.5):
            results = {}
            for key, items in sets.items():
                results[key] = []
                for (wav, _), want in zip(items, wanted[key]):
                    began = time.perf_counter()
                    got, _score = match(pick(key, wav)["heard"], phrases, limit, 0.04 if limit else 0.0)
                    spent.append((time.perf_counter() - began) * 1000)
                    results[key].append((want, got))
            print(table_row(f"(а) kk-ru + список, порог {limit}", results))
        stt = statistics.median(r["ms"] for r in heard["owner"].values())
        print(f"(а) time: recognition {stt:.0f} ms + matching in Python {statistics.median(spent):.0f} ms (median)")

    if args.only != "a":
        from vosk import KaldiRecognizer, Model, SetLogLevel

        SetLogLevel(-1)
        model_dir = work / "models/t566/vosk-small/x/vosk-model-small-kz-0.42"
        model = Model(str(model_dir))
        grammar = json.dumps(sorted(phrases) + ["[unk]"], ensure_ascii=False)
        heard, spent = {}, []
        for key, items in sets.items():
            heard[key] = []
            for wav, _ in items:
                rate, data = pcm16(wav)
                began = time.perf_counter()
                rec = KaldiRecognizer(model, rate, grammar)
                rec.SetWords(True)
                rec.AcceptWaveform(data)
                got = json.loads(rec.FinalResult())
                spent.append((time.perf_counter() - began) * 1000)
                confidence = statistics.mean(w["conf"] for w in got.get("result", [])) if got.get("result") else 0.0
                heard[key].append((got.get("text", ""), confidence))
        for least in (0.0, 0.7, 0.9, 0.98):
            results = {
                key: [(want, phrases.get(text) if conf >= least else None) for want, (text, conf) in zip(wanted[key], heard[key])]
                for key in sets
            }
            print(table_row(f"(б) Vosk small + грамматика, уверенность ≥ {least}", results))
        size = sum(f.stat().st_size for f in model_dir.rglob("*") if f.is_file()) / 1e6
        print(f"(б) time: {statistics.median(spent):.0f} ms (median, grammar built for each phrase); model {size:.0f} MB unpacked")
        print("(б) owner heard: " + " | ".join(f"{t} {c:.2f}" for t, c in heard["owner"]))


if __name__ == "__main__":
    main()
