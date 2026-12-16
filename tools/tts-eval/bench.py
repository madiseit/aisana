"""T68.1: times the voice models on this PC and records the samples the owner listens to.

  python bench.py <models folder> <out folder> [model | model:language ...]

Python 3.12 with: onnxruntime-gpu[cuda,cudnn]==1.23.2 numpy soundfile psutil huggingface_hub phonemizer-fork espeakng-loader
misaki ruaccent librosa, and without their dependencies: kokoro-onnx==0.6.1 supertonic==1.3.1.
The models folder holds kokoro/ (onnx/model.onnx, voices/*.bin of onnx-community/Kokoro-82M-v1.0-ONNX), kokoro-ru/ (a
snapshot of zaakirio/kokoro-ru), piper-raya/ piper-iseke/ piper-issai/ (.onnx + .onnx.json of rhasspy/piper-voices);
Supertonic 3 downloads itself into supertonic3/.
"""

import html
import json
import statistics
import subprocess
import sys
import threading
import time
from pathlib import Path

import librosa
import numpy as np
import psutil

root, out = Path(sys.argv[1]), Path(sys.argv[2])
only = set(sys.argv[3:])
out.mkdir(parents=True, exist_ok=True)

SAMPLE = {
    "en": "Done, I turned the music on. Volume is fifty percent.",
    "ru": "Готово, включила музыку. Громкость пятьдесят процентов.",
    "de": "Fertig, ich habe die Musik eingeschaltet. Lautstärke fünfzig Prozent.",
    "ar": "تم، شغّلتُ الموسيقى. مستوى الصوت خمسون بالمئة.",
    "kk": "Дайын, музыканы қостым. Дыбыс деңгейі елу пайыз.",
}
REPLIES = {
    "en": ["Done.", "Volume is fifty percent.", "Opening the calculator.", "It is a quarter past three.", "Paused.", "I did not catch that.",
           "Timer set for ten minutes.", "Next track.", "The sound is off.", "Screenshot saved."],
    "ru": ["Готово.", "Громкость пятьдесят процентов.", "Открываю калькулятор.", "Сейчас четверть четвёртого.", "Поставила на паузу.", "Не расслышала.",
           "Таймер на десять минут.", "Следующий трек.", "Звук выключен.", "Скриншот сохранён."],
    "de": ["Erledigt.", "Lautstärke fünfzig Prozent.", "Ich öffne den Rechner.", "Es ist Viertel nach drei.", "Pausiert.", "Das habe ich nicht verstanden.",
           "Timer auf zehn Minuten.", "Nächster Titel.", "Der Ton ist aus.", "Screenshot gespeichert."],
    "ar": ["تم.", "مستوى الصوت خمسون بالمئة.", "أفتح الآلة الحاسبة.", "الساعة الثالثة والربع.", "تم الإيقاف المؤقت.", "لم أسمع جيدًا.",
           "المؤقت عشر دقائق.", "المقطع التالي.", "الصوت مكتوم.", "تم حفظ لقطة الشاشة."],
    "kk": ["Дайын.", "Дыбыс деңгейі елу пайыз.", "Калькуляторды ашып жатырмын.", "Қазір сағат үштен он бес минут өтті.", "Кідірттім.", "Естімей қалдым.",
           "Таймер он минутқа қойылды.", "Келесі ән.", "Дыбыс өшірулі.", "Скриншот сақталды."],
}
# model -> [(language, voice, which of the runs is timed)]
PLAN = {
    "kokoro": [("en", v, v == "af_heart") for v in ["af_heart", "af_bella", "af_sarah"]],
    "kokoro-ru": [("ru", "sveta", True), ("ru", "masha", False)],
    "supertonic3": [*((lang, f"F{n}", n == 1) for lang in ["ru", "de", "ar"] for n in range(1, 6)),
                    *(("en", f"F{n}", n == 5) for n in range(1, 6))],  # T68.1a: English is timed with F5, the one voice for all
    "piper-raya": [("kk", "0", True)],
    "piper-iseke": [("kk", "0", True)],
    "piper-issai": [("kk", str(n), n == 4) for n in [3, 4, 5, 2]],  # its female speakers: Raya, F1, F2, F3 (0 and 1 are men)
}


