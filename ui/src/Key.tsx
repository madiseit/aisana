import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import { useDeckEnv } from "./deckEnv";
import { faceLayout } from "./faceLayout";
import Icon from "./Icon";
import { useTile } from "./useTile";
import { useDeckMetrics } from "./metricsContext";
import { colorVars, luminance, matteColorVars, parseHex } from "./theme/colors";
import { DOUBLE_TAP_MS, GESTURE_HOLD_MS, KeyGestureController, type GestureVisualPhase } from "./keyGesture";

export { DOUBLE_TAP_MS, GESTURE_HOLD_MS };

const KEY_ICON_SHARE = 0.4;
const CAPTION_FULL_FROM_PX = 64;
const OK_MS = 300;
const ERROR_MS = 1500;

type Phase = GestureVisualPhase | "pending" | "ok" | "error";

export interface KeyProps {
  /** Sent to the PC on a tap (T10.5 states, error toasts); disabled while offline. */
  actionId?: string;
  /** M44: optional action sent on double tap (280 ms window). */
  doubleActionId?: string;
  /** M44: optional action sent on 500 ms hold (forbidden with `confirm`). */
  holdActionId?: string;
  /** Called on a tap when there is no `actionId` (page navigation, opening a popup group); gets the key's box. */
  onTap?: (box: DOMRect) => void;
  /** Called after the action of this key succeeded (`actionId` + popup: the group opens now); gets the key's box. */
  onPressed?: (box: DOMRect) => void;
  /** Hold 800 ms instead of tapping. */
  confirm?: boolean;
  icon?: string;
  label?: string;
  color?: string;
  /** Key side in px. Without it the key is one grid cell. */
  side?: number;
  /** Small `›` in the corner: the key opens another page. */
  chevron?: boolean;
  /** Small `•••` in the corner: the key opens a popup group. */
  dots?: boolean;
  /** `full`: the icon fills the key like an app icon on a home screen (DESIGN.md 2.1). */
  face?: "standard" | "full";
  /** The variable the key follows does not exist (no OBS, no microphone): the key is drawn at 0.45, and still works (DESIGN.md 2.4). */
  noData?: boolean;
  /** A red dot in the top left corner that blinks once a second: recording or on air (DESIGN.md 2.4). */
  liveDot?: boolean;
  /** Bound boolean variable is `true` (toggled on): Studio lights up the key & indicator (DESIGN.md 1.2a). */
  active?: boolean;
  /** Key has a stateful binding (`toggle`, `toggleVar`, mic, etc.) and shows the 12x3 LED in Studio. */
  toggleable?: boolean;
}

/** The corner mark of a `full` key sits on a dark disc of 0.2 x side (DESIGN.md 2.1). */
function discStyle(side: number, font: number): CSSProperties {
  const d = 0.2 * side;
  return { top: 0.04 * side, right: 0.04 * side, width: d, height: d, fontSize: font * side, borderRadius: "50%", background: "rgba(0,0,0,0.45)", display: "flex", alignItems: "center", justifyContent: "center", color: "rgba(255,255,255,0.8)" };
}

