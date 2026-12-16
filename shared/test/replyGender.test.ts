import { expect, test } from "vitest";
import { ru } from "../src/i18n/ru";

// T65.7: Aisana is a woman. What she says about herself in Russian never has a masculine form.
const MASCULINE =
  /(?<![а-яё])(услышал|расслышал|понял|открыл|закрыл|включил|выключил|наш[её]л|сделал|смог|добавил|сохранил|записал|поставил|удалил|запомнил|скопировал|вставил|убрал|помог|успел|нашёлся|распознал|перев[её]л|написал|показал|отправил|готов|рад|уверен|должен)(?![а-яё])/i;

test("the Russian replies of Aisana are feminine", () => {
  const own = Object.entries(ru).filter(([key]) => /^voice\.(reply|stage)\./.test(key) || key === "voice.unheard_title" || key === "train.empty");
  expect(own.length).toBeGreaterThan(100);
  expect(own.filter(([, text]) => MASCULINE.test(text))).toEqual([]);
});

test("the check itself sees a masculine form and lets a feminine one pass", () => {
  expect(MASCULINE.test("Ничего не услышал — заметку не сохранил")).toBe(true);
  expect(MASCULINE.test("Ничего не услышала — заметку не сохранила")).toBe(false);
});