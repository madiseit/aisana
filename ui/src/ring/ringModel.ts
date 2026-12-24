import type { FaceInfo } from "@aisana/shared";
import { t } from "@aisana/shared";
import type { IslandEvent } from "../island/islandTypes";

export type RingState =
  | "idle"
  | "listen"
  | "think"
  | "speak"
  | "happy"
  | "ask"
  | "error"
  | "work"
  | "muted"
  | "sleep";

export type RingVariant = "phone" | "mini" | "tray" | "widget";

export type RingTheme = "dark" | "light";

export type RingTrayState = "idle" | "listen" | "think" | "error" | "muted";

export type RingEyeStyle = "oval" | "listen" | "think" | "speak" | "happy" | "ask" | "error" | "work" | "muted" | "sleep";

export interface RingStateSpec {
  hue: number;
  sat: number;
  lig: number;
  moonPhase: number;
  breathAmp: number;
  breathPeriod: number;
  glintSpeed: number;
  squircleMorph: number;
  tiltDeg: number;
  hopAmp: number;
  eye: RingEyeStyle;
}

/**
 * Owner's defaults & lunar parameters from `docs/assets/aisana-ring-reference.html` (`CONFIG`, v2.3).
 * Single source of truth for colors, timings, lunar optics, and glow passes (`DESIGN.md §9` 0.80.0).
 */
export const RING_CONFIG = {
  meta: {
    name: "Aisana",
    version: "2.1.0",
    maxDpr: 2,
    lightThemeLightnessDelta: -22,
    lightThemeSatMult: 1.035,
    lightThemeSatAdd: 7,
    lightGlowPasses: [
      { widthMult: 3.0, alpha: 0.10 },
      { widthMult: 1.8, alpha: 0.22 },
      { widthMult: 1.0, alpha: 1.00 },
    ],
    lightGlowLightnessLift: 14,
  },
  lunarOptics: {
    crescentCenterAngle: -Math.PI * 0.72,
    litWidthBoost: 1.55,
    shadowWidthMin: 0.28,
    trayShadowWidthMin: 0.14,
    earthshineAlphaDark: 0.20,
    earthshineAlphaLight: 0.16,
    earthshineHueShift: 12,
    innerWashAlphaDark: 0.24,
    innerWashAlphaLight: 0.12,
    haloOuterRadiusRatio: 1.18,
    haloAlphaDark: 0.13,
    haloAlphaLight: 0.10,
  },
  segments: {
    phone: 200,
    widget44: 90,
    tray24: 48,
  },
  glowPasses: [
    { widthMult: 3.4, alpha: 0.13 },
    { widthMult: 1.9, alpha: 0.28 },
    { widthMult: 1.0, alpha: 1.00 },
  ],
  timings: {
    stateTransitionMs: 250,
    blinkDurationMs: 170,
    blinkIntervalMinMs: 2600,
    blinkIntervalMaxMs: 5400,
    doubleBlinkChance: 0.26,
    glanceIntervalMinMs: 2400,
    glanceIntervalMaxMs: 5200,
    touchLookDurationMs: 2500,
    touchFlinchDurationMs: 420,
    doubleTapWindowMs: 320,
    doubleTapSuccessMs: 1500,
    workingLoopMs: 6000,
  },
  burnInDrift: {
    ampX: 0.018,
    ampY: 0.020,
    freqX: 0.032,
    freqY: 0.064,
  },
  defaults: {
    ringThickness: 1.0,
    glow: 0.95,
    eyeSize: 1.2,
    eyeSpacing: 1.0,
    ringSize: 0.98,
    speed: 1.0,
    moon: 0.80,
  },
  /** Flat aliases for callers expecting `RING_CONFIG.glow` etc. */
  thick: 1.0,
  glow: 0.95,
  eye: 1.2,
  spacing: 1.0,
  size: 0.98,
  speed: 1.0,
  moon: 0.80,
  sleepStars: [
    { angle: -2.52, dist: 1.38, size: 1.0, phase: 0.0 },
    { angle: -1.80, dist: 1.54, size: 0.7, phase: 1.3 },
    { angle: -1.05, dist: 1.44, size: 1.05, phase: 2.6 },
    { angle: -0.32, dist: 1.60, size: 0.75, phase: 3.9 },
    { angle: 0.42, dist: 1.42, size: 0.9, phase: 5.1 },
    { angle: 1.28, dist: 1.52, size: 0.8, phase: 0.8 },
    { angle: 2.15, dist: 1.46, size: 0.95, phase: 2.1 },
    { angle: 2.86, dist: 1.36, size: 0.75, phase: 4.4 },
  ],
} as const;

export const RING_STATE_KEYS: readonly RingState[] = [
  "idle",
  "listen",
  "think",
  "speak",
  "happy",
  "ask",
  "error",
  "work",
  "muted",
  "sleep",
];

export const RING_TRAY_STATES: readonly RingTrayState[] = [
  "idle",
  "listen",
  "think",
  "error",
  "muted",
];

export const RING_STATES: Record<RingState, RingStateSpec> = {
  idle: {
    hue: 195, sat: 88, lig: 62, moonPhase: 0.36,
    breathAmp: 0.024, breathPeriod: 4.2, glintSpeed: 0.45, squircleMorph: 0.0, tiltDeg: 0, hopAmp: 0, eye: "oval",
  },
  listen: {
    hue: 190, sat: 95, lig: 68, moonPhase: 0.88,
    breathAmp: 0.048, breathPeriod: 1.8, glintSpeed: 0.9, squircleMorph: 1.0, tiltDeg: 0, hopAmp: 0, eye: "listen",
  },
  think: {
    hue: 268, sat: 84, lig: 66, moonPhase: 0.50,
    breathAmp: 0.015, breathPeriod: 2.6, glintSpeed: 1.5, squircleMorph: 0.0, tiltDeg: 0, hopAmp: 0, eye: "think",
  },
  speak: {
    hue: 198, sat: 90, lig: 65, moonPhase: 0.80,
    breathAmp: 0.055, breathPeriod: 1.1, glintSpeed: 0.75, squircleMorph: 0.0, tiltDeg: 0, hopAmp: 0, eye: "speak",
  },
  happy: {
    hue: 42, sat: 95, lig: 62, moonPhase: 1.00,
    breathAmp: 0.02, breathPeriod: 2.4, glintSpeed: 0.6, squircleMorph: 0.0, tiltDeg: 0, hopAmp: 0.09, eye: "happy",
  },
  ask: {
    hue: 285, sat: 76, lig: 68, moonPhase: 0.55,
    breathAmp: 0.02, breathPeriod: 3.4, glintSpeed: 0.4, squircleMorph: 0.0, tiltDeg: 11, hopAmp: 0, eye: "ask",
  },
  error: {
    hue: 4, sat: 86, lig: 58, moonPhase: 0.42,
    breathAmp: 0.012, breathPeriod: 2.0, glintSpeed: 0.2, squircleMorph: 0.0, tiltDeg: 0, hopAmp: 0, eye: "error",
  },
  work: {
    hue: 162, sat: 82, lig: 54, moonPhase: 0.65,
    breathAmp: 0.01, breathPeriod: 3.0, glintSpeed: 0.5, squircleMorph: 0.0, tiltDeg: 0, hopAmp: 0, eye: "work",
  },
  muted: {
    hue: 215, sat: 14, lig: 52, moonPhase: 0.24,
    breathAmp: 0.006, breathPeriod: 5.5, glintSpeed: 0.0, squircleMorph: 0.0, tiltDeg: 0, hopAmp: 0, eye: "muted",
  },
  sleep: {
    hue: 222, sat: 60, lig: 48, moonPhase: 0.16,
    breathAmp: 0.035, breathPeriod: 6.5, glintSpeed: 0.10, squircleMorph: 0.0, tiltDeg: 0, hopAmp: 0, eye: "sleep",
  },
};

