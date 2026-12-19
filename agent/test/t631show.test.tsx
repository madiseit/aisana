import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLanguage, type ShowStep } from "@aisana/shared";
import ShowCard from "../src/tabs/ShowCard";

// T63.1: the temporary button and card of "show me once".
describe("Show me once (More -> Actions)", () => {
  it("offers the button and says that keys and mouse are not recorded", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(<ShowCard />);
    expect(html).toContain("Показать");
    expect(html).toContain("Клавиши и мышь не записываются");
  });

  it("shows the time and the count of a running recording", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(<ShowCard initialState={{ recording: true, seconds: 42, steps: 3 }} />);
    expect(html).toContain("Смотрю · 0:42 · 3 шага");
  });

  it("lists the steps in words and saves only with a name", () => {
    setLanguage("ru");
    const steps = [
      { kind: "launch" as const, label: "Code" },
      { kind: "windows_layout" as const, label: "2" },
      { kind: "media_play" as const, label: "" },
    ];
    const card = (name: string) => renderToStaticMarkup(<ShowCard initialCard={{ name, steps }} />);
    const html = card("");
    expect(html).toContain("Запомнила 3 шага");
    expect(html).toContain("Открыть Code");
    expect(html).toContain("Разложить окна: 2");
    expect(html).toContain("Включить музыку");
    const save = (h: string) => /<button[^>]*>Сохранить<\/button>/.exec(h)?.[0] ?? "";
    expect(save(html)).toContain("disabled");
    expect(save(card("работа"))).not.toContain("disabled");
  });

  // T62.F: a window that could not be remembered is a line of the card, not a silent gap.
  it("says which window it could not remember, and cannot save a card of such lines only", () => {
    const steps = [
      { kind: "launch" as const, label: "Code" },
      { kind: "skipped" as const, label: "Calculator" },
    ];
    const card = (list: typeof steps) => renderToStaticMarkup(<ShowCard initialCard={{ name: "работа", steps: list }} />);
    const save = (h: string) => /<button[^>]*>Сохранить<\/button>/.exec(h)?.[0] ?? "";
    setLanguage("ru");
    expect(card(steps)).toContain("Не смогла запомнить: Calculator");
    expect(save(card(steps))).not.toContain("disabled");
    expect(save(card(steps.slice(1)))).toContain("disabled");
    setLanguage("en");
    expect(card(steps)).toContain("Could not remember: Calculator");
    setLanguage("ru");
  });
});
