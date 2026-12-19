import { afterEach, expect, test } from "vitest";
import { kk, ru, setLanguage, type IslandEvent } from "@aisana/shared";
import { localized } from "../src/IslandApp";

afterEach(() => setLanguage("en"));

// T65.7: a command said in Kazakh is answered on the island in Kazakh, whatever the interface speaks.
test("the reply of a Kazakh command is shown from the kk dictionary", () => {
  setLanguage("ru");
  const event = (lang?: "kk") =>
    ({ mode: "expanded", voice: { active: false, phase: "done", reply: "fallback", replyKey: "voice.reply.theme_dark", ...(lang ? { lang } : {}) } }) as unknown as IslandEvent;
  expect(localized(event("kk")).voice?.reply).toBe(kk["voice.reply.theme_dark"]);
  expect(localized(event()).voice?.reply).toBe(ru["voice.reply.theme_dark"]);
});