export interface RingRuntime {
  target: RingState;
  prev: RingState;
  transitionT: number;
  stateEnteredAtSec: number;
  hsl: [number, number, number];
  moonPhase: number;
  squircleMorph: number;
  tiltDeg: number;
  eyeStyle: RingEyeStyle;
  pendingEye: RingEyeStyle | null;
  blinkT: number;
  blinkAt: number;
  pendingDouble: boolean;
  look: { x: number; y: number };
  lookT: { x: number; y: number };
  lookAt: number;
  pointer: { x: number; y: number; atSec: number } | null;
  lastTapAtSec: number;
  happyUntilSec: number;
  touchFlinchAtSec: number;
  touchAngle: number;
  voice: number;
  /** Ring clock of the last smoothing step of `voice`. */
  voiceAt: number;
  clock: number;
  progress: number;
  events: { kind: string; t0: number; ang?: number }[];
}

export const TAU = Math.PI * 2;
/**
 * "Listening" (DESIGN.md §9, owner 2026-12-13): the size stays, the voice turns the circle into a rounded square
 * (superellipse, n = 2 quiet to n = 4.5 loud, its corners on the same circle R) and thickens the line.
 */
export const RING_LISTEN = {
  nQuiet: 2,
  nLoud: 4.5,
  attackMs: 60,
  releaseMs: 250,
  turnSec: 12,
  thicker: 0.35,
  /** Microphone level (RMS x 6) heard as silence, and as a loud voice. */
  levelFloor: 0.04,
  levelLoud: 0.7,
} as const;

/** How loud the ring takes a microphone level to be, 0..1: ordinary speech already shows. */
export function listenLoudness(level: number): number {
  const { levelFloor, levelLoud } = RING_LISTEN;
  return Math.sqrt(clamp((level - levelFloor) / (levelLoud - levelFloor), 0, 1));
}

/** One step of the attack / release smoothing of the voice. */
export function smoothVoice(voice: number, heard: number, dtSec: number): number {
  const tau = heard > voice ? RING_LISTEN.attackMs : RING_LISTEN.releaseMs;
  return voice + (heard - voice) * (1 - Math.exp((-dtSec * 1000) / tau));
}

/** Radius at `angle` of the listening shape relative to R; `n` = 2 is the circle. */
export function listenShape(angle: number, n: number): number {
  const sq = 1 / Math.pow(Math.pow(Math.abs(Math.cos(angle)), n) + Math.pow(Math.abs(Math.sin(angle)), n), 1 / n);
  return sq / Math.pow(2, 0.5 - 1 / n);
}
export const RING_ASK_GAP_ANGLE = -0.68;
export const RING_TOUCH_LOOK_SEC = RING_CONFIG.timings.touchLookDurationMs / 1000;
export const RING_DOUBLE_TAP_WINDOW_SEC = RING_CONFIG.timings.doubleTapWindowMs / 1000;
export const RING_DOUBLE_TAP_HAPPY_SEC = RING_CONFIG.timings.doubleTapSuccessMs / 1000;

export function clamp(x: number, a: number, b: number): number {
  return Math.max(a, Math.min(b, x));
}

function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

function lerpHue(h0: number, h1: number, t: number): number {
  let d = ((h1 - h0 + 540) % 360) - 180;
  return (h0 + d * t + 360) % 360;
}

function easeInOutQuad(x: number): number {
  return x < 0.5 ? 2 * x * x : 1 - Math.pow(-2 * x + 2, 2) / 2;
}

function easeOutCubic(x: number): number {
  return 1 - Math.pow(1 - x, 3);
}

function angleDiff(a: number, b: number): number {
  let d = (a - b) % TAU;
  if (d > Math.PI) d -= TAU;
  if (d < -Math.PI) d += TAU;
  return d;
}

function hslStr(h: number, s: number, l: number, a = 1): string {
  const hh = ((h % 360) + 360) % 360;
  const ss = clamp(s, 0, 100);
  const ll = clamp(l, 0, 100);
  const aa = clamp(a, 0, 1);
  return `hsla(${hh.toFixed(1)}, ${ss.toFixed(1)}%, ${ll.toFixed(1)}%, ${aa.toFixed(3)})`;
}

export function createRingRuntime(initialState: RingState = "idle", progress = 0): RingRuntime {
  const spec = RING_STATES[initialState];
  return {
    target: initialState,
    prev: initialState,
    transitionT: 1,
    stateEnteredAtSec: 0,
    hsl: [spec.hue, spec.sat, spec.lig],
    moonPhase: spec.moonPhase,
    squircleMorph: spec.squircleMorph,
    tiltDeg: spec.tiltDeg,
    eyeStyle: spec.eye,
    pendingEye: null,
    blinkT: -1,
    blinkAt: 2.0,
    pendingDouble: false,
    look: { x: 0, y: 0 },
    lookT: { x: 0, y: 0 },
    lookAt: 1.5,
    pointer: null,
    lastTapAtSec: -10,
    happyUntilSec: -1,
    touchFlinchAtSec: -10,
    touchAngle: 0,
    voice: 0.4,
    voiceAt: 0,
    clock: 0,
    progress: clamp(progress, 0, 1),
    events: [],
  };
}

export function setRingRuntimeState(rt: RingRuntime, nextState: RingState, _reducedMotion = false): void {
  if (nextState === rt.target) return;
  rt.prev = rt.target;
  rt.target = nextState;
  rt.transitionT = 0;
  rt.stateEnteredAtSec = rt.clock;
  const spec = RING_STATES[nextState];
  if (spec.eye !== rt.eyeStyle) {
    rt.pendingEye = spec.eye;
    if (rt.blinkT < 0) rt.blinkT = 0;
  }
  if (nextState === "listen" && (rt.prev === "idle" || rt.prev === "sleep" || rt.prev === "muted")) {
    rt.events.push({ kind: "ping", t0: rt.clock });
  }
  if (nextState === "happy") {
    rt.events.push({ kind: "burst", t0: rt.clock });
  }
}

/** Snap runtime straight to `state` with zero interpolation lag (used for static frames & frozen tests). */
export function snapRingRuntime(rt: RingRuntime, state: RingState, tSec = 0, progress = 0, level = 0): void {
  const spec = RING_STATES[state];
  rt.target = state;
  rt.prev = state;
  rt.transitionT = 1;
  rt.stateEnteredAtSec = tSec > 0 ? Math.max(0, tSec - 0.8) : 0;
  rt.hsl = [spec.hue, spec.sat, spec.lig];
  rt.moonPhase = spec.moonPhase;
  rt.squircleMorph = spec.squircleMorph;
  rt.tiltDeg = spec.tiltDeg;
  rt.eyeStyle = spec.eye;
  rt.pendingEye = null;
  rt.blinkT = -1;
  rt.look.x = 0;
  rt.look.y = 0;
  rt.lookT.x = 0;
  rt.lookT.y = 0;
  rt.touchFlinchAtSec = -10;
  rt.voice = state === "listen" ? listenLoudness(level) : 0.4;
  rt.voiceAt = tSec;
  rt.events = [];
  rt.clock = tSec;
  rt.progress = clamp(progress, 0, 1);
}

/** Converts DOM pointer offset into ring radius coordinates matching `phone` center. */
export function pointerToRingLocal(
  clientX: number,
  clientY: number,
  rect: { left: number; top: number; width: number; height: number },
): { x: number; y: number; dx: number; dy: number } {
  const minDim = Math.max(1, Math.min(rect.width, rect.height));
  const Rpx = minDim * 0.31 * RING_CONFIG.defaults.ringSize;
  const dx = clientX - (rect.left + rect.width / 2);
  const dy = clientY - (rect.top + rect.height / 2);
  return { x: dx / Rpx, y: dy / Rpx, dx, dy };
}

