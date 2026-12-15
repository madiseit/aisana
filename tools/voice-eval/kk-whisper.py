#!/usr/bin/env python3
"""T64.3: a Kazakh recognizer (saved by bench.mjs) as the source of closed-list commands and of dictation. A measuring tool only.

  python -I tools/voice-eval/kk-whisper.py --work <work> --model whisper-base-kk [--against kk-ru-fastconformer ...]

Reads <work>/run/<model>-{owner,synthetic,fleurs}-kk.jsonl and does what kk-closed.py (a) does with them: the heard text is matched
to the phrase list by letters and sounds. The limit is chosen on one half of the recordings and checked on the other half
(even / odd places of each set), both ways round. Dictation: word error rate on FLEURS kk and on the owner's phrases.
"""
import argparse
import importlib.util
import json
import os
import statistics
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("kkc", HERE / "kk-closed.py")
kkc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(kkc)

GRID = [round(0.05 * i, 2) for i in range(0, 13)]
MARGIN = 0.04


def load(work, model, phrases=None):
    """The three sets of the same recordings: {set: [(wav, said, wanted label, heard text, ms)]}."""
    phrases = phrases or kkc.phrase_list()
    owner_said = json.loads((kkc.REPO / "tools/voice-eval/record/phrases.json").read_text(encoding="utf-8"))["kk"]
    owner_dir = Path(os.environ["LOCALAPPDATA"]) / "Aisana/voice-eval/owner/kk"
    synthetic = [x for x in json.loads((work / "cmd/list.json").read_text(encoding="utf-8")) if x["lang"] == "kk"]
    fleurs = [x for x in json.loads((work / "fleurs/fleurs.json").read_text(encoding="utf-8")) if x["lang"] == "kk"]
    sets = {
        "owner": [(str(owner_dir / f"{i + 1:02}.wav"), say) for i, say in enumerate(owner_said)],
        "synthetic": [(x["wav"], x["say"]) for x in synthetic],
        "fleurs": [(x["wav"], x["text"]) for x in fleurs],
    }
    out = {}
    for key, items in sets.items():
        heard = {}
        for r in kkc.lines(work / "run" / f"{model}-{key}-kk.jsonl"):
            heard[os.path.basename(r["wav"]) if key == "owner" else r["wav"]] = r
        rows = []
        for wav, said in items:
            r = heard[os.path.basename(wav) if key == "owner" else wav]
            want = phrases.get(kkc.norm(said)) if key != "fleurs" else None
            rows.append((wav, said, want, r["heard"], r["ms"]))
        out[key] = rows
    return phrases, out


