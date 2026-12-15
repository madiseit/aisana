import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLanguage } from "@decka/shared";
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
    expect(html).toContain("Смотрю… 0:42 · шагов: 3");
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
    expect(html).toContain("Запомнила шагов: 3");
    expect(html).toContain("Открыть Code");
    expect(html).toContain("Разложить окна: 2");
    expect(html).toContain("Включить музыку");
    const save = (h: string) => /<button[^>]*>Сохранить<\/button>/.exec(h)?.[0] ?? "";
    expect(save(html)).toContain("disabled");
    expect(save(card("работа"))).not.toContain("disabled");
  });
});
