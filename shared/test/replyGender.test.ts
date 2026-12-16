import { describe, expect, test } from "vitest";
import { ar } from "../src/i18n/ar";
import { es } from "../src/i18n/es";
import { fr } from "../src/i18n/fr";
import { hi } from "../src/i18n/hi";
import { pt } from "../src/i18n/pt";
import { ru } from "../src/i18n/ru";

// T65.7, T67.0: Aisana is a woman. What she says about herself never has a masculine form,
// in every language that marks gender. kk, de, zh, ja and en do not.
const own = (dict: Record<string, string>) =>
  Object.entries(dict).filter(([key]) => /^voice\.(reply|stage)\./.test(key) || key === "voice.unheard_title" || key === "train.empty");

const LANGS: { lang: string; dict: Record<string, string>; masculine: RegExp; bad: string[]; good: string[] }[] = [
  {
    lang: "ru",
    dict: ru,
    masculine:
      /(?<![а-яё])(услышал|расслышал|понял|открыл|закрыл|включил|выключил|наш[её]л|сделал|смог|добавил|сохранил|записал|поставил|удалил|запомнил|скопировал|вставил|убрал|помог|успел|нашёлся|распознал|перев[её]л|написал|показал|отправил|готов|рад|уверен|должен)(?![а-яё])/i,
    bad: ["Ничего не услышал — заметку не сохранил"],
    good: ["Ничего не услышала — заметку не сохранила"],
  },
  {
    // "ocupado" is not listed: it is said of the PC.
    lang: "es",
    dict: es,
    masculine: /(?<!\p{L})(listo|encantado|preparado|seguro|confundido|perdido|el asistente)(?!\p{L})/iu,
    bad: ["Todo bien, listo para trabajar", "Encantado de ayudar", "El asistente no pudo"],
    good: ["Todo bien, lista para trabajar", "Encantada de ayudar", "No pude elegir un paso"],
  },
  {
    // "Pronto" alone is the interjection "done"; only the adjective is forbidden.
    lang: "pt",
    dict: pt,
    masculine: /(?<!\p{L})(pronto (para|pra)|obrigado|preparado|seguro|confuso|sozinho|o assistente)(?!\p{L})/iu,
    bad: ["Tudo bem, pronto para trabalhar", "Bem, obrigado!", "O assistente não conseguiu"],
    good: ["Tudo bem, pronta para trabalhar", "Bem, obrigada!", "Pronto"],
  },
  {
    lang: "fr",
    dict: fr,
    masculine: /(?<!\p{L})(prêt|ravi|sûr|désolé|certain|l[’']assistant)(?!\p{L})/iu,
    bad: ["Tout va bien, prêt à travailler", "Ravi d’aider", "L’assistant n’a pas pu"],
    good: ["Tout va bien, prête à travailler", "Ravie d’aider", "Home Assistant a refusé le jeton"],
  },
  {
    lang: "ar",
    dict: ar,
    masculine: /(?<!\p{L})(جاهز|سعيد|آسف|متأكد|مستعد|قادر|المساعد)(?![\p{L}\p{M}])/u,
    bad: ["كل شيء بخير، جاهز للعمل", "سعيد بالمساعدة", "تعذّر على المساعد اختيار خطوة"],
    good: ["كل شيء بخير، جاهزة للعمل", "سعيدة بالمساعدة"],
  },
  {
    lang: "hi",
    dict: hi,
    masculine: /(ूँगा|ूंगा|ऊँगा|ऊंगा|रहा हू[ँं]|ता हू[ँं]|चुका हू[ँं]|गया हू[ँं]|सहायक|आइसाना.*करता)/u,
    bad: ["ठीक है, नहीं करूँगा", "कर रहा हूँ…", "मैं प्रोग्राम खोलता हूँ", "आइसाना इस प्रोग्राम को बंद नहीं करता"],
    good: ["ठीक है, नहीं करूँगी", "कर रही हूँ…", "मैं प्रोग्राम खोलती हूँ", "वह प्रोग्राम अब नहीं चल रहा"],
  },
];

test("the Hindi status lines of Aisana (listening, thinking, speaking) are feminine too", () => {
  const masculine = /(ूँगा|ूंगा|रहा हू[ँं]|ता हू[ँं]|चुका हू[ँं])/u;
  expect(Object.entries(hi).filter(([, text]) => masculine.test(text))).toEqual([]);
});

describe.each(LANGS)("the replies of Aisana in $lang", ({ dict, masculine, bad, good }) => {
  test("are feminine", () => {
    expect(own(dict).length).toBeGreaterThan(100);
    expect(own(dict).filter(([, text]) => masculine.test(text))).toEqual([]);
  });

  test("the check sees a masculine form and lets the rest pass", () => {
    for (const text of bad) expect(masculine.test(text), text).toBe(true);
    for (const text of good) expect(masculine.test(text), text).toBe(false);
  });
});