export function onRingPointerMove(
  rt: RingRuntime,
  clientX: number,
  clientY: number,
  rect: { left: number; top: number; width: number; height: number },
  nowSec: number,
): void {
  const p = pointerToRingLocal(clientX, clientY, rect);
  rt.pointer = { x: p.x, y: p.y, atSec: nowSec };
}

/**
 * Handles touch poke & double-tap in `idle` (`timings.touchLookDurationMs`, `doubleTapWindowMs`,
 * `doubleTapSuccessMs`). Returns `true` when double-tap triggered `happy`.
 */
export function onRingPointerDown(
  rt: RingRuntime,
  clientX: number,
  clientY: number,
  rect: { left: number; top: number; width: number; height: number },
  nowSec: number,
  reducedMotion = false,
): boolean {
  const p = pointerToRingLocal(clientX, clientY, rect);
  rt.pointer = { x: p.x, y: p.y, atSec: nowSec };
  rt.touchFlinchAtSec = rt.clock;
  rt.touchAngle = Math.atan2(p.dy, p.dx);
  rt.events.push({ kind: "poke", ang: rt.touchAngle, t0: rt.clock });
  if (rt.blinkT < 0) rt.blinkT = 0;
  let triggeredHappy = false;
  if (nowSec - rt.lastTapAtSec < RING_DOUBLE_TAP_WINDOW_SEC && (rt.target === "idle" || rt.target === "happy")) {
    rt.happyUntilSec = nowSec + RING_DOUBLE_TAP_HAPPY_SEC;
    setRingRuntimeState(rt, "happy", reducedMotion);
    triggeredHappy = true;
  }
  rt.lastTapAtSec = nowSec;
  return triggeredHappy;
}

export function effectiveRingState(
  propState: RingState,
  rt: RingRuntime,
  nowSec: number,
): RingState {
  if (propState === "idle" && rt.happyUntilSec > nowSec) return "happy";
  return propState;
}

export function stepRingRuntime(
  rt: RingRuntime,
  dtRaw: number,
  nowSec: number,
  propState: RingState,
  progress: number | undefined,
  reducedMotion: boolean,
  rand: () => number = Math.random,
): void {
  if (propState !== "idle") rt.happyUntilSec = -1;
  const desiredState = effectiveRingState(propState, rt, nowSec);
  if (desiredState !== rt.target) {
    setRingRuntimeState(rt, desiredState, reducedMotion);
  }
  if (typeof progress === "number" && Number.isFinite(progress)) {
    rt.progress = clamp(progress, 0, 1);
  }

  const dt = Math.min(0.05, Math.max(0, dtRaw)) * RING_CONFIG.defaults.speed;
  rt.clock += dt;

  // 1. State transition interpolation (`timings.stateTransitionMs`)
  if (rt.transitionT < 1) {
    const step = (dt * 1000) / RING_CONFIG.timings.stateTransitionMs;
    rt.transitionT = clamp(rt.transitionT + step, 0, 1);
    const e = easeInOutQuad(rt.transitionT);
    const prev = RING_STATES[rt.prev];
    const next = RING_STATES[rt.target];
    rt.hsl[0] = lerpHue(prev.hue, next.hue, e);
    rt.hsl[1] = lerp(prev.sat, next.sat, e);
    rt.hsl[2] = lerp(prev.lig, next.lig, e);
    rt.moonPhase = lerp(prev.moonPhase, next.moonPhase, e);
    rt.squircleMorph = lerp(prev.squircleMorph, next.squircleMorph, e);
    rt.tiltDeg = lerp(prev.tiltDeg, next.tiltDeg, e);
  } else {
    const next = RING_STATES[rt.target];
    rt.hsl = [next.hue, next.sat, next.lig];
    rt.moonPhase = next.moonPhase;
    rt.squircleMorph = next.squircleMorph;
    rt.tiltDeg = next.tiltDeg;
  }

  // 2. Blink & eye-style swap at midpoint (`timings.blinkDurationMs`)
  const blinkSec = RING_CONFIG.timings.blinkDurationMs / 1000;
  if (rt.blinkT >= 0) {
    rt.blinkT += dt / blinkSec;
    if (rt.blinkT >= 0.48 && rt.pendingEye) {
      rt.eyeStyle = rt.pendingEye;
      rt.pendingEye = null;
    }
    if (rt.blinkT >= 1) {
      rt.blinkT = -1;
      if (rt.pendingDouble) {
        rt.pendingDouble = false;
        rt.blinkAt = rt.clock + 0.14;
      } else {
        const minS = RING_CONFIG.timings.blinkIntervalMinMs / 1000;
        const maxS = RING_CONFIG.timings.blinkIntervalMaxMs / 1000;
        rt.blinkAt = rt.clock + lerp(minS, maxS, rand());
        if (rand() < RING_CONFIG.timings.doubleBlinkChance) rt.pendingDouble = true;
      }
    }
  } else {
    if (rt.pendingEye) {
      rt.blinkT = 0;
    } else if (rt.clock >= rt.blinkAt && rt.target !== "sleep") {
      rt.blinkT = 0;
    }
  }

  // 3. Gaze direction (pointer tracking for touchLookDurationMs, else idle glances)
  const pointerActive = rt.pointer !== null && nowSec - rt.pointer.atSec < RING_TOUCH_LOOK_SEC;
  if (pointerActive && rt.pointer) {
    rt.lookT.x = clamp(rt.pointer.x, -1, 1);
    rt.lookT.y = clamp(rt.pointer.y, -1, 1);
  } else if (rt.clock >= rt.lookAt) {
    if (rt.target === "idle") {
      const a = rand() * TAU;
      const dist = 0.35 + rand() * 0.55;
      rt.lookT.x = Math.cos(a) * dist;
      rt.lookT.y = Math.sin(a) * dist * 0.65;
    } else {
      rt.lookT.x = 0;
      rt.lookT.y = 0;
    }
    const minG = RING_CONFIG.timings.glanceIntervalMinMs / 1000;
    const maxG = RING_CONFIG.timings.glanceIntervalMaxMs / 1000;
    rt.lookAt = rt.clock + lerp(minG, maxG, rand());
  }
  const lookEase = 1 - Math.exp(-dt * 8);
  rt.look.x += (rt.lookT.x - rt.look.x) * lookEase;
  rt.look.y += (rt.lookT.y - rt.look.y) * lookEase;

  rt.events = rt.events.filter((e) => rt.clock - e.t0 < 1.2);
}

function computeLunarOpticsAtAngle(
  angle: number,
  moonPhase: number,
  moonAmount: number,
  isTray: boolean,
  isLightTheme: boolean,
): { alpha: number; widthMult: number; earthshineMix: number } {
  if (moonAmount <= 0.001) {
    return { alpha: 1.0, widthMult: 1.0, earthshineMix: 0.0 };
  }
  const opt = RING_CONFIG.lunarOptics;
  const align = Math.cos(angle - opt.crescentCenterAngle);
  const crescentStrength = (1 - clamp(moonPhase, 0, 1)) * moonAmount;
  const litRaw = clamp(0.5 + align * 0.62 + (moonPhase - 0.5) * 1.08, 0, 1);
  const litFactor = Math.pow(litRaw, isTray ? 1.7 : 1.35);

  const minW = isTray ? opt.trayShadowWidthMin : opt.shadowWidthMin;
  const maxW = lerp(1.0, opt.litWidthBoost, crescentStrength);
  const widthMult = lerp(1.0, lerp(minW, maxW, litFactor), crescentStrength);

  const earthshineAlpha = isTray
    ? 0.05
    : isLightTheme
      ? opt.earthshineAlphaLight
      : opt.earthshineAlphaDark;
  const alpha = lerp(1.0, lerp(earthshineAlpha, 1.0, litFactor), crescentStrength);
  const earthshineMix = (1 - litFactor) * crescentStrength;
  return { alpha, widthMult, earthshineMix };
}

