import { useEffect, useRef, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import { t } from "@aisana/shared";
import {
  clamp,
  createRingRuntime,
  effectiveRingState,
  formatWorkCaption,
  onRingPointerDown,
  onRingPointerMove,
  renderRingFrame,
  ringFrameSize,
  snapRingRuntime,
  stepRingRuntime,
  type RingState,
  type RingTheme,
  type RingVariant,
} from "./ringModel";
import "./ring.css";

export interface RingFaceProps {
  state: RingState;
  variant?: RingVariant;
  /** Element background theme (`DESIGN.md §9 «Светлый фон»`); defaults to `"dark"`. */
  theme?: RingTheme;
  /** Glow multiplier (`1.2` bright default, `0.5` soft, `0` off; `DESIGN.md §9 / §9.3`). */
  glow?: number;
  /** CSS diameter in px for `mini` (default 44) and `tray` (default 24). */
  size?: number;
  /** Task progress 0..1 when `state === "work"`. */
  progress?: number;
  /** Audio level 0..1 for `listen` and `speak`. */
  level?: number;
  /** Exact resting ring diameter in CSS px for `widget` variant (`DESIGN.md §9.1`). */
  ringDiameterPx?: number;
  /** Live audio level reader called each animation frame (avoids React re-renders). */
  levelSource?: () => number;
  /** Caption shown below the ring in `phone` variant; falls back to localized state label when omitted. */
  caption?: string | null;
  paused?: boolean;
  staticFrame?: boolean;
  /** Deterministic freeze timestamp in seconds (used by tests & visual baselines). */
  freezeAtSec?: number;
  /** Enables pointer look, ring shudder, and double-tap joy in `phone` variant (default true). */
  interactive?: boolean;
  onDoubleTap?: () => void;
  /** Frame rate cap <= 60 fps (DESIGN.md §9). */
  maxFps?: number;
  /** Keeps full phone/widget glow regardless of diameter (phone AssistantWidget). */
  preserveFullGlow?: boolean;
  "aria-label"?: string;
  className?: string;
}

const DEFAULT_SIZE: Record<RingVariant, number> = {
  phone: 340,
  mini: 44,
  tray: 24,
  widget: 96,
};

/**
 * Shared "Кольцо" (Ring) voice assistant character component (`DESIGN.md §9`).
 * Renders identically across phone voice/screensaver (full-screen), PC island & tray mini-panel (44 px),
 * and tray icons (24 px static frames).
 */
export default function RingFace({
  state,
  variant = "mini",
  theme = "dark",
  glow,
  size,
  progress = 0,
  level = 0,
  ringDiameterPx,
  levelSource,
  caption,
  paused = false,
  staticFrame = false,
  freezeAtSec,
  interactive,
  onDoubleTap,
  maxFps = 60,
  preserveFullGlow = false,
  "aria-label": ariaLabel,
  className,
}: RingFaceProps) {
  const rootRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const rtRef = useRef(createRingRuntime(state, progress));

  const [inView, setInView] = useState(true);
  const [docVisible, setDocVisible] = useState(() =>
    typeof document === "undefined" ? true : document.visibilityState !== "hidden",
  );
  const [reducedMotion, setReducedMotion] = useState(() =>
    typeof window !== "undefined" && typeof window.matchMedia === "function"
      ? window.matchMedia("(prefers-reduced-motion: reduce)").matches
      : false,
  );
  const [localHappy, setLocalHappy] = useState(false);

  const propsRef = useRef({
    state,
    variant,
    theme,
    glow,
    progress,
    level,
    ringDiameterPx,
    levelSource,
    staticFrame,
    freezeAtSec,
    maxFps,
    preserveFullGlow,
    reducedMotion,
  });
  propsRef.current = {
    state,
    variant,
    theme,
    glow,
    progress,
    level,
    ringDiameterPx,
    levelSource,
    staticFrame,
    freezeAtSec,
    maxFps,
    preserveFullGlow,
    reducedMotion,
  };

  const happyTimerRef = useRef<number | null>(null);
  const localHappyRef = useRef(false);
  localHappyRef.current = localHappy;
  const onDoubleTapRef = useRef(onDoubleTap);
  onDoubleTapRef.current = onDoubleTap;
  useEffect(
    () => () => {
      if (happyTimerRef.current !== null && typeof window !== "undefined") {
        window.clearTimeout(happyTimerRef.current);
      }
    },
    [],
  );

  useEffect(() => {
    if (state !== "idle") setLocalHappy(false);
  }, [state]);

  useEffect(() => {
    if (typeof document === "undefined") return;
    const onVis = () => setDocVisible(document.visibilityState !== "hidden");
    document.addEventListener("visibilitychange", onVis);
    return () => document.removeEventListener("visibilitychange", onVis);
  }, []);

  useEffect(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return;
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    const onChange = () => setReducedMotion(mq.matches);
    mq.addEventListener?.("change", onChange);
    return () => mq.removeEventListener?.("change", onChange);
  }, []);

  useEffect(() => {
    const el = rootRef.current;
    if (!el || typeof IntersectionObserver === "undefined") return;
    const obs = new IntersectionObserver((entries) => {
      const entry = entries[0];
      if (entry) setInView(entry.isIntersecting);
    });
    obs.observe(el);
    return () => obs.disconnect();
  }, []);

  // A running loop reads the newest level itself: restarting it for every level (20 a second) slowed the animation down.
  // Only a picture that stands still has to be drawn again.
  const still = staticFrame || typeof freezeAtSec === "number" || paused || !docVisible || !inView;
  const stillKey = still ? `${level}:${progress}` : "";

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const fit = () => {
      const dpr = Math.min(typeof window !== "undefined" ? window.devicePixelRatio || 1 : 1, 2);
      const rect = canvas.getBoundingClientRect();
      const pxSize = size ?? DEFAULT_SIZE[variant];
      const w = rect.width || (variant === "phone" ? 340 : pxSize);
      const h = rect.height || (variant === "phone" ? 640 : pxSize);
      const nextW = Math.max(1, Math.round(w * dpr));
      const nextH = Math.max(1, Math.round(h * dpr));
      if (canvas.width !== nextW || canvas.height !== nextH) {
        canvas.width = nextW;
        canvas.height = nextH;
      }
      return dpr;
    };

    fit();
    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(fit) : null;
    ro?.observe(canvas);

    const drawCurrent = (dpr: number) => {
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      const p = propsRef.current;
      const lv = clamp(p.levelSource ? p.levelSource() : p.level, 0, 1);
      // renderRingFrame takes CSS pixels and scales by dpr itself, exactly once.
      renderRingFrame(ctx, rtRef.current, {
        variant: p.variant,
        theme: p.theme,
        glow: p.glow,
        ...ringFrameSize(canvas, dpr),
        dpr,
        level: lv,
        ringDiameterPx: p.ringDiameterPx,
        preserveFullGlow: p.preserveFullGlow,
        reducedMotion: p.reducedMotion,
      });
    };

    if (staticFrame || typeof freezeAtSec === "number") {
      const tFreeze = typeof freezeAtSec === "number" ? freezeAtSec : 0;
      snapRingRuntime(rtRef.current, state, tFreeze, progress, clamp(levelSource ? levelSource() : level, 0, 1));
      drawCurrent(fit());
      return () => ro?.disconnect();
    }

    if (paused || !docVisible || !inView) {
      drawCurrent(fit());
      return () => ro?.disconnect();
    }

    let rafId = 0;
    let lastNow = performance.now() / 1000;
    let lastDrawMs = -Infinity;

    const frame = (ms: number) => {
      const p = propsRef.current;
      const minInterval = 1000 / Math.min(60, Math.max(1, p.maxFps));
      if (ms - lastDrawMs >= minInterval - 0.5) {
        lastDrawMs = ms;
        const nowSec = ms / 1000;
        const dt = nowSec - lastNow;
        lastNow = nowSec;
        stepRingRuntime(rtRef.current, dt, nowSec, p.state, p.progress, p.reducedMotion);
        const eff = effectiveRingState(p.state, rtRef.current, nowSec);
        if (localHappyRef.current && eff !== "happy") setLocalHappy(false);
        const dpr = Math.min(typeof window !== "undefined" ? window.devicePixelRatio || 1 : 1, 2);
        drawCurrent(dpr);
      }
      rafId = requestAnimationFrame(frame);
    };

    rafId = requestAnimationFrame(frame);
    return () => {
      cancelAnimationFrame(rafId);
      ro?.disconnect();
    };
  }, [variant, theme, glow, ringDiameterPx, size, state, stillKey, paused, staticFrame, freezeAtSec, docVisible, inView, preserveFullGlow, reducedMotion]);

  const canTouch = interactive ?? variant === "phone";

  const handlePointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (!canTouch) return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    onRingPointerMove(rtRef.current, e.clientX, e.clientY, canvas.getBoundingClientRect(), performance.now() / 1000);
  };

  const handlePointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (!canTouch) return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const happyTriggered = onRingPointerDown(
      rtRef.current,
      e.clientX,
      e.clientY,
      canvas.getBoundingClientRect(),
      performance.now() / 1000,
      reducedMotion,
    );
    if (happyTriggered) {
      setLocalHappy(true);
      if (happyTimerRef.current !== null && typeof window !== "undefined") {
        window.clearTimeout(happyTimerRef.current);
      }
      if (typeof window !== "undefined") {
        happyTimerRef.current = window.setTimeout(() => {
          happyTimerRef.current = null;
          setLocalHappy(false);
        }, 1500);
      }
      onDoubleTap?.();
    }
  };

  const shownState: RingState = state === "idle" && localHappy ? "happy" : state;
  const pxSize = size ?? DEFAULT_SIZE[variant];
  const dimStyle = variant === "phone" ? undefined : { width: pxSize, height: pxSize };

  const pctNum = Math.round(clamp(progress, 0, 1) * 100);
  let shownCaption =
    caption === undefined
      ? shownState === "work"
        ? t("ring.state.work", { pct: pctNum })
        : t(`ring.state.${shownState}`)
      : caption;
  if (variant === "phone" && shownState === "work" && caption !== undefined && caption !== null) {
    shownCaption = formatWorkCaption(caption, progress);
  }

  return (
    <div
      ref={rootRef}
      className={`ring-face is-${variant}${className ? ` ${className}` : ""}`}
      style={dimStyle}
      data-ring-state={shownState}
      data-ring-variant={variant}
      data-ring-theme={theme}
      role="img"
      aria-label={ariaLabel ?? t("ring.aria")}
      onPointerMove={handlePointerMove}
      onPointerDown={handlePointerDown}
    >
      <canvas ref={canvasRef} className="ring-face-canvas" />
      {variant === "phone" && shownCaption && (
        <div className={`ring-face-caption${shownState === "sleep" ? " is-sleep" : ""}`}>
          {shownCaption}
        </div>
      )}
    </div>
  );
}
