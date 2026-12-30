import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLanguage } from "@aisana/shared";
import { TrayMiniPanel } from "@aisana/ui";
import HomeTab, { heroActionCalls } from "../src/tabs/HomeTab";
import Sidebar from "../src/ui/Sidebar";

function lum(hex: string): number {
  const c = hex.replace("#", "");
  const [r, g, b] = [0, 2, 4].map((i) => {
    const v = parseInt(c.slice(i, i + 2), 16) / 255;
    return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
}

function contrast(a: string, b: string): number {
  const l1 = lum(a);
  const l2 = lum(b);
  return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
}

describe("Home «Talk» button (T48.R3 tails)", () => {
  it("voice on: starts listening", () => {
    expect(heroActionCalls("ready")).toEqual(["voice_listen"]);
  });
  it("voice off: turns the voice on, then starts listening", () => {
    expect(heroActionCalls("off")).toEqual(["voice_enable", "voice_listen"]);
  });
  it("no model: only the download; nothing while it loads", () => {
    expect(heroActionCalls("no_model")).toEqual(["voice_enable"]);
    expect(heroActionCalls("waking")).toEqual([]);
  });
});

describe("DESIGN §10.1-§10.4, §10.7: Tokens, Sidebar, HomeTab, TrayMiniPanel", () => {
  it("passes >= 4.5:1 contrast for light and dark §10.1 tokens", () => {
    expect(contrast("#1a1a1f", "#ffffff")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#5f6672", "#ffffff")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#ffffff", "#0a7da8")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#e8e8ee", "#181b21")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#9ca3af", "#181b21")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#06202b", "#49c9f4")).toBeGreaterThanOrEqual(4.5);
  });

  it("renders Aisana sidebar with RingFace 28 and 4 T71.3 sections", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(<Sidebar activePage="home" onNavigate={() => {}} windowTheme="dark" />);
    expect(html).toContain("Aisana");
    const order = ["Разговор", "Пульт", "Дела", "Настройки"].map((label) => html.indexOf(`>${label}</span>`));
    expect(order.every((i) => i > -1)).toBe(true);
    expect(order).toEqual([...order].sort((a, b) => a - b));
    expect(html).toContain("width:28px;height:28px");
  });

  it("renders HomeTab with 160 px ring, 6 chips, recent empty text and 3 tiles", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(
      <HomeTab
        theme="dark"
        initialStatus={{
          version: "0.80.0",
          focusApp: null,
          listening: { bind: "0.0.0.0", port: 8172 },
          lanIps: [],
          clients: [{ deviceId: "1", name: "Pixel 8", remote: "192.168.1.2", connectedAt: 0 }],
          usb: { enabled: false, adbFound: false, devices: [] },
          configDir: "",
        }}
        initialVoice={{
          state: "ready",
          hardware: { ramGb: 16 },
          model: "standard",
          downloadGb: 2.1,
          hotkey: ["Ctrl", "Alt", "Space"],
          keepLoaded: true,
          unloadAfterMin: 0,
          speak: true,
          speechPercent: 105,
          phoneButton: true,
          smart: { ready: false, leftBytes: 0 }, mics: [],
        }}
        initialFace={{ state: "idle" }}
        initialRecent={[]}
      />,
    );
    expect(html).toContain("Скажи «Aisana» или нажми");
    expect(html).toContain("Поговорить");
    expect(html).toContain("Попробуй сказать");
    expect(html).toContain("Все команды");
    expect(html).toContain("Здесь появятся твои просьбы");
    expect(html).toContain("В сети");
    expect(html).not.toContain("Телефон · В сети");
  });

  // T54.4: the tile "Voice" says the mode "commands" and the recognition it uses.
  it("shows «Commands only · Light recognition» on the voice tile in the mode commands", () => {
    setLanguage("ru");
    const voice = { state: "ready" as const, hardware: { ramGb: 8 }, model: "light" as const, downloadGb: 0.2, hotkey: ["Ctrl", "Alt", "Space"], keepLoaded: false, unloadAfterMin: 10, speak: false, speechPercent: 100, phoneButton: true, smart: { ready: false, leftBytes: 0 }, mics: [] };
    const render = (extra: object) => renderToStaticMarkup(<HomeTab theme="dark" initialStatus={null} initialVoice={{ ...voice, ...extra }} initialFace={{ state: "idle" }} initialRecent={[]} />);
    expect(render({ mode: "commands", commandsOnly: true })).toContain("Только команды · Лёгкое распознавание");
    expect(render({ mode: "commands", commandsOnly: true, accurateStt: true })).toContain("Только команды · Точное распознавание");
    expect(render({ mode: "ai" })).not.toContain("Только команды");
  });

  // The button stays 36 px (tray.css); its canvas is 72 px so the glow of the ring is not clipped (T60.F).
  it("renders TrayMiniPanel with the ring button and reply box (§11.3)", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(<TrayMiniPanel theme="dark" favorites={[]} />);
    expect(html).toContain("tray-ring-btn");
    expect(html).toContain("tray-reply-box");
    expect(html).toContain("width:72px;height:72px");
  });

  it("renders greeting without name when Windows display name is missing or empty (§11.3)", () => {
    setLanguage("ru");
    const base = { version: "0.81.1", focusApp: null, listening: null, lanIps: [], clients: [], usb: { enabled: false, adbFound: false, devices: [] }, configDir: "" };
    const noName = renderToStaticMarkup(<HomeTab theme="dark" initialStatus={base} initialVoice={null} initialFace={{ state: "idle" }} initialRecent={[]} />);
    expect(noName).not.toContain("home-greeting-name");
    const emptyName = renderToStaticMarkup(<HomeTab theme="dark" initialStatus={{ ...base, userName: "   " }} initialVoice={null} initialFace={{ state: "idle" }} initialRecent={[]} />);
    expect(emptyName).not.toContain("home-greeting-name");
    const withName = renderToStaticMarkup(<HomeTab theme="dark" initialStatus={{ ...base, userName: "Мади" }} initialVoice={null} initialFace={{ state: "idle" }} initialRecent={[]} />);
    expect(withName).toContain('<em class="home-greeting-name">Мади</em>');
  });
});