function computeRingRadiusAtAngle(
  angle: number,
  baseR: number,
  t: number,
  n: number,
  rotAngle: number,
  speechPulse: number,
  flinchStrength: number,
  flinchAngle: number,
): number {
  let r = baseR;

  if (n > RING_LISTEN.nQuiet + 0.001) r *= listenShape(angle - rotAngle, n);

  if (speechPulse > 0.001) {
    const wave = Math.sin(angle * 3 + t * 7.5) * 0.018 + Math.cos(angle * 2 - t * 5.2) * 0.014;
    r *= 1 + wave * speechPulse;
  }

  if (flinchStrength > 0.001) {
    const d = Math.abs(angleDiff(angle, flinchAngle));
    if (d < 0.9) {
      const bell = Math.cos((d / 0.9) * (Math.PI / 2));
      r *= 1 + bell * bell * 0.095 * flinchStrength;
    }
  }

  return r;
}

/**
 * Small PC ring parameters (`DESIGN.md §9 «Маленькие размеры на ПК»`, owner 2026-12-24 v2).
 * Variant B ("по DESIGN"): preserves young-moon crescent optics down to 20 px without wide blob glow.
 * Applies to PC rings < 96 px (smoothly blended 56..96 px); phone and phone widget are untouched.
 */
export const RING_SMALL_PC = {
  fullBelowPx: 56,
  fullFromPx: 96,
  litWidthRatio: 0.075,
  shadowWidthRatio: 0.022,
  minShadowWidthPx: 0.8,
  /** Keeps lit side >= 2x opposite side even at 20 px where shadow is clamped to 0.8 px. */
  minLitToShadowRatio: 2.05,
  shadowAlpha: 0.4,
  innerGlowDepthRatio: 0.10,
  innerGlowAlpha: 0.30,
  maxOuterLightRatio: 0.03,
  /** Loud voice brightens the core line on small rings without widening its glow. */
  loudBrightnessLift: 12,
} as const;

export interface SmallRingBlend {
  /** `0` at D <= 56 px (full small profile), `1` at D >= 96 px / phone / preserveFullGlow. */
  fullT: number;
  /** Logical CSS diameter used to determine the blend. */
  diameterCss: number;
  /** Lit crescent line width in device px (Variant B). */
  litLineWidthPx: number;
  /** Opposite (shadow) side line width in device px. */
  shadowLineWidthPx: number;
  /** Representative base line width in device px (for `work` / `think` / ripples). */
  smallLineWidthPx: number;
  /** Peak inward-only crescent glow opacity at the inner edge of the lit side. */
  innerGlowAlpha: number;
  /** Maximum inward glow depth in device px (`<= 0.10 * D`). */
  innerGlowDepthPx: number;
  /** Whether full-ring inner lunar disk and outer diffraction halo should be drawn. */
  drawDisk: boolean;
  drawHalo: boolean;
}

export function computeSmallRingBlend(
  diameterCss: number,
  variant: RingVariant,
  dpr: number,
  preserveFullGlow = false,
): SmallRingBlend {
  const safeD = Math.max(1, diameterCss);
  const fullT =
    variant === "phone" || preserveFullGlow
      ? 1
      : clamp((safeD - RING_SMALL_PC.fullBelowPx) / (RING_SMALL_PC.fullFromPx - RING_SMALL_PC.fullBelowPx), 0, 1);
  const shadowCss = Math.max(RING_SMALL_PC.minShadowWidthPx, RING_SMALL_PC.shadowWidthRatio * safeD);
  const litCss = Math.max(shadowCss * RING_SMALL_PC.minLitToShadowRatio, RING_SMALL_PC.litWidthRatio * safeD);
  const thick = RING_CONFIG.defaults.ringThickness;
  return {
    fullT,
    diameterCss: safeD,
    litLineWidthPx: litCss * dpr * thick,
    shadowLineWidthPx: shadowCss * dpr * thick,
    smallLineWidthPx: lerp(shadowCss, litCss, 0.52) * dpr * thick,
    innerGlowAlpha: RING_SMALL_PC.innerGlowAlpha,
    innerGlowDepthPx: RING_SMALL_PC.innerGlowDepthRatio * safeD * dpr,
    drawDisk: fullT > 0.001,
    drawHalo: fullT > 0.001,
  };
}

/** Computes small-ring crescent thickness & opacity at `angle` based on `moonPhase` (no steps). */
export function smallCrescentAtAngle(
  angle: number,
  moonPhase: number,
  moonAmount: number,
  isTray: boolean,
  blend: SmallRingBlend,
): { litFactor: number; lineWidth: number; alpha: number } {
  const opt = RING_CONFIG.lunarOptics;
  const idleRef = Math.max(0.001, (1 - RING_STATES.idle.moonPhase) * RING_CONFIG.defaults.moon);
  const crescentStrength = (1 - clamp(moonPhase, 0, 1)) * moonAmount;
  const relCrescent = clamp(crescentStrength / idleRef, 0, 1.35);
  const align = Math.cos(angle - opt.crescentCenterAngle);
  const litRaw = clamp(0.5 + align * 0.62 + (moonPhase - 0.5) * 1.08, 0, 1);
  const litFactor = Math.pow(litRaw, isTray ? 1.7 : 1.35);
  // Full moon (`happy`, moonPhase = 1): uniform balanced ring; crescent (`idle`, `sleep`): strong contrast.
  const weight = clamp(relCrescent, 0, 1);
  const fullMoonW = lerp(blend.shadowLineWidthPx, blend.litLineWidthPx, 0.55);
  const crescentW = lerp(blend.shadowLineWidthPx, blend.litLineWidthPx, litFactor);
  const lineWidth = lerp(fullMoonW, crescentW, weight);
  const alpha = lerp(1.0, lerp(RING_SMALL_PC.shadowAlpha, 1.0, litFactor), weight);
  return { litFactor: litFactor * weight, lineWidth, alpha };
}

export interface RenderRingOptions {
  variant: RingVariant;
  theme?: RingTheme;
  glow?: number;
  /** CSS pixels; the frame multiplies width and height by `dpr` once, to match `canvas.width` / `canvas.height`. */
  width: number;
  height: number;
  dpr: number;
  level: number;
  ringDiameterPx?: number;
  reducedMotion?: boolean;
  /** Keeps the full phone/widget glow profile regardless of diameter (used by phone AssistantWidget). */
  preserveFullGlow?: boolean;
}

/** CSS size of a canvas already sized in device pixels: what `renderRingFrame` takes as `width` / `height`. */
export function ringFrameSize(canvas: { width: number; height: number }, dpr: number): { width: number; height: number } {
  return { width: canvas.width / dpr, height: canvas.height / dpr };
}

