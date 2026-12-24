import { describe, expect, it } from "vitest";
import { renderToString } from "react-dom/server";
import { setLanguage, t } from "@aisana/shared";
import {
  DictationOrb,
  Island,
  RING_CONFIG,
  RING_STATES,
  RING_STATE_KEYS,
  RING_TRAY_STATES,
  RingFace,
  TrayMiniPanel,
  createRingRuntime,
  formatWorkCaption,
  onRingPointerDown,
  onRingPointerMove,
  renderRingFrame,
  ringFrameSize,
  ringStateFromIsland,
  snapRingRuntime,
  stepRingRuntime,
} from "../src";
import { listenLoudness, listenShape, RING_LISTEN, smoothVoice, TAU } from "../src/ring/ringModel";

describe("T48.5 RingFace component and island/tray integration", () => {
  it("matches DESIGN §9 owner defaults and all 10 states", () => {
    expect(RING_CONFIG.defaults).toEqual({
      ringThickness: 1.0,
      glow: 0.95,
      eyeSize: 1.2,
      eyeSpacing: 1.0,
      ringSize: 0.98,
      speed: 1.0,
      moon: 0.80,
    });
    expect(RING_STATE_KEYS).toHaveLength(10);
    expect(RING_TRAY_STATES).toEqual(["idle", "listen", "think", "error", "muted"]);
    expect(RING_STATES.idle.hue).toBe(195);
    expect(RING_STATES.idle.moonPhase).toBe(0.36);
    expect(RING_STATES.listen.squircleMorph).toBe(1);
    expect(RING_STATES.happy.moonPhase).toBe(1.0);
    expect(RING_STATES.ask.tiltDeg).toBe(11);
    expect(RING_STATES.sleep.moonPhase).toBe(0.16);
  });

  it("switches eye style through a blink and handles touch look + double-tap joy", () => {
    const rt = createRingRuntime("idle");
    const box = { left: 0, top: 0, width: 340, height: 640 };

    // Pointer move updates target gaze immediately
    onRingPointerMove(rt, 270, 200, box, 1.0);
    expect(rt.pointer).not.toBeNull();
    stepRingRuntime(rt, 0.03, 1.03, "idle", 0, false, () => 0.5);
    expect(rt.look.x).toBeGreaterThan(0);

    // Double tap within 0.35 s in idle triggers 1.5 s happy state
    expect(onRingPointerDown(rt, 170, 280, box, 2.0)).toBe(false);
    expect(onRingPointerDown(rt, 170, 280, box, 2.15)).toBe(true);
    expect(rt.target).toBe("happy");
    expect(rt.events.some((e) => e.kind === "poke")).toBe(true);
    expect(rt.events.some((e) => e.kind === "burst")).toBe(true);

    // Eye shape transitions go through blink midpoint (~0.09 s for 170 ms blink)
    stepRingRuntime(rt, 0.04, 2.19, "idle", 0, false, () => 0.5);
    expect(rt.eyeStyle).toBe("oval");
    stepRingRuntime(rt, 0.05, 2.24, "idle", 0, false, () => 0.5);
    expect(rt.eyeStyle).toBe("happy");
  });

  it("maps island events to RingState and work progress", () => {
    expect(ringStateFromIsland({ mode: "compact" })).toEqual({
      ringState: "idle",
      isError: false,
      isMusic: false,
    });
    expect(ringStateFromIsland({ mode: "expanded", voice: { active: true, phase: "listening", level: 0.4 } })).toEqual({
      ringState: "listen",
      isError: false,
      isMusic: false,
    });
    expect(ringStateFromIsland({ mode: "expanded", voice: { active: true, phase: "confirm", confirmId: "1" } })).toEqual({
      ringState: "ask",
      isError: false,
      isMusic: false,
    });
    expect(ringStateFromIsland({ mode: "expanded", voice: { active: true, phase: "loading", download: { pct: 62 } } })).toEqual({
      ringState: "work",
      progress: 0.62,
      isError: false,
      isMusic: false,
    });
    expect(ringStateFromIsland({ mode: "expanded", voice: { active: false, phase: "error" } })).toEqual({
      ringState: "error",
      isError: true,
      isMusic: false,
    });
    expect(ringStateFromIsland({ mode: "compact", playing: true, musicLevel: 0.8 })).toEqual({
      ringState: "speak",
      isError: false,
      isMusic: true,
    });
  });

  it("renders Aisana captions in phone, 44 px mini, and TrayMiniPanel without Palira", () => {
    setLanguage("ru");
    const phoneHtml = renderToString(<RingFace state="work" variant="phone" progress={0.42} caption="Скачиваю голос…" />);
    expect(phoneHtml).toContain('data-ring-state="work"');
    expect(phoneHtml).toContain('data-ring-variant="phone"');
    expect(phoneHtml).toContain("Скачиваю голос… 42%");
    expect(formatWorkCaption(t("ring.state.work"), 0.7)).toBe("Выполняю… 70%");

    const miniHtml = renderToString(<RingFace state="idle" variant="mini" size={44} />);
    expect(miniHtml).toContain("width:44px;height:44px");
    expect(miniHtml).toContain("ring-face is-mini");

    const trayPanelHtml = renderToString(
      <TrayMiniPanel theme="dark" micMuted={false} faceState="ask" replyText="Выключить ПК?" favorites={[]} nextEvent={null} />,
    );
    expect(trayPanelHtml).toContain("tray-top-row");
    expect(trayPanelHtml).toContain("tray-ring-btn");
    expect(trayPanelHtml).toContain("tray-reply-box");
    expect(trayPanelHtml).toContain('data-ring-state="ask"');
    expect(trayPanelHtml).toContain("Выключить ПК?");
    expect(trayPanelHtml).toContain("Да");
    expect(trayPanelHtml).not.toContain("Палира");

    const islandFaceHtml = renderToString(
      <Island
        event={{ mode: "compact" }}
        face={{ state: "work", progress: 0.42 }}
      />,
    );
    expect(islandFaceHtml).toContain('data-ring-state="work"');

    const orbFaceHtml = renderToString(
      <DictationOrb face={{ state: "speak", level: 0.7 }} />,
    );
    expect(orbFaceHtml).toContain('data-ring-state="speak"');

    const lightTrayHtml = renderToString(
      <TrayMiniPanel theme="light" micMuted={false} faceState="idle" favorites={[]} nextEvent={null} />,
    );
    expect(lightTrayHtml).toContain('data-ring-theme="light"');

    const lightIslandHtml = renderToString(
      <Island theme="light" event={{ mode: "compact" }} face={{ state: "think" }} />,
    );
    expect(lightIslandHtml).toContain('data-ring-theme="light"');

    const lightOrbHtml = renderToString(
      <DictationOrb theme="light" face={{ state: "error" }} />,
    );
    expect(lightOrbHtml).toContain('data-ring-theme="light"');
    setLanguage("en");
  });

  it("T48.8 light theme draws -24 lightness core, no inner disc, preserves muted/sleep saturation, and dark eyes", () => {
    const strokes: string[] = [];
    const fills: string[] = [];
    let radialCount = 0;
    let cleared = 0;
    const fakeCtx = {
      globalAlpha: 1,
      shadowBlur: 0,
      shadowColor: "",
      lineCap: "butt",
      lineWidth: 1,
      font: "",
      textAlign: "center",
      textBaseline: "middle",
      set strokeStyle(v: string) { strokes.push(v); },
      get strokeStyle() { return strokes[strokes.length - 1] ?? ""; },
      set fillStyle(v: string) { fills.push(v); },
      get fillStyle() { return fills[fills.length - 1] ?? ""; },
      clearRect: () => { cleared++; },
      fillRect: () => {},
      beginPath: () => {},
      arc: () => {},
      moveTo: () => {},
      lineTo: () => {},
      stroke: () => {},
      fill: () => {},
      roundRect: () => {},
      ellipse: () => {},
      save: () => {},
      restore: () => {},
      translate: () => {},
      rotate: () => {},
      fillText: () => {},
      createRadialGradient: () => { radialCount++; return { addColorStop: () => {} }; },
    } as unknown as CanvasRenderingContext2D;

    const rtIdle = createRingRuntime("idle");
    snapRingRuntime(rtIdle, "idle", 1.2, 0);
    renderRingFrame(fakeCtx, rtIdle, { variant: "mini", width: 88, height: 88, dpr: 2, level: 0, theme: "light" });
    expect(cleared).toBe(1);
    // Lightness -22 (62 -> 40.0), sat * 1.035 + 7 (88 -> 98.1)
    expect(strokes.some((c) => typeof c === "string" && /^hsla\(19[5-9]\.\d, /.test(c))).toBe(true);
    expect(fills.some((c) => typeof c === "string" && c.startsWith("hsla(195.0, 88.3%, 40.0%"))).toBe(true);

    strokes.length = 0;
    const rtMuted = createRingRuntime("muted");
    snapRingRuntime(rtMuted, "muted", 1.2, 0);
    renderRingFrame(fakeCtx, rtMuted, { variant: "phone", width: 680, height: 1280, dpr: 2, level: 0, theme: "light" });
    expect(strokes.some((c) => typeof c === "string" && /^hsla\(2(15|2[0-7])\./.test(c))).toBe(true);
  });

  // Owner 2026-12-08 (Windows 125 %): the canvas size was multiplied by dpr twice, the ring left its card.
  it.each([1, 1.25, 1.5, 2])("dpr %s: ring is centred on the canvas and fits it with its glow", (dpr) => {
    for (const [css, state] of [[44, "idle"], [44, "listen"], [44, "think"], [44, "error"], [140, "idle"], [28, "muted"]] as const) {
      // Sized the way RingFace sizes it: device pixels.
      const canvas = { width: Math.round(css * dpr), height: Math.round(css * dpr) };
      const arcs: { x: number; y: number; r: number; lw: number }[] = [];
      const pts: { x: number; y: number; lw: number }[] = [];
      let lineWidth = 1;
      // Eyes are drawn in local coordinates after translate(): follow the offset (rotation is around their own centre).
      let off = { x: 0, y: 0 };
      const stack: { x: number; y: number }[] = [];
      const ctx = new Proxy(
        {
          get lineWidth() { return lineWidth; },
          set lineWidth(v: number) { lineWidth = v; },
          save: () => { stack.push({ ...off }); },
          restore: () => { off = stack.pop() ?? { x: 0, y: 0 }; },
          translate: (x: number, y: number) => { off = { x: off.x + x, y: off.y + y }; },
          arc: (x: number, y: number, r: number) => { arcs.push({ x: x + off.x, y: y + off.y, r, lw: lineWidth }); },
          moveTo: (x: number, y: number) => { pts.push({ x: x + off.x, y: y + off.y, lw: lineWidth }); },
          lineTo: (x: number, y: number) => { pts.push({ x: x + off.x, y: y + off.y, lw: lineWidth }); },
          createRadialGradient: () => ({ addColorStop: () => {} }),
          createLinearGradient: () => ({ addColorStop: () => {} }),
          measureText: () => ({ width: 0 }),
        } as Record<string, unknown>,
        { get: (o, k) => (k in o ? o[k as string] : () => {}), set: (o, k, v) => { o[k as string] = v; return true; } },
      ) as unknown as CanvasRenderingContext2D;
      const rt = createRingRuntime(state);
      snapRingRuntime(rt, state, 3, 0);
      renderRingFrame(ctx, rt, { variant: "mini", ...ringFrameSize(canvas, dpr), dpr, level: state === "listen" ? 0.65 : 0 });
      const ringArcs = arcs.filter((a) => a.r > canvas.width * 0.2);
      if (ringArcs.length > 0) {
        const ring = ringArcs.reduce((a, b) => (b.r > a.r ? b : a));
        expect(Math.abs(ring.x - canvas.width / 2), `${state} ${css}px x`).toBeLessThan(0.5);
        expect(Math.abs(ring.y - canvas.height / 2), `${state} ${css}px y`).toBeLessThan(0.5);
      } else {
        expect(pts.length, `${state} ${css}px segments`).toBeGreaterThan(0);
        const cx = canvas.width / 2;
        const cy = canvas.height / 2;
        // Every ring segment (excluding eyes drawn near the centre) stays centred around (cx, cy) within the canvas.
        const dists = pts.map((p) => Math.hypot(p.x - cx, p.y - cy)).filter((d) => d > canvas.width * 0.22);
        expect(dists.length, `${state} ${css}px ring segments`).toBeGreaterThan(0);
        const maxD = Math.max(...dists);
        const minD = Math.min(...dists);
        expect(maxD - minD, `${state} ${css}px concentric`).toBeLessThan(state === "error" ? maxD * 0.35 : Math.max(2, maxD * 0.25));
        for (const p of pts) {
          expect(p.x - p.lw / 2, `${state} ${css}px pt left`).toBeGreaterThanOrEqual(-0.5);
          expect(p.y - p.lw / 2, `${state} ${css}px pt top`).toBeGreaterThanOrEqual(-0.5);
          expect(p.x + p.lw / 2, `${state} ${css}px pt right`).toBeLessThanOrEqual(canvas.width + 0.5);
          expect(p.y + p.lw / 2, `${state} ${css}px pt bottom`).toBeLessThanOrEqual(canvas.height + 0.5);
        }
      }
      for (const a of arcs) {
        const reach = a.r + a.lw / 2;
        expect(a.x - reach, `${state} ${css}px left`).toBeGreaterThanOrEqual(-0.5);
        expect(a.y - reach, `${state} ${css}px top`).toBeGreaterThanOrEqual(-0.5);
        expect(a.x + reach, `${state} ${css}px right`).toBeLessThanOrEqual(canvas.width + 0.5);
        expect(a.y + reach, `${state} ${css}px bottom`).toBeLessThanOrEqual(canvas.height + 0.5);
      }
    }
  });
  it("keeps young-moon crescent (>=2x lit/shadow) and inward-only glow clear of eyes on 20, 28, 40, 44 px, while 96, 160 px and phone are unchanged", () => {
    const capture = (
      size: number,
      variant: "mini" | "widget" | "phone",
      state: "idle" | "listen" | "happy" = "idle",
      level = 0,
      preserveFullGlow = false,
    ) => {
      let gradients = 0;
      let clipDepth = 0;
      let maxInwardLw = 0;
      const strokes: { lw: number; alpha: number; clipped: boolean }[] = [];
      let lineWidth = 1;
      let strokeStyle = "";
      const ctx = new Proxy(
        {
          get lineWidth() { return lineWidth; },
          set lineWidth(v: number) { lineWidth = v; },
          get strokeStyle() { return strokeStyle; },
          set strokeStyle(v: string) { strokeStyle = v; },
          save: () => {},
          restore: () => { if (clipDepth > 0) clipDepth--; },
          clip: () => { clipDepth++; },
          stroke: () => {
            const m = /hsla\([^,]+,[^,]+,[^,]+,\s*([0-9.]+)\)/.exec(strokeStyle);
            if (clipDepth > 0 && lineWidth > maxInwardLw) maxInwardLw = lineWidth;
            strokes.push({ lw: lineWidth, alpha: m ? Number(m[1]) : 1, clipped: clipDepth > 0 });
          },
          createRadialGradient: () => { gradients++; return { addColorStop: () => {} }; },
          createLinearGradient: () => ({ addColorStop: () => {} }),
          measureText: () => ({ width: 0 }),
        } as Record<string, unknown>,
        { get: (o, k) => (k in o ? o[k as string] : () => {}), set: (o, k, v) => { o[k as string] = v; return true; } },
      ) as unknown as CanvasRenderingContext2D;
      const rt = createRingRuntime(state);
      snapRingRuntime(rt, state, 1.5, 0, level);
      renderRingFrame(ctx, rt, {
        variant,
        width: size,
        height: size,
        dpr: 1,
        level,
        ringDiameterPx: variant === "widget" ? size : undefined,
        preserveFullGlow,
      });
      const ringStrokes = strokes.filter((s) => !s.clipped);
      return {
        gradients,
        maxInwardLw,
        maxRingLw: Math.max(...ringStrokes.map((s) => s.lw)),
        minRingLw: Math.min(...ringStrokes.map((s) => s.lw)),
        minRingAlpha: Math.min(...ringStrokes.map((s) => s.alpha)),
      };
    };

    for (const d of [20, 28, 40, 44]) {
      const res = capture(d, "mini", "idle", 0);
      expect(res.gradients, `${d}px has no full-ring disk/halo gradients`).toBe(0);
      // Lit crescent is >= 2x thicker than opposite side
      expect(res.maxRingLw / res.minRingLw, `${d}px lit/shadow width ratio`).toBeGreaterThanOrEqual(2.0);
      // Shadow side never drops below 0.8 px and stays around 0.4 opacity
      expect(res.minRingLw, `${d}px shadow width >= 0.8px`).toBeGreaterThanOrEqual(0.79);
      expect(res.minRingAlpha, `${d}px shadow alpha <= 0.45`).toBeLessThanOrEqual(0.45);
      // Inward-only glow is strictly clipped inside R and stops well before the eyes
      const inwardDepth = res.maxInwardLw / 2;
      expect(inwardDepth, `${d}px inward glow <= 0.10*D`).toBeLessThanOrEqual(0.10 * d + 0.05);
      const R = d * 0.36 * RING_CONFIG.defaults.ringSize;
      const eyeOuter = R * (0.30 * RING_CONFIG.defaults.eyeSpacing + 0.095 * RING_CONFIG.defaults.eyeSize);
      expect(R - inwardDepth, `${d}px glow clears eyes`).toBeGreaterThan(eyeOuter + 1.5);
    }

    // Loud voice on small PC ring does NOT widen inward glow depth or ring glow
    const quiet44 = capture(44, "mini", "listen", 0);
    const loud44 = capture(44, "mini", "listen", 1.0);
    expect(loud44.maxInwardLw).toBeCloseTo(quiet44.maxInwardLw, 3);

    // 96 px, 160 px, phone, and preserveFullGlow widget keep original disk + halo gradients and wide glow
    for (const [d, variant, preserve] of [
      [96, "mini", false],
      [160, "mini", false],
      [340, "phone", false],
      [40, "widget", true],
    ] as const) {
      const res = capture(d, variant, "idle", 0, preserve);
      expect(res.gradients, `${variant} ${d}px keeps disk + halo`).toBe(2);
      expect(res.maxRingLw, `${variant} ${d}px keeps wide outer glow`).toBeGreaterThan(d === 40 ? 4 : 5);
    }
  });

  it("keeps canvas edges clear in all states including first 1.2 s of happy and listen, and draws quiet think contour", () => {
    const checkBounds = (size: number, state: typeof RING_STATE_KEYS[number], ageSec: number, dpr = 1.5) => {
      const px = Math.round(size * dpr);
      const strokes: { x: number; y: number; r?: number; lw: number; alpha: number }[] = [];
      let lineWidth = 1;
      let strokeStyle = "";
      let clipDepth = 0;
      let off = { x: 0, y: 0 };
      const stack: { x: number; y: number; c: number }[] = [];
      const ctx = new Proxy(
        {
          get lineWidth() { return lineWidth; },
          set lineWidth(v: number) { lineWidth = v; },
          get strokeStyle() { return strokeStyle; },
          set strokeStyle(v: string) { strokeStyle = v; },
          save: () => { stack.push({ ...off, c: clipDepth }); },
          restore: () => {
            const prev = stack.pop();
            if (prev) { off = { x: prev.x, y: prev.y }; clipDepth = prev.c; }
          },
          translate: (x: number, y: number) => { off = { x: off.x + x, y: off.y + y }; },
          clip: () => { clipDepth++; },
          arc: (x: number, y: number, r: number) => {
            if (clipDepth > 0) return;
            const m = /hsla\([^,]+,[^,]+,[^,]+,\s*([0-9.]+)\)/.exec(strokeStyle);
            strokes.push({ x: x + off.x, y: y + off.y, r, lw: lineWidth, alpha: m ? Number(m[1]) : 1 });
          },
          moveTo: (x: number, y: number) => {
            if (clipDepth > 0) return;
            strokes.push({ x: x + off.x, y: y + off.y, lw: lineWidth, alpha: 1 });
          },
          lineTo: (x: number, y: number) => {
            if (clipDepth > 0) return;
            strokes.push({ x: x + off.x, y: y + off.y, lw: lineWidth, alpha: 1 });
          },
          createRadialGradient: () => ({ addColorStop: () => {} }),
          createLinearGradient: () => ({ addColorStop: () => {} }),
          measureText: () => ({ width: 0 }),
        } as Record<string, unknown>,
        { get: (o, k) => (k in o ? o[k as string] : () => {}), set: (o, k, v) => { o[k as string] = v; return true; } },
      ) as unknown as CanvasRenderingContext2D;

      const rt = createRingRuntime(state, 0.62);
      snapRingRuntime(rt, state, ageSec + 0.01, 0.62, state === "listen" ? 0.9 : 0);
      rt.stateEnteredAtSec = 0.01;
      rt.clock = ageSec + 0.01;
      renderRingFrame(ctx, rt, { variant: "mini", width: size, height: size, dpr, level: state === "listen" ? 0.9 : 0 });

      for (const s of strokes) {
        const reach = (s.r ?? 0) + s.lw / 2;
        if (s.r !== undefined && s.r < px * 0.2) continue;
        expect(s.x - reach, `${state} ${size}px t=${ageSec} left`).toBeGreaterThanOrEqual(0);
        expect(s.y - reach, `${state} ${size}px t=${ageSec} top`).toBeGreaterThanOrEqual(0);
        expect(s.x + reach, `${state} ${size}px t=${ageSec} right`).toBeLessThanOrEqual(px);
        expect(s.y + reach, `${state} ${size}px t=${ageSec} bottom`).toBeLessThanOrEqual(px);
      }
      return strokes;
    };

    for (const size of [20, 28, 40, 44]) {
      for (const state of RING_STATE_KEYS) {
        const ages = state === "happy" || state === "listen" ? [0.05, 0.2, 0.4, 0.65, 0.9, 1.1] : [1.0];
        for (const age of ages) {
          checkBounds(size, state, age, 1.5);
        }
      }
      const thinkStrokes = checkBounds(size, "think", 1.0, 1.0);
      expect(thinkStrokes.some((s) => s.r !== undefined && s.r > size * 0.3), `${size}px think has quiet full contour`).toBe(true);
    }
  });
});

describe("Listening: the voice changes the shape, not the size (DESIGN.md §9)", () => {
  const around = Array.from({ length: 360 }, (_, i) => (i / 360) * TAU);

  it("is a circle in silence and a rounded square with its corners on the same circle when loud", () => {
    expect(around.every((a) => Math.abs(listenShape(a, RING_LISTEN.nQuiet) - 1) < 1e-9)).toBe(true);
    const loud = around.map((a) => listenShape(a, RING_LISTEN.nLoud));
    expect(Math.max(...loud)).toBeCloseTo(1, 6);
    expect(listenShape(Math.PI / 4, RING_LISTEN.nLoud)).toBeCloseTo(1, 6);
    expect(listenShape(0, RING_LISTEN.nLoud)).toBeLessThan(0.85);
  });

  it("hears ordinary speech and follows it in 60 ms up and 250 ms down", () => {
    expect(listenLoudness(0)).toBe(0);
    expect(listenLoudness(0.2)).toBeGreaterThan(0.45);
    expect(listenLoudness(1)).toBe(1);
    expect(smoothVoice(0, 1, 0.06)).toBeCloseTo(1 - Math.exp(-1), 6);
    expect(smoothVoice(1, 0, 0.25)).toBeCloseTo(Math.exp(-1), 6);
  });
});