class Worker:
    def __init__(self, model, device):
        t = time.perf_counter()
        self.log = open(root / f"worker-{model}-{device}.log", "w", encoding="utf-8")
        self.p = subprocess.Popen([sys.executable, str(Path(__file__).with_name("worker.py")), model, device, str(root)],
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log, text=True, encoding="utf-8")
        first = self.read()
        if first["event"] != "ready":
            raise RuntimeError(first.get("error"))
        self.start_ms = round((time.perf_counter() - t) * 1000)
        # The venv launcher of Windows is a parent of the real interpreter.
        me = psutil.Process(self.p.pid)
        self.procs = [me, *me.children(recursive=True)]
        self.peak, self.over = 0, False
        self.watcher = threading.Thread(target=self.watch)
        self.watcher.start()

    def watch(self):
        while not self.over:
            self.peak = max(self.peak, sum(p.memory_info().rss for p in self.procs if p.is_running()))
            time.sleep(0.05)

    def read(self):
        line = self.p.stdout.readline()
        if not line:
            raise RuntimeError(f"the worker ended, see {self.log.name}")
        return json.loads(line)

    def say(self, text, voice, lang, wav=None):
        t = time.perf_counter()
        self.p.stdin.write(json.dumps({"text": text, "voice": voice, "lang": lang, "wav": wav and str(wav)}) + "\n")
        self.p.stdin.flush()
        first = None
        while True:
            m = self.read()
            if m["event"] == "failed":
                raise RuntimeError(m["error"])
            if m["event"] == "sound":
                first = (time.perf_counter() - t) * 1000
            if m["event"] == "done":
                return first, m["ms"], m["audio_s"]

    def cpu_seconds(self):
        return sum(sum(p.cpu_times()[:2]) for p in self.procs if p.is_running())

    def close(self):
        self.over = True
        self.watcher.join()
        self.p.stdin.close()
        self.p.wait(timeout=30)
        self.log.close()


def gpu_mb():
    r = subprocess.run(["nvidia-smi", "--query-gpu=memory.used", "--format=csv,noheader,nounits"], capture_output=True, text=True)
    return int(r.stdout.split()[0]) if r.returncode == 0 else 0


def pitch(path):
    y, sr = librosa.load(path, sr=16000)
    f0, voiced, _ = librosa.pyin(y, fmin=60, fmax=400, sr=sr)
    f0 = f0[voiced & ~np.isnan(f0)]
    return round(float(np.median(f0))) if len(f0) else 0


results_path = out / "results.json"
results = json.loads(results_path.read_text(encoding="utf-8")) if results_path.exists() else {"runs": {}, "samples": {}}
for model, plan in PLAN.items():
    if only:
        plan = [p for p in plan if model in only or f"{model}:{p[0]}" in only]
    if not plan:
        continue
    for device in ["cpu", "cuda"]:
        before = gpu_mb()
        try:
            w = Worker(model, device)
        except Exception as e:
            print(model, device, "FAILED", e, flush=True)
            for lang in {p[0] for p in plan}:
                results["runs"][f"{model}|{lang}|{device}"] = {"error": str(e)}
            continue
        try:
            if device == "cpu" and model != "piper-iseke":  # iseke is a man: timed, not offered for listening
                for lang, voice, _ in plan:
                    file = f"{lang}-{model}-{voice}.wav"
                    w.say(SAMPLE[lang], voice, lang, out / file)
                    results["samples"][file] = {"lang": lang, "model": model, "voice": voice, "f0": pitch(out / file)}
            for lang, voice, timed in plan:
                if not timed:
                    continue
                for text in REPLIES[lang][:3]:  # warm-up; on the card the first runs pick their kernels
                    w.say(text, voice, lang)
                for text in REPLIES[lang]:
                    w.say(text, voice, lang)
                cpu0, wall0 = w.cpu_seconds(), time.perf_counter()
                rows = [w.say(text, voice, lang) for text in REPLIES[lang]]
                wall = time.perf_counter() - wall0
                firsts, fulls = [r[0] for r in rows], [r[1] for r in rows]
                _, sample_ms, sample_s = w.say(SAMPLE[lang], voice, lang)
                first2, full2, _ = w.say(SAMPLE[lang], voice, lang)
                results["runs"][f"{model}|{lang}|{device}"] = {
                    "start_ms": w.start_ms,
                    "first_p50": round(statistics.median(firsts)), "first_max": round(max(firsts)),
                    "full_p50": round(statistics.median(fulls)), "full_max": round(max(fulls)),
                    "sample_first": round(first2), "sample_full": full2, "sample_audio_s": sample_s,
                    "rtf": round(sum(fulls) / 1000 / sum(r[2] for r in rows), 3),
                    "cores": round((w.cpu_seconds() - cpu0) / wall, 1),
                    "ram_mb": round(w.peak / 1e6), "vram_mb": max(gpu_mb() - before, 0) if device == "cuda" else 0,
                }
                print(model, lang, device, results["runs"][f"{model}|{lang}|{device}"], flush=True)
        except Exception as e:
            print(model, device, "FAILED", e, flush=True)
            for lang in {p[0] for p in plan}:
                results["runs"].setdefault(f"{model}|{lang}|{device}", {"error": str(e)})
        finally:
            w.close()
        results_path.write_text(json.dumps(results, ensure_ascii=False, indent=1), encoding="utf-8")

