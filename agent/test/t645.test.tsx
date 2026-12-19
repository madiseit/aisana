import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it } from "vitest";
import { setLanguage } from "@aisana/shared";
import SpeechLanguages from "../src/tabs/SpeechLanguages";

afterEach(() => setLanguage("en"));

const render = (kkCommandsBytes?: number) =>
  renderToStaticMarkup(<SpeechLanguages status={{ state: "ready", speechLangs: ["ru", "kk"], kkCommandsBytes }} commands onChange={() => {}} />);

describe("T64.5: Kazakh commands by Vosk in the choice of languages", () => {
  it("says what the more accurate commands download, the size from the manifest, at Kazakh only", () => {
    setLanguage("en");
    const html = render(74_579_739);
    expect(html).toContain("More accurate · +75 MB");
    expect(html.match(/more accurate/gi)).toHaveLength(1);
  });

  it("is in the language of the window", () => {
    setLanguage("ru");
    expect(render(74_579_739)).toContain("Точнее · +75 МБ");
  });

  it("says nothing while Kazakh is not chosen (T70.8)", () => {
    setLanguage("en");
    const html = renderToStaticMarkup(<SpeechLanguages status={{ state: "ready", speechLangs: ["ru"], kkCommandsBytes: 74_579_739 }} commands onChange={() => {}} />);
    expect(html).not.toContain("More accurate");
  });

  it("says nothing when the manifest lists no such files", () => {
    setLanguage("en");
    expect(render(undefined)).not.toContain("More accurate");
  });
});