/** One key with the shared press states: pressed, confirming, holding, pending, ok, error. Used by buttons and widgets. */
export default function Key({ actionId, doubleActionId, holdActionId, onTap, onPressed, confirm, icon, label, color, side: fixedSide, chevron, dots, face, noData, liveDot, active, toggleable }: KeyProps) {
  const element = useRef<HTMLDivElement>(null);
  const { online, onPress, onPressError, onFeedback, icons } = useDeckEnv();
  const disabled = actionId !== undefined && !online;

  const [phase, setPhaseState] = useState<Phase>("idle");
  const phaseRef = useRef<Phase>("idle");
  const setPhase = useCallback((p: Phase) => {
    phaseRef.current = p;
    setPhaseState(p);
  }, []);

  const touchPos = useRef<{ x: number; y: number } | null>(null);
  const resetTimer = useRef<number | null>(null);
  const minPressTimer = useRef<number | null>(null);
  const downAtRef = useRef<number>(0);
  const [depressed, setDepressed] = useState(false);
  const mounted = useRef(true);
  const metrics = useDeckMetrics();
  const side = fixedSide ?? metrics.side;
  const parsedColor = color !== undefined ? parseHex(color) : null;
  const coloured = parsedColor !== null;
  const lightFace = parsedColor !== null && luminance(parsedColor) > 200;
  const hash = icon?.startsWith("img:") ? icon.slice(4) : undefined;
  const iconUrl = hash !== undefined ? icons[hash] : undefined;
  const tile = useTile(face === "full" ? iconUrl : undefined);
  const full = face === "full" && icon !== undefined ? faceLayout(icon, tile, side, label !== undefined, iconUrl) : null;

  function settleAfter(ms: number) {
    resetTimer.current = window.setTimeout(() => {
      if (mounted.current) setPhase("idle");
    }, ms);
  }

  const doPress = useCallback(
    (targetId: string) => {
      const box = targetId === actionId ? element.current?.getBoundingClientRect() : undefined;
      setPhase("pending");
      onPress(targetId).then(
        () => {
          if (box) onPressed?.(box);
          if (!mounted.current) return;
          setPhase("ok");
          settleAfter(OK_MS);
        },
        (e: { code: string; message?: string }) => {
          onPressError(e);
          if (!mounted.current) return;
          setPhase("error");
          settleAfter(ERROR_MS);
        },
      );
    },
    [actionId, onPress, onPressed, onPressError, setPhase],
  );

  const actionsRef = useRef({ doPress, onTap, onFeedback, setPhase });
  actionsRef.current = { doPress, onTap, onFeedback, setPhase };

  const gestureRef = useRef<KeyGestureController | null>(null);
  if (!gestureRef.current) {
    gestureRef.current = new KeyGestureController(
      { actionId, doubleActionId, holdActionId, confirm, online },
      {
        onVisualPhase: (p) => actionsRef.current.setPhase(p),
        onPressAction: (id) => actionsRef.current.doPress(id),
        onTapWithoutAction: () => {
          const box = element.current?.getBoundingClientRect();
          if (box) actionsRef.current.onTap?.(box);
        },
        onFeedback: (m) => actionsRef.current.onFeedback?.(m),
      },
    );
  }
  gestureRef.current.update({ actionId, doubleActionId, holdActionId, confirm, online });

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      gestureRef.current?.dispose();
      if (resetTimer.current !== null) window.clearTimeout(resetTimer.current);
      if (minPressTimer.current !== null) window.clearTimeout(minPressTimer.current);
    };
  }, []);

  useEffect(() => {
    const down = phase === "pressed" || phase === "holding" || phase === "confirming";
    if (down) {
      if (minPressTimer.current !== null) {
        window.clearTimeout(minPressTimer.current);
        minPressTimer.current = null;
      }
      setDepressed(true);
      return;
    }
    if (!depressed) return;
    const left = Math.max(0, 120 - (Date.now() - downAtRef.current));
    if (left === 0) {
      setDepressed(false);
    } else {
      minPressTimer.current = window.setTimeout(() => {
        minPressTimer.current = null;
        if (mounted.current) setDepressed(false);
      }, left);
    }
  }, [phase, depressed]);

  function onDown(e: React.PointerEvent) {
    if (disabled || phaseRef.current === "pending") return;
    if (resetTimer.current !== null) window.clearTimeout(resetTimer.current);
    downAtRef.current = Date.now();
    const box = e.currentTarget.getBoundingClientRect();
    if (box.width > 0 && box.height > 0) {
      const el = e.currentTarget as HTMLElement;
      const rx = Math.round(e.clientX - box.left);
      const ry = Math.round(e.clientY - box.top);
      touchPos.current = { x: rx, y: ry };
      el.style.setProperty("--tx", `${Math.round((rx / box.width) * 100)}%`);
      el.style.setProperty("--ty", `${Math.round((ry / box.height) * 100)}%`);
    } else {
      touchPos.current = null;
    }
    gestureRef.current?.pointerDown(e.clientX, e.clientY);
  }

  function cancel() {
    gestureRef.current?.cancel();
  }

  function onMove(e: React.PointerEvent) {
    gestureRef.current?.pointerMove(e.clientX, e.clientY);
  }

  function onUp(e: React.PointerEvent) {
    gestureRef.current?.pointerUp(e.clientX, e.clientY);
  }

  const stretch = fixedSide === undefined && metrics.cellW !== undefined && metrics.cellH !== undefined;
  const keyStyle = {
    width: stretch ? "100%" : side,
    height: stretch ? "100%" : side,
    ...(fixedSide !== undefined ? { "--side": `${fixedSide}px` } : {}),
    ...(coloured ? { ...colorVars(color), ...(lightFace ? {} : matteColorVars(color)) } : {}),
  } as CSSProperties;
  const classes = ["key", phase, depressed ? "depressed" : "", active ? "active" : "", coloured ? "colored" : "", lightFace ? "light-face" : "", disabled ? "disabled" : "", noData ? "no-data" : "", full ? "full" : "", full?.mode === "cover" ? "tile-face" : ""].filter(Boolean).join(" ");
  const labelPad = 0.07 * side;
  const keyHeight = stretch ? (metrics.cellH as number) : side;
  const iconPx = Math.round(Math.min(KEY_ICON_SHARE * keyHeight, 0.6 * (stretch ? (metrics.cellW as number) : side)));
  const captionPx = keyHeight >= CAPTION_FULL_FROM_PX ? 13 : 11;
  const ringW = stretch ? (metrics.cellW as number) : side;
  const ringH = stretch ? (metrics.cellH as number) : side;
  return (
    <div ref={element} className={classes} data-tile="" style={keyStyle} onPointerDown={onDown} onPointerMove={onMove} onPointerUp={onUp} onPointerCancel={cancel}>
      {full && full.mode === "cover" && iconUrl && <img className="key-cover" src={iconUrl} alt="" draggable={false} />}
      {full && full.mode === "contain" && iconUrl && (
        <div className="key-icon">
          <img src={iconUrl} width={full.iconPx} height={full.iconPx} alt="" draggable={false} style={{ objectFit: "contain", pointerEvents: "none" }} />
        </div>
      )}
      {full && full.mode === "center" && (
        <div className="key-icon">
          <Icon icon={icon} size={full.iconPx} />
        </div>
      )}
      {full && full.overlayLabel && label && (
        <div className="key-full-label" style={{ padding: `0 ${0.08 * side}px ${0.08 * side}px`, fontSize: captionPx }}>
          <span>{label}</span>
        </div>
      )}
      {!full && icon && (
        <div className="key-icon" style={label ? { transform: `translateY(${-0.07 * side}px)` } : undefined}>
          <Icon icon={icon} size={iconPx} bitmapSize={iconPx} />
        </div>
      )}
      {!full && label && icon && (
        <div className="key-label" style={{ left: labelPad, right: labelPad, bottom: labelPad, fontSize: captionPx }}>
          {label}
        </div>
      )}
      {label && !icon && (
        <div className="key-text" style={{ fontSize: 0.19 * side, padding: `0 ${labelPad}px` }}>
          {label}
        </div>
      )}
      {chevron && (
        <div className={full ? "key-chevron on-disc" : "key-chevron"} style={full ? discStyle(side, 0.14) : { top: 8, right: 8, fontSize: 14 }} aria-hidden="true">
          ›
        </div>
      )}
      {dots && (
        <div className={full ? "key-chevron on-disc" : "key-chevron"} style={full ? discStyle(side, 0.14) : { top: 8, right: 8 }} aria-hidden="true">
          <svg className="key-dots-sign" width={Math.round(full ? 0.13 * side : 14)} height={Math.round(full ? 0.13 * side : 14) / 3} viewBox="0 0 12 4" fill="currentColor">
            <circle cx="2" cy="2" r="1.4" />
            <circle cx="6" cy="2" r="1.4" />
            <circle cx="10" cy="2" r="1.4" />
          </svg>
        </div>
      )}
      {toggleable && !liveDot && <span className="key-led" aria-hidden="true" />}
      {liveDot && <span className="rec-dot key-live" style={{ top: 8, left: 8, width: 8, height: 8 }} aria-hidden="true" />}
      {(doubleActionId !== undefined || holdActionId !== undefined) && (
        <span className={`key-gesture-dot${chevron || dots ? " is-low" : ""}`} aria-hidden="true" />
      )}
      {phase === "holding" && (
        <svg
          className="hold-ring key-hold-ring"
          style={{ left: (touchPos.current?.x ?? ringW / 2) - 28, top: (touchPos.current?.y ?? ringH / 2) - 28 }}
          width="56"
          height="56"
          viewBox="0 0 56 56"
          aria-hidden="true"
        >
          <circle cx="28" cy="28" r="24" pathLength="100" />
        </svg>
      )}
      {phase === "confirming" && (
        <svg className="ring" width={ringW} height={ringH} viewBox={`0 0 ${ringW} ${ringH}`} preserveAspectRatio="none" aria-hidden="true">
          <rect x="1.5" y="1.5" width={Math.max(1, ringW - 3)} height={Math.max(1, ringH - 3)} rx={Math.min(15, Math.max(4, Math.round(side * 0.16)))} pathLength="100" />
        </svg>
      )}
    </div>
  );
}