def rank(phrases, heard):
    """The labels with their best closeness, nearest first. It does not depend on the limit, so it is made once."""
    heard = kkc.norm(heard)
    if not heard:
        return []
    best = {}
    for phrase, label in phrases.items():
        if abs(len(phrase) - len(heard)) > max(4, len(phrase) // 2):
            continue
        s = kkc.closeness(heard, phrase)
        if s < best.get(label, 9):
            best[label] = s
    return sorted(best.items(), key=lambda kv: kv[1])


def decide(ranked, limit, margin):
    """The decision of kk-closed.py match(): the nearest label, or None when it is far or two commands are alike."""
    if not ranked or ranked[0][1] > limit:
        return None
    if len(ranked) > 1 and ranked[1][1] - ranked[0][1] < margin:
        return None
    return ranked[0][0]


def score(sets, ranks, limit, part=None):
    """Counts at `limit` on a part (0 = even places, 1 = odd places, None = all)."""
    c = {"owner_right": 0, "owner_listed": 0, "owner_wrong": 0, "synth_right": 0, "synth_listed": 0, "synth_wrong": 0, "false": 0, "fleurs": 0}
    for key, rows in sets.items():
        for i, (_, _, want, _, _) in enumerate(rows):
            if part is not None and i % 2 != part:
                continue
            got = decide(ranks[(key, i)], limit, MARGIN if limit else 0.0)
            if key == "fleurs":
                c["fleurs"] += 1
                c["false"] += got is not None
                continue
            name = "owner" if key == "owner" else "synth"
            c[f"{name}_listed"] += want is not None
            c[f"{name}_right"] += want is not None and got == want
            c[f"{name}_wrong"] += got is not None and got != want
    return c


def cost(c):
    """What a limit is worth on the part where it is chosen: right answers, a wrong one weighs three."""
    return c["owner_right"] + c["synth_right"] - 3 * (c["owner_wrong"] + c["synth_wrong"] + c["false"])


def cells(c):
    pct = lambda r, n: f"{r}/{n} ({round(100 * r / max(n, 1))} %)"
    return f"{pct(c['owner_right'], c['owner_listed'])} | {c['owner_wrong']} | {pct(c['synth_right'], c['synth_listed'])} | {c['synth_wrong']} | {c['false']}/{c['fleurs']}"


def wer(rows):
    wrong = total = 0
    for _, said, _, heard, _ in rows:
        ref = kkc.norm(said).split()
        wrong += kkc.distance(ref, kkc.norm(heard).split())
        total += len(ref)
    return round(100 * wrong / max(total, 1), 1)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--work", required=True)
    p.add_argument("--model", required=True)
    p.add_argument("--against", nargs="*", default=["kk-ru-fastconformer", "whisper-base", "whisper-small", "whisper-turbo", "vosk-small-kz-0.42"])
    a = p.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    a.against = [m for m in a.against if m != a.model]
    work = Path(a.work)
    phrases, sets = load(work, a.model)
    ranks = {(key, i): rank(phrases, row[3]) for key, rows in sets.items() for i, row in enumerate(rows)}
    print(f"model {a.model}; phrases {len(phrases)}; owner {len(sets['owner'])}, synthetic {len(sets['synthetic'])}, FLEURS {len(sets['fleurs'])}")

    print("\n| Порог (а) | Владелец: из списка | Владелец: не та | Синтетика: из списка | Синтетика: не та | Ложные на FLEURS |")
    print("|---|---|---|---|---|---|")
    for limit in (0.0, 0.3, 0.4):
        print(f"| все записи, {limit} | {cells(score(sets, ranks, limit))} |")
    for chosen_on in (0, 1):
        scored = {l: score(sets, ranks, l, chosen_on) for l in GRID}
        best = max(GRID, key=lambda l: (cost(scored[l]), -l))
        print(f"| порог {best} выбран на части {chosen_on + 1}: на ней | {cells(scored[best])} |")
        print(f"| порог {best} выбран на части {chosen_on + 1}: проверка на части {2 - chosen_on} | {cells(score(sets, ranks, best, 1 - chosen_on))} |")
    for limit in (0.3, 0.4):
        for part in (0, 1):
            print(f"| порог {limit}, часть {part + 1} | {cells(score(sets, ranks, limit, part))} |")

    print("\nDictation (word error rate, raw, percent) and time per phrase:")
    print("| Распознаватель | WER FLEURS kk | WER фразы владельца | мс (медиана, владелец) |")
    print("|---|---|---|---|")
    for model in [a.model] + a.against:
        try:
            _, other = load(work, model, phrases)
        except (FileNotFoundError, KeyError):
            continue
        ms = statistics.median(r[4] for r in other["owner"])
        print(f"| {model} | {wer(other['fleurs'])} | {wer(other['owner'])} | {ms:.0f} |")

    print("\nOwner (said -> heard):")
    for n, (_, said, want, heard, _) in enumerate(sets["owner"]):
        ranked = ranks[("owner", n)]
        got = decide(ranked, 0.3, MARGIN)
        verdict = "none" if got is None else ("same" if got == want else "WRONG")
        print(f"  {said!r} -> {heard!r} | in list: {want is not None} | at 0.3: {verdict} ({ranked[0][1] if ranked else 1.0:.2f})")


if __name__ == "__main__":
    main()