TITLES = {"en": "English", "ru": "Русский", "de": "Deutsch", "ar": "العربية", "kk": "Қазақша"}
MODELS = {"kokoro": "Kokoro-82M", "kokoro-ru": "kokoro-ru", "supertonic3": "Supertonic 3",
          "piper-raya": "Piper raya (x_low)", "piper-iseke": "Piper iseke (x_low)", "piper-issai": "Piper issai (high)"}
page = ["""<!doctype html><meta charset="utf-8"><title>Голоса Aisana — 12.2026</title>
<style>body{font:16px/1.5 system-ui;background:#111;color:#eee;max-width:760px;margin:32px auto;padding:0 16px}
h2{margin:32px 0 4px}p{color:#999;margin:0 0 12px}.v{display:flex;align-items:center;gap:12px;padding:8px 0;border-top:1px solid #2a2a2a}
.v b{flex:1}.v small{color:#999;font-weight:400;display:block}audio{height:36px}</style>
<h1>Голоса Aisana на слух</h1>"""]
one = [(lang, f"{lang}-supertonic3-F5.wav") for lang in ["ru", "de", "ar", "en"]]
if all((out / f).exists() for _, f in one):
    page.append("<h2>Один голос — четыре языка</h2><p>Supertonic 3 · F5, по очереди: русский, немецкий, арабский, английский.</p>")
    for lang, f in one:
        page.append(f"<div class='v'><b>{TITLES[lang]}<small dir='auto'>{html.escape(SAMPLE[lang])}</small></b><audio class='one' controls preload='none' src='{f}'></audio></div>")
    page.append("""<p style='margin-top:12px'><button id='all'>Слушать все четыре подряд</button></p>
<script>{const a=[...document.querySelectorAll('audio.one')];let on=false;
document.getElementById('all').onclick=()=>{on=true;a.forEach(x=>{x.pause();x.currentTime=0});a[0].play()};
a.forEach((x,i)=>x.addEventListener('ended',()=>{if(on&&a[i+1])a[i+1].play();else on=false}))}</script>""")
for lang, title in TITLES.items():
    rows = [(f, s) for f, s in results["samples"].items() if s["lang"] == lang]
    if not rows:
        continue
    page.append(f"<h2>{title}</h2><p dir='auto'>{html.escape(SAMPLE[lang])}</p>")
    for f, s in sorted(rows, key=lambda r: (s_order := list(PLAN).index(r[1]["model"]), r[1]["voice"])):
        if not (out / f).exists():
            continue
        voice = {"2": "KazakhTTS2 F3", "3": "KazakhTTS F1 Raya", "4": "KazakhTTS2 F1", "5": "KazakhTTS2 F2"}[s["voice"]] if s["model"] == "piper-issai" else ("" if s["model"].startswith("piper") else s["voice"])
        label = " · ".join(x for x in [MODELS[s["model"]], voice] if x)
        page.append(f"<div class='v'><b>{label}<small>средняя высота тона {s['f0']} Гц</small></b><audio controls preload='none' src='{f}'></audio></div>")
page.append("""<script>document.addEventListener('play',e=>{for(const a of document.querySelectorAll('audio'))if(a!==e.target)a.pause()},true)</script>""")
(out / "index.html").write_text("\n".join(page), encoding="utf-8")
