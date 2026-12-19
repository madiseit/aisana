import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test, vi } from "vitest";
import { t, type AssistantItem } from "@aisana/shared";
import {
  ASSISTANT_REPLY_FADE_MS,
  assistantRingLayout,
  createRingRuntime,
  DeckEnvContext,
  DeckMetricsContext,
  deriveAssistantState,
  EMPTY_DATA,
  renderRingFrame,
  type DeckEnv,
} from "../src";
import Tile from "../src/Tile";

function makeEnv(overrides: Partial<DeckEnv> = {}): DeckEnv {
  return {
    ...EMPTY_DATA,
    online: true,
    voiceReady: true,
    onPress: () => Promise.resolve(),
    onPressError: () => {},
    onNavigate: () => {},
    onDismiss: () => {},
    ...overrides,
  };
}

function renderTile(item: AssistantItem, env: DeckEnv, side = 76): string {
  return renderToStaticMarkup(
    <DeckEnvContext.Provider value={env}>
      <DeckMetricsContext.Provider value={{ side, gap: 8, cellW: side, cellH: side }}>
        <Tile item={item} />
      </DeckMetricsContext.Provider>
    </DeckEnvContext.Provider>,
  );
}

describe("AssistantWidget & glow", () => {
  test("horizontal ring size keeps >= 12px margin from card edge at peak vocal growth", () => {
    for (const [outerW, outerH] of [
      [328, 160],
      [244, 160],
      [280, 144],
    ] as const) {
      const g = assistantRingLayout(outerW, outerH, true);
      expect(g.horizontal).toBe(true);
      expect(g.ringDiameterPx).toBeLessThanOrEqual(outerH * 0.70);
      const peakOuterDiameter = g.ringDiameterPx * 1.195 + 4;
      const clearanceEachSide = (outerH - peakOuterDiameter) / 2;
      expect(clearanceEachSide, `${outerW}x${outerH}`).toBeGreaterThanOrEqual(12);
    }

    const vert = assistantRingLayout(184, 280, false);
    expect(vert.horizontal).toBe(false);
    expect(vert.ringDiameterPx).toBe(Math.round(184 * 0.55));
  });

  test("2x3 confirm hides heard line and clamps question to 2 lines; 4x2 keeps heard line", () => {
    const env = makeEnv({
      face: { state: "ask" },
      voice: {
        state: "confirm",
        id: "v1",
        source: "phone",
        heard: "Перезагрузить компьютер",
        confirm: { text: "Перезагрузить компьютер сейчас?" },
      },
    });
    const html2x3 = renderTile({ id: "w-ast", kind: "assistant", x: 0, y: 0, w: 2, h: 3 }, env);
    expect(html2x3).not.toContain("Перезагрузить компьютер</div>");
    expect(html2x3).toContain("is-two-lines");
    expect(html2x3).toContain(t("voice.yes"));
    expect(html2x3).toContain(t("voice.no"));

    const html4x2 = renderTile({ id: "w-ast", kind: "assistant", x: 0, y: 0, w: 4, h: 2 }, env);
    expect(html4x2).toContain("Перезагрузить компьютер");
    expect(html4x2).not.toContain("is-two-lines");
  });

  test("pc_off shows muted ring and disabled state; done fades back to idle hint after 8 s", () => {
    const htmlOff = renderTile(
      { id: "w-ast", kind: "assistant", x: 0, y: 0, w: 4, h: 2 },
      makeEnv({ voiceReady: false }),
    );
    expect(htmlOff).toContain('data-assistant-state="muted"');
    expect(htmlOff).toContain('aria-disabled="true"');
    expect(htmlOff).toContain(t("assistant.pc_off"));

    expect(ASSISTANT_REPLY_FADE_MS).toBe(8000);
    const activeDone = deriveAssistantState({
      face: { state: "idle" },
      voice: { state: "done", id: "v3", heard: "Который час?", reply: "Сейчас 14:30" },
      fadedReply: false,
    });
    expect(activeDone.mainText).toBe("Сейчас 14:30");
    expect(activeDone.isHint).toBe(false);

    const fadedDone = deriveAssistantState({
      face: { state: "idle" },
      voice: { state: "done", id: "v3", heard: "Который час?", reply: "Сейчас 14:30" },
      fadedReply: true,
    });
    expect(fadedDone.mainText).toBe(t("assistant.idle_hint"));
    expect(fadedDone.isHint).toBe(true);
    expect(fadedDone.ringState).toBe("idle");
  });

  test("assistantEnabled=false hides assistant tile on phone", () => {
    const html = renderTile(
      { id: "w-ast", kind: "assistant", x: 0, y: 0, w: 4, h: 2 },
      makeEnv({ assistantEnabled: false }),
    );
    expect(html).toBe("");
  });

  test("glow=0 skips radial disc/halo gradients on renderRingFrame", () => {
    const grads: number[] = [];
    const ctx = {
      clearRect: vi.fn(),
      fillRect: vi.fn(),
      beginPath: vi.fn(),
      closePath: vi.fn(),
      arc: vi.fn(),
      arcTo: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      stroke: vi.fn(),
      fill: vi.fn(),
      fillText: vi.fn(),
      save: vi.fn(),
      restore: vi.fn(),
      translate: vi.fn(),
      rotate: vi.fn(),
      scale: vi.fn(),
      ellipse: vi.fn(),
      quadraticCurveTo: vi.fn(),
      createRadialGradient: vi.fn(() => {
        grads.push(1);
        return { addColorStop: vi.fn() };
      }),
      globalAlpha: 1,
      shadowBlur: 0,
      shadowColor: "",
      fillStyle: "",
      strokeStyle: "",
      lineWidth: 1,
      lineCap: "butt",
      textAlign: "center",
      textBaseline: "middle",
      font: "",
    } as unknown as CanvasRenderingContext2D;

    const rt = createRingRuntime("idle");
    renderRingFrame(ctx, rt, { variant: "widget", width: 120, height: 120, dpr: 1, level: 0, glow: 0 });
    expect(grads.length).toBe(0);

    renderRingFrame(ctx, rt, { variant: "widget", width: 120, height: 120, dpr: 1, level: 0, glow: 1.2 });
    expect(grads.length).toBe(2);
  });
});