export function renderRingFrame(
  ctx: CanvasRenderingContext2D,
  rt: RingRuntime,
  opts: RenderRingOptions,
): void {
  const {
    variant,
    theme = "dark",
    glow: glowProp,
    width,
    height,
    dpr,
    level,
    ringDiameterPx,
    reducedMotion = false,
    preserveFullGlow = false,
  } = opts;
  const light = theme === "light";
  const isPhone = variant === "phone";
  const isWidget = variant === "widget";
  const isTray = variant === "tray";

  const motionScale = reducedMotion ? 0.35 : 1.0;
  const speed = RING_CONFIG.defaults.speed * (reducedMotion ? 0.55 : 1.0);
  const t = rt.clock * speed;
  const stateAge = Math.max(0, rt.clock - rt.stateEnteredAtSec);

  const targetCfg = RING_STATES[rt.target];
  let [h, s, l] = rt.hsl;
  if (light) {
    l = clamp(l + RING_CONFIG.meta.lightThemeLightnessDelta, 18, 65);
    s = clamp(s * RING_CONFIG.meta.lightThemeSatMult + RING_CONFIG.meta.lightThemeSatAdd, 0, 100);
  }

  // `glowProp` comes from `resolveFaceGlow` (bright=1.2, soft=0.5, off=0); map 1.2 -> CONFIG.defaults.glow (0.95)
  const effectiveGlow = glowProp === undefined ? RING_CONFIG.defaults.glow : (glowProp / 1.2) * RING_CONFIG.defaults.glow;

  const pxW = width * dpr;
  const pxH = height * dpr;
  ctx.clearRect(0, 0, pxW, pxH);

  const minDim = Math.min(pxW, pxH);
  const segCount = isPhone
    ? RING_CONFIG.segments.phone
    : isTray
      ? RING_CONFIG.segments.tray24
      : RING_CONFIG.segments.widget44;

  const baseRadiusFactor = isPhone ? 0.31 : isTray ? 0.39 : 0.36;
  const baseR =
    isWidget && ringDiameterPx !== undefined && ringDiameterPx > 0
      ? ringDiameterPx * 0.5 * dpr
      : minDim * baseRadiusFactor * RING_CONFIG.defaults.ringSize;

  let cx = pxW * 0.5;
  let cy = pxH * 0.5;
  if (isPhone) {
    const driftScale = reducedMotion ? 0.4 : 1.0;
    cx += Math.sin(rt.clock * RING_CONFIG.burnInDrift.freqX) * minDim * RING_CONFIG.burnInDrift.ampX * driftScale;
    cy += Math.cos(rt.clock * RING_CONFIG.burnInDrift.freqY) * minDim * RING_CONFIG.burnInDrift.ampY * driftScale;
  }

  const lv = clamp(level, 0, 1);
  const dtVoice = clamp(rt.clock - rt.voiceAt, 0, 0.1);
  rt.voiceAt = rt.clock;
  if (dtVoice > 0) rt.voice = smoothVoice(rt.voice, rt.target === "listen" ? listenLoudness(lv) : lv, dtVoice);

  const breathWave = Math.sin((t * TAU) / targetCfg.breathPeriod);
  let breathScale = 1 + breathWave * targetCfg.breathAmp * motionScale;
  if (rt.target === "listen") {
    // The size does not change while listening: only the shape and the line follow the voice.
    breathScale = 1;
  }

  let speechPulse = 0;
  if (rt.target === "speak") {
    const cadence =
      Math.abs(Math.sin(t * 5.8)) * 0.55 +
      Math.abs(Math.sin(t * 11.3 + 0.7)) * 0.3 +
      Math.abs(Math.sin(t * 2.9)) * 0.15;
    speechPulse = cadence * motionScale;
    breathScale = 1 + speechPulse * 0.065;
  }

  let hopOffsetY = 0;
  if (rt.target === "happy" && stateAge < 0.75) {
    const p = stateAge / 0.75;
    hopOffsetY = -Math.sin(p * Math.PI) * baseR * targetCfg.hopAmp * motionScale;
  }

  let shudderX = 0;
  if (rt.target === "error" && !reducedMotion && stateAge < 0.55) {
    const decay = 1 - stateAge / 0.55;
    shudderX = Math.sin(stateAge * 58) * baseR * 0.045 * decay;
  }

  cx += shudderX;
  cy += hopOffsetY;
  const R = baseR * breathScale;

  const displayDiameterCss =
    isWidget && ringDiameterPx !== undefined && ringDiameterPx > 0
      ? ringDiameterPx
      : Math.min(width, height);
  const smallBlend = computeSmallRingBlend(displayDiameterCss, variant, dpr, preserveFullGlow);
  const fullT = smallBlend.fullT;
  const smallW = 1 - fullT;

  const listening = rt.voice * rt.squircleMorph;
  const fullBaseLineWidth =
    (1 + RING_LISTEN.thicker * listening) *
    (isPhone ? minDim * 0.0155 : isTray ? 2.1 * dpr : 2.4 * dpr) *
    RING_CONFIG.defaults.ringThickness;
  const baseLineWidth = lerp(smallBlend.smallLineWidthPx, fullBaseLineWidth, fullT);
  const smallVoiceLightLift = smallW * listening * RING_SMALL_PC.loudBrightnessLift;

  let flinchStrength = 0;
  if (isPhone) {
    const flinchAge = rt.clock - rt.touchFlinchAtSec;
    const flinchDur = RING_CONFIG.timings.touchFlinchDurationMs / 1000;
    if (flinchAge >= 0 && flinchAge < flinchDur) {
      const p = flinchAge / flinchDur;
      flinchStrength = Math.sin(p * Math.PI) * (1 - p * 0.35) * motionScale;
    }
  }

  ctx.save();
  ctx.lineCap = "round";
  ctx.lineJoin = "round";

  const moonAmt = RING_CONFIG.defaults.moon;

  // A. Pure lunar optics: inner wash & atmospheric diffraction halo (suppressed on PC rings <= 56 px)
  if (moonAmt > 0.01 && !isTray && effectiveGlow > 0.005 && (smallBlend.drawDisk || smallBlend.drawHalo)) {
    const opt = RING_CONFIG.lunarOptics;
    const litAngle = opt.crescentCenterAngle;

    if (smallBlend.drawDisk) {
      ctx.save();
      ctx.beginPath();
      ctx.arc(cx, cy, R * 0.985, 0, TAU);
      if (typeof ctx.clip === "function") ctx.clip();

      const phaseOffset = (1 - clamp(rt.moonPhase, 0, 1)) * 0.62;
      const gx = cx + Math.cos(litAngle) * R * phaseOffset;
      const gy = cy + Math.sin(litAngle) * R * phaseOffset;
      const grad = ctx.createRadialGradient(gx, gy, R * 0.08, gx, gy, R * (1.05 + rt.moonPhase * 0.35));

      const washBaseAlpha =
        (light ? opt.innerWashAlphaLight : opt.innerWashAlphaDark) *
        moonAmt *
        (rt.target === "muted" ? 0.35 : 1.0) *
        fullT;
      grad.addColorStop(0.0, hslStr(h, s * 0.72, light ? l : Math.min(92, l + 12), washBaseAlpha));
      grad.addColorStop(0.55, hslStr(h, s * 0.60, l, washBaseAlpha * 0.32));
      grad.addColorStop(1.0, hslStr(h, s * 0.50, l, 0));

      ctx.fillStyle = grad;
      ctx.fillRect(cx - R, cy - R, R * 2, R * 2);
      ctx.restore();
    }

    if (smallBlend.drawHalo && rt.target !== "muted" && effectiveGlow > 0.005) {
      const haloR = R * opt.haloOuterRadiusRatio;
      const haloBoost = rt.target === "happy" ? 1.5 : 1.0;
      const haloBase = light ? opt.haloAlphaLight : opt.haloAlphaDark;
      const haloAlpha = haloBase * moonAmt * clamp(effectiveGlow, 0.15, 1.5) * haloBoost * fullT;

      const haloGrad = ctx.createRadialGradient(cx, cy, R * 1.03, cx, cy, haloR * 1.12);
      haloGrad.addColorStop(0.0, hslStr(h, s * 0.65, l + 10, 0));
      haloGrad.addColorStop(0.58, hslStr(h, s * 0.75, l + 12, haloAlpha * 0.45));
      haloGrad.addColorStop(1.0, hslStr(h, s * 0.65, l + 10, 0));
      ctx.beginPath();
      ctx.arc(cx, cy, haloR * 1.12, 0, TAU);
      ctx.fillStyle = haloGrad;
      ctx.fill();

      ctx.beginPath();
      ctx.arc(cx, cy, haloR, 0, TAU);
      ctx.strokeStyle = hslStr(h, s * 0.72, l + 14, haloAlpha);
      ctx.lineWidth = Math.max(0.8 * dpr, baseLineWidth * 0.28);
      ctx.stroke();
    }
  }

  // B. Entry flash-wave (listen) & ripple waves (happy)
  // On small PC rings (< 96 px), keep waves strictly inside the canvas bounds (skip if they do not fit).
  const waveEdgeDist = Math.min(cx, pxW - cx, cy, pxH - cy);
  if (rt.target === "listen" && stateAge < 0.75 && !isTray) {
    const p = stateAge / 0.75;
    const waveLw = baseLineWidth * (1.2 - p * 0.7);
    const maxFitR = waveEdgeDist - waveLw * 0.5 - 0.5 * dpr;
    const rawWaveR = R * (1 + easeOutCubic(p) * 0.48);
    const waveR = fullT < 1 ? lerp(Math.min(rawWaveR, maxFitR), rawWaveR, fullT) : rawWaveR;
    const fits = fullT >= 1 || (maxFitR > R + 0.25 * dpr && waveR <= maxFitR + 0.01);
    if (fits) {
      const waveA = (1 - p) * (light ? 0.35 : 0.48);
      ctx.beginPath();
      ctx.arc(cx, cy, waveR, 0, TAU);
      ctx.strokeStyle = hslStr(h, s, l + 8, waveA);
      ctx.lineWidth = waveLw;
      ctx.stroke();
    }
  }

  if (rt.target === "happy" && !isTray) {
    for (let w = 0; w < 3; w++) {
      const age = stateAge - w * 0.22;
      if (age > 0 && age < 1.15) {
        const p = age / 1.15;
        const waveLw = Math.max(1 * dpr, baseLineWidth * (1 - p * 0.6));
        const maxFitR = waveEdgeDist - waveLw * 0.5 - 0.5 * dpr;
        const rawWaveR = R * (1 + easeOutCubic(p) * 0.58);
        const waveR = fullT < 1 ? lerp(Math.min(rawWaveR, maxFitR), rawWaveR, fullT) : rawWaveR;
        const fits = fullT >= 1 || (maxFitR > R + 0.25 * dpr && waveR <= maxFitR + 0.01);
        if (fits) {
          const waveA = (1 - p) * (light ? 0.3 : 0.42);
          ctx.beginPath();
          ctx.arc(cx, cy, waveR, 0, TAU);
          ctx.strokeStyle = hslStr(h, s, l + 6, waveA);
          ctx.lineWidth = waveLw;
          ctx.stroke();
        }
      }
    }
  }

  // C. Sleep twinkling stars & floating "z"
  if (rt.target === "sleep" && !isTray) {
    for (const st of RING_CONFIG.sleepStars) {
      const twinkle = 0.25 + 0.75 * (0.5 + 0.5 * Math.sin(t * 1.4 + st.phase));
      const sx = cx + Math.cos(st.angle) * R * st.dist;
      const sy = cy + Math.sin(st.angle) * R * st.dist;
      const sr = (isPhone ? 2.1 * dpr : 1.1 * dpr) * st.size;
      ctx.beginPath();
      ctx.arc(sx, sy, sr, 0, TAU);
      ctx.fillStyle = hslStr(h, s * 0.6, l + 22, twinkle * 0.65);
      ctx.fill();
    }

    if (isPhone) {
      ctx.save();
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      for (let z = 0; z < 3; z++) {
        const cycle = (t * 0.26 + z * 0.33) % 1;
        const zx = cx + R * 0.72 + Math.sin(cycle * TAU) * R * 0.08 + cycle * R * 0.22;
        const zy = cy - R * 0.45 - cycle * R * 0.62;
        const za = Math.sin(cycle * Math.PI) * 0.55;
        const fontSize = Math.round(R * (0.14 + cycle * 0.08));
        ctx.font = `600 ${fontSize}px system-ui, -apple-system, "Segoe UI", sans-serif`;
        ctx.fillStyle = hslStr(h, s * 0.7, l + 16, za);
        ctx.fillText("z", zx, zy);
      }
      ctx.restore();
    }
  }

  // D. Ring rendering (crescent moon optics + inward-only light on PC rings <= 56 px; smooth 56..96 px)
  const rawPasses = light ? RING_CONFIG.meta.lightGlowPasses : RING_CONFIG.glowPasses;
  const passes = rawPasses.map((p, idx) => {
    const fullWidthMult = idx < 2 ? p.widthMult * clamp(effectiveGlow, 0.2, 1.8) : 1.0;
    const fullAlpha = idx < 2 ? p.alpha * clamp(effectiveGlow, 0, 1.8) : 1.0;
    const smallAlpha = idx < 2 ? 0 : 1.0;
    const smallWidthMult = 1.0;
    return {
      widthMult: lerp(smallWidthMult, fullWidthMult, fullT),
      alpha: lerp(smallAlpha, fullAlpha, fullT),
      lift: light && idx < 2 ? RING_CONFIG.meta.lightGlowLightnessLift : 0,
      isHalo: idx < 2,
    };
  });

  const shapeN = RING_LISTEN.nQuiet + (RING_LISTEN.nLoud - RING_LISTEN.nQuiet) * listening;
  const rotAngle = rt.squircleMorph > 0.01 && !reducedMotion ? (rt.clock / RING_LISTEN.turnSec) * TAU : 0;
  const glintAngle = (t * targetCfg.glintSpeed * 2.2) % TAU;

  // D0. Soft inward-only crescent light on small PC rings (clipped strictly inside centerline R; zero near eyes).
  // Skip on `think` (moving comets) and `work` (clockwise progress arc) where there is no static top-left crescent.
  if (smallW > 0.001 && effectiveGlow > 0.005 && rt.target !== "think" && rt.target !== "work") {
    const glowScale = clamp(effectiveGlow / RING_CONFIG.defaults.glow, 0, 1);
    const peakAlpha =
      smallBlend.innerGlowAlpha *
      glowScale *
      smallW *
      (light ? 0.55 : 1.0) *
      (rt.target === "muted" ? 0.25 : 1.0);
    if (peakAlpha > 0.005) {
      // Overlapping layers composite smoothly to <= peakAlpha right at the crescent edge, reaching 0 at 0.10*D.
      const innerLayers = [
        { depthFrac: 1.0, alphaFrac: 0.18 },
        { depthFrac: 0.70, alphaFrac: 0.24 },
        { depthFrac: 0.42, alphaFrac: 0.30 },
        { depthFrac: 0.18, alphaFrac: 0.36 },
      ];
      ctx.save();
      ctx.beginPath();
      for (let i = 0; i <= segCount; i++) {
        const ang = (i / segCount) * TAU;
        const rEdge = computeRingRadiusAtAngle(ang, R, t, shapeN, rotAngle, speechPulse, flinchStrength, rt.touchAngle);
        const x = cx + Math.cos(ang) * rEdge;
        const y = cy + Math.sin(ang) * rEdge;
        if (i === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      if (typeof ctx.closePath === "function") ctx.closePath();
      if (typeof ctx.clip === "function") ctx.clip();

      for (const layer of innerLayers) {
        ctx.lineWidth = Math.max(0.7 * dpr, smallBlend.innerGlowDepthPx * layer.depthFrac * 2);
        for (let i = 0; i < segCount; i++) {
          const a0 = (i / segCount) * TAU;
          const a1 = ((i + 1.08) / segCount) * TAU;
          const aMid = (a0 + a1) * 0.5;
          const sm = smallCrescentAtAngle(aMid, rt.moonPhase, moonAmt, isTray, smallBlend);
          const litMask = Math.pow(clamp((sm.litFactor - 0.12) / 0.88, 0, 1), 1.6);
          if (litMask < 0.02) continue;
          const alpha = peakAlpha * layer.alphaFrac * litMask;
          if (alpha < 0.01) continue;
          const r0 = computeRingRadiusAtAngle(a0, R, t, shapeN, rotAngle, speechPulse, flinchStrength, rt.touchAngle);
          const r1 = computeRingRadiusAtAngle(a1, R, t, shapeN, rotAngle, speechPulse, flinchStrength, rt.touchAngle);
          ctx.beginPath();
          ctx.moveTo(cx + Math.cos(a0) * r0, cy + Math.sin(a0) * r0);
          ctx.lineTo(cx + Math.cos(a1) * r1, cy + Math.sin(a1) * r1);
          ctx.strokeStyle = hslStr(h, s * 0.85, light ? l : Math.min(94, l + 10 + smallVoiceLightLift), alpha);
          ctx.stroke();
        }
      }
      ctx.restore();
    }
  }

  const drawRing = (key: RingState, weight: number) => {
    const cfgK = RING_STATES[key];
    if (key === "think") {
      // Quiet full contour on small PC rings so comets never look like disconnected floating arcs.
      if (smallW > 0.001) {
        ctx.beginPath();
        ctx.arc(cx, cy, R, 0, TAU);
        ctx.strokeStyle = hslStr(h, s * 0.8, light ? l : l + 4, 0.2 * smallW * weight);
        ctx.lineWidth = Math.max(0.8 * dpr, smallBlend.shadowLineWidthPx);
        ctx.stroke();
      }
      const comets = [
        { dir: 1, speed: 1.9, offset: 0, len: 1.15 },
        { dir: -1, speed: 1.5, offset: 2.1, len: 1.05 },
        { dir: 1, speed: 2.3, offset: 4.2, len: 0.75 },
      ];
      const cometSegs = Math.max(14, Math.floor(segCount / 6));
      for (const pass of passes) {
        if (pass.alpha <= 0.005) continue;
        for (const cm of comets) {
          const head = cm.offset + t * cm.speed * cm.dir;
          for (let i = 0; i < cometSegs; i++) {
            const frac0 = i / cometSegs;
            const frac1 = (i + 1) / cometSegs;
            const a0 = head - cm.dir * cm.len * frac0;
            const a1 = head - cm.dir * cm.len * frac1;
            const tailAlpha = Math.pow(1 - frac0, 1.7);
            const optics = computeLunarOpticsAtAngle(a0, rt.moonPhase, moonAmt, isTray, light);
            const sm = smallCrescentAtAngle(a0, rt.moonPhase, moonAmt, isTray, smallBlend);
            const alpha = tailAlpha * pass.alpha * weight * lerp(sm.alpha, lerp(0.55, 1, optics.alpha), fullT);
            if (alpha < 0.01) continue;
            ctx.lineWidth = lerp(pass.isHalo ? baseLineWidth * pass.widthMult : sm.lineWidth, baseLineWidth * pass.widthMult, fullT);
            ctx.beginPath();
            ctx.moveTo(cx + Math.cos(a0) * R, cy + Math.sin(a0) * R);
            ctx.lineTo(cx + Math.cos(a1) * R, cy + Math.sin(a1) * R);
            ctx.strokeStyle = hslStr(h, s, l + (1 - frac0) * 10 + pass.lift, alpha);
            ctx.stroke();
          }
        }
      }
      return;
    }

    if (key === "work") {
      const startAng = -Math.PI / 2;
      const endAng = startAng + Math.max(0.06, rt.progress * TAU);
      ctx.beginPath();
      ctx.arc(cx, cy, R, 0, TAU);
      ctx.strokeStyle = hslStr(h + RING_CONFIG.lunarOptics.earthshineHueShift, s * 0.35, l, (light ? 0.15 : 0.18) * weight);
      ctx.lineWidth = lerp(smallBlend.shadowLineWidthPx, baseLineWidth * 0.65, fullT);
      ctx.stroke();

      for (let pIdx = 0; pIdx < passes.length; pIdx++) {
        const pass = passes[pIdx]!;
        if (pass.alpha <= 0.005) continue;
        ctx.beginPath();
        ctx.arc(cx, cy, R, startAng, endAng);
        ctx.strokeStyle = hslStr(h, s, l + (pIdx === passes.length - 1 ? 4 : 0) + pass.lift, pass.alpha * weight);
        ctx.lineWidth = lerp(pass.isHalo ? baseLineWidth * pass.widthMult : smallBlend.litLineWidthPx * 0.85, baseLineWidth * pass.widthMult, fullT);
        ctx.stroke();
      }
      return;
    }

    const isClarify = key === "ask";
    const isMuted = key === "muted";
    const isError = key === "error";
    const gapCenter = RING_ASK_GAP_ANGLE;
    const gapHalf = 0.26;

    for (const pass of passes) {
      if (pass.alpha <= 0.005) continue;
      for (let i = 0; i < segCount; i++) {
        if (isMuted && Math.floor(i / (segCount / 24)) % 2 === 1) continue;
        const a0 = (i / segCount) * TAU;
        const a1 = ((i + 1.06) / segCount) * TAU;
        const aMid = (a0 + a1) * 0.5;

        if (isClarify && Math.abs(angleDiff(aMid, gapCenter)) < gapHalf) continue;

        let glitchShift = 0;
        if (isError) {
          const chunk = Math.floor(i / (segCount / 14));
          const tick = Math.floor(t * (reducedMotion ? 2 : 7));
          const hash = Math.sin(chunk * 12.9898 + tick * 78.233) * 43758.5453;
          const frac = hash - Math.floor(hash);
          if (frac < 0.18) continue;
          if (!reducedMotion && frac > 0.78) {
            glitchShift = (frac - 0.88) * R * 0.35;
          }
        }

        const r0 = computeRingRadiusAtAngle(a0, R + glitchShift, t, shapeN, rotAngle, speechPulse, flinchStrength, rt.touchAngle);
        const r1 = computeRingRadiusAtAngle(a1, R + glitchShift, t, shapeN, rotAngle, speechPulse, flinchStrength, rt.touchAngle);
        const optics = computeLunarOpticsAtAngle(aMid, rt.moonPhase, moonAmt, isTray, light);
        const sm = smallCrescentAtAngle(aMid, rt.moonPhase, moonAmt, isTray, smallBlend);

        let glintBoost = 0;
        if (cfgK.glintSpeed > 0 && !isTray) {
          const dGlint = Math.abs(angleDiff(aMid, glintAngle));
          if (dGlint < 0.45) {
            glintBoost = Math.pow(1 - dGlint / 0.45, 2) * 0.44 * (1 - optics.earthshineMix * 0.7);
          }
        }

        const baseSegAlpha = lerp(sm.alpha, optics.alpha, fullT);
        const segAlpha = clamp(baseSegAlpha + glintBoost, 0.04, 1.0) * pass.alpha * weight;
        if (segAlpha < 0.015) continue;

        const segHue = h + optics.earthshineMix * RING_CONFIG.lunarOptics.earthshineHueShift;
        const segSat = s * (1 - optics.earthshineMix * 0.35);
        const voiceLift = pass.isHalo ? 0 : smallVoiceLightLift;
        const segLight = l + glintBoost * 24 - optics.earthshineMix * 6 + voiceLift;

        const fullLw = Math.max(0.7 * dpr, baseLineWidth * pass.widthMult * optics.widthMult);
        ctx.lineWidth = Math.max(0.7 * dpr, pass.isHalo ? fullLw : lerp(sm.lineWidth, fullLw, fullT));
        ctx.beginPath();
        ctx.moveTo(cx + Math.cos(a0) * r0, cy + Math.sin(a0) * r0);
        ctx.lineTo(cx + Math.cos(a1) * r1, cy + Math.sin(a1) * r1);
        ctx.strokeStyle = hslStr(segHue, segSat, segLight + pass.lift, segAlpha);
        ctx.stroke();
      }
    }

    if (isClarify && !isTray) {
      const qx = cx + Math.cos(gapCenter) * R;
      const qy = cy + Math.sin(gapCenter) * R;
      ctx.save();
      ctx.font = `700 ${Math.round(R * 0.30)}px system-ui, -apple-system, "Segoe UI", sans-serif`;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillStyle = hslStr(h, s, l + 10, 0.96 * weight);
      ctx.fillText("?", qx, qy);
      ctx.restore();
    }
  };

  const eT = easeInOutQuad(rt.transitionT);
  if (eT < 1 && rt.prev !== rt.target) drawRing(rt.prev, 1 - eT);
  drawRing(rt.target, eT < 1 ? eT : 1);

  // E. Expressive eyes (not drawn on 24 px tray)
  if (!isTray) {
    const blink = rt.blinkT >= 0 ? Math.sin(rt.blinkT * Math.PI) : 0;
    const shape = rt.eyeStyle;
    const eyeDist = R * 0.30 * RING_CONFIG.defaults.eyeSpacing;
    const eyeR = R * 0.095 * RING_CONFIG.defaults.eyeSize;

    let gx = rt.look.x * R * 0.11;
    let gy = rt.look.y * R * 0.08;
    if (shape === "think") {
      gx = Math.sin(t * 1.45) * R * 0.14 * motionScale;
      gy = -R * 0.11 * motionScale;
    } else if (shape === "speak") {
      gy += Math.sin(t * 4.6) * R * 0.045 * motionScale;
    } else if (shape === "work") {
      const tipAng = -Math.PI / 2 + rt.progress * TAU;
      gx = Math.cos(tipAng) * R * 0.13;
      gy = Math.sin(tipAng) * R * 0.13;
    } else if (shape === "sleep") {
      gx = 0;
      gy = R * 0.03;
    }

    ctx.save();
    ctx.translate(cx + gx, cy + gy);
    if (Math.abs(rt.tiltDeg) > 0.05) {
      ctx.rotate((rt.tiltDeg * Math.PI) / 180);
    }

    const eyeColor = hslStr(h, s * 0.9, light ? l : Math.min(94, l + 16), 0.96);
    const eyeStrokeW = Math.max(1.8 * dpr, eyeR * 0.42);
    const positions = [-eyeDist, eyeDist];

    for (let i = 0; i < 2; i++) {
      const ex = positions[i]!;
      const isLeft = i === 0;
      ctx.save();
      ctx.translate(ex, 0);
      if ((shape === "happy" || shape === "sleep" || shape === "error" || shape === "muted") && typeof ctx.scale === "function") {
        ctx.scale(1, Math.max(0.1, 1 - blink * 0.9));
      }

      if (shape === "happy") {
        ctx.beginPath();
        ctx.arc(0, eyeR * 0.25, eyeR * 1.05, Math.PI * 1.15, Math.PI * 1.85);
        ctx.strokeStyle = eyeColor;
        ctx.lineWidth = eyeStrokeW;
        ctx.stroke();
      } else if (shape === "sleep") {
        ctx.beginPath();
        ctx.arc(0, -eyeR * 0.15, eyeR * 1.0, Math.PI * 0.18, Math.PI * 0.82);
        ctx.strokeStyle = eyeColor;
        ctx.lineWidth = eyeStrokeW * 0.9;
        ctx.stroke();
      } else if (shape === "error") {
        ctx.rotate(isLeft ? -0.34 : 0.34);
        ctx.beginPath();
        ctx.moveTo(-eyeR * 1.05, 0);
        ctx.lineTo(eyeR * 1.05, 0);
        ctx.strokeStyle = eyeColor;
        ctx.lineWidth = eyeStrokeW;
        ctx.stroke();
      } else if (shape === "muted") {
        ctx.beginPath();
        ctx.arc(0, 0, eyeR * 0.95, 0, Math.PI);
        if (typeof ctx.closePath === "function") ctx.closePath();
        ctx.fillStyle = eyeColor;
        ctx.fill();
      } else {
        const scaleY = Math.max(0.12, 1 - blink * 0.88);
        const scaleX = 1 + blink * 0.14;
        const ry = eyeR * (shape === "listen" ? 1.18 : 1.08) * scaleY;
        const rx = eyeR * 0.92 * scaleX;
        ctx.beginPath();
        ctx.ellipse(0, 0, rx, ry, 0, 0, TAU);
        ctx.fillStyle = eyeColor;
        ctx.fill();
      }
      ctx.restore();
    }
    ctx.restore();
  }

  ctx.restore();
}

export function faceInfoToRingState(face: FaceInfo | undefined): {
  state: RingState;
  progress: number;
} {
  if (!face) return { state: "idle", progress: 0 };
  switch (face.state) {
    case "listen":
    case "think":
    case "speak":
    case "happy":
    case "ask":
    case "error":
    case "work":
    case "muted":
    case "sleep":
      return { state: face.state, progress: clamp(face.progress ?? 0, 0, 1) };
    default:
      return { state: "idle", progress: 0 };
  }
}

export function ringStateFromIsland(
  island: IslandEvent | undefined,
  face?: FaceInfo,
): { ringState: RingState; progress?: number; isError: boolean; isMusic: boolean } {
  const voice = island?.voice;
  if (face) {
    const { state, progress } = faceInfoToRingState(face);
    return {
      ringState: state,
      progress: state === "work" ? progress : undefined,
      isError: state === "error",
      isMusic: state === "idle" && Boolean(island?.playing ?? island?.lyrics?.playing),
    };
  }
  if (voice?.active) {
    const p = voice.phase;
    if (p === "error") return { ringState: "error", isError: true, isMusic: false };
    if (p === "confirm") return { ringState: "ask", isError: false, isMusic: false };
    if (p === "listening" || p === "recognizing") return { ringState: "listen", isError: false, isMusic: false };
    if (p === "thinking") return { ringState: "think", isError: false, isMusic: false };
    if (p === "speaking") return { ringState: "speak", isError: false, isMusic: false };
    if (p === "done") return { ringState: "happy", isError: false, isMusic: false };
    if (p === "loading") {
      const pct = voice.download?.pct;
      return { ringState: "work", progress: typeof pct === "number" ? clamp(pct / 100, 0, 1) : 0.35, isError: false, isMusic: false };
    }
  }
  const hasMusic = Boolean(island?.playing ?? island?.lyrics?.playing);
  return { ringState: "idle", isError: false, isMusic: hasMusic };
}

export function ringStateFromPhone(
  phase: "idle" | "listening" | "recognizing" | "thinking" | "speaking" | "confirm" | "done" | "error",
  muted = false,
  recording = false,
): RingState {
  if (muted) return "muted";
  if (recording || phase === "listening" || phase === "recognizing") return "listen";
  if (phase === "thinking") return "think";
  if (phase === "speaking") return "speak";
  if (phase === "confirm") return "ask";
  if (phase === "done") return "happy";
  if (phase === "error") return "error";
  return "idle";
}

export function ringStateLabel(state: RingState, progress = 0): string {
  if (state === "work") return t("ring.state.work", { pct: Math.round(clamp(progress, 0, 1) * 100) });
  return t(`ring.state.${state}`);
}

export function formatWorkCaption(caption: string | null | undefined, progress: number | undefined): string {
  const pct = `${Math.round(clamp(progress ?? 0, 0, 1) * 100)}%`;
  if (!caption) return pct;
  return caption.includes("{pct}") ? caption.replace("{pct}", pct.replace("%", "")) : `${caption} ${pct}`;
}

export function ringThemeForApp(theme: string): RingTheme {
  return theme === "light" ? "light" : "dark";
}
