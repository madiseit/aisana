import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ClientLayout, Orientation, Page } from "@decka/shared";
import { DeckEnvContext, type DeckCallbacks, type DeckData } from "./deckEnv";
import { deckGeometry, GRID_PAD, GRID_PAD_BOTTOM, transposeItemsForGrid } from "./gridMetrics";
import { DeckMetricsContext } from "./metricsContext";
import Tile from "./Tile";

export interface GridProps extends DeckCallbacks {
  page: Page;
  grid: ClientLayout["grid"];
  data: DeckData;
  /** The settings window asks for it: a tile that changes cell glides there in 150 ms (a swap in the editor) instead of jumping. */
  animate?: boolean;
  /** `display.orientation` of the layout: only a landscape layout is turned on a phone held upright. */
  orientation?: Orientation | undefined;
  /** Optional cell gap override (Moon theme uses `0`, DESIGN.md 1.2b). */
  gap?: number | undefined;
}

/** Square keys of equal size with a small gap, centered; empty cells are not drawn. */
export default function Grid({ page, grid, data, animate, orientation, gap: gapOverride, onPress, onPressError, onNavigate, onDismiss, onOpenPopup, onFeedback, onTimerDone, onOpenPerm, onOpenPermHistory, onToggleListItem, onLyricsOffset, onVoiceTap, onVoiceConfirm }: GridProps) {
  const env = useMemo(
    () => ({
      ...data,
      onPress,
      onPressError,
      onNavigate,
      onDismiss,
      ...(onOpenPopup ? { onOpenPopup } : {}),
      ...(onFeedback ? { onFeedback } : {}),
      ...(onTimerDone ? { onTimerDone } : {}),
      ...(onOpenPerm ? { onOpenPerm } : {}),
      ...(onOpenPermHistory ? { onOpenPermHistory } : {}),
      ...(onToggleListItem ? { onToggleListItem } : {}),
      ...(onLyricsOffset ? { onLyricsOffset } : {}),
      ...(onVoiceTap ? { onVoiceTap } : {}),
      ...(onVoiceConfirm ? { onVoiceConfirm } : {}),
    }),
    [data, onPress, onPressError, onNavigate, onDismiss, onOpenPopup, onFeedback, onTimerDone, onOpenPerm, onOpenPermHistory, onToggleListItem, onLyricsOffset, onVoiceTap, onVoiceConfirm],
  );
  const root = useRef<HTMLDivElement>(null);
  const [viewport, setViewport] = useState(() => ({
    w: typeof window !== "undefined" ? window.innerWidth : 800,
    h: typeof window !== "undefined" ? window.innerHeight : 480,
  }));
  useEffect(() => {
    const el = root.current;
    if (!el) return;
    const measure = () => setViewport({ w: el.clientWidth, h: el.clientHeight });
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const [isMoonRoot, setIsMoonRoot] = useState(false);
  useEffect(() => {
    const el = root.current;
    if (!el) return;
    const check = () => {
      const themed = el.closest("[data-theme]")?.getAttribute("data-theme") ?? document.documentElement.dataset.theme;
      setIsMoonRoot(themed === "moon");
    };
    check();
    const obs = new MutationObserver(check);
    obs.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
    const host = el.closest("[data-theme]");
    if (host && host !== document.documentElement) obs.observe(host, { attributes: true, attributeFilter: ["data-theme"] });
    return () => obs.disconnect();
  }, []);

  const effGap = gapOverride ?? (isMoonRoot ? 0 : undefined);
  const { turned, cols: effCols, rows: effRows, metrics: m } = useMemo(() => deckGeometry(viewport, grid, orientation, effGap), [viewport, grid, orientation, effGap]);
  const effItems = useMemo(
    () => (turned ? transposeItemsForGrid(page.items, grid.cols, grid.rows, effCols, effRows) : page.items),
    [turned, page.items, grid.cols, grid.rows, effCols, effRows],
  );

  // FLIP: remember where every tile was, and after the next layout slide the ones that moved from the old place to the new one.
  // T63.2b: also animate newly added tiles on the same page (scale 0.8 -> 1, 240 ms) unless reduced motion is set.
  const inner = useRef<HTMLDivElement>(null);
  const seen = useRef(new Map<string, { left: number; top: number }>());
  const seenPageRef = useRef<string | null>(null);
  useLayoutEffect(() => {
    const host = inner.current;
    if (!host) return;
    const samePage = seenPageRef.current === page.id;
    const hadTiles = seen.current.size > 0;
    const reduced =
      typeof window !== "undefined" &&
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const next = new Map<string, { left: number; top: number }>();
    for (const el of Array.from(host.children) as HTMLElement[]) {
      const id = el.dataset.tileId;
      if (!id) continue;
      const box = el.getBoundingClientRect();
      const now = { left: box.left, top: box.top };
      next.set(id, now);
      const before = seen.current.get(id);
      if (
        animate &&
        before &&
        (Math.abs(before.left - now.left) > 0.5 || Math.abs(before.top - now.top) > 0.5) &&
        typeof el.animate === "function"
      ) {
        el.animate([{ transform: `translate(${before.left - now.left}px, ${before.top - now.top}px)` }, { transform: "none" }], { duration: 150, easing: "ease-out" });
      } else if (samePage && hadTiles && !before && !reduced && typeof el.animate === "function") {
        el.animate(
          [
            { opacity: 0, transform: "scale(0.8)" },
            { opacity: 1, transform: "scale(1)" },
          ],
          { duration: 240, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)" },
        );
      }
    }
    seen.current = next;
    seenPageRef.current = page.id;
  });
  const sockets = useMemo(() => {
    if (animate) return [];
    const used = Array.from({ length: effRows }, () => Array<boolean>(effCols).fill(false));
    for (const item of effItems) {
      for (let dy = 0; dy < item.h; dy++) {
        for (let dx = 0; dx < item.w; dx++) {
          if (item.y + dy < effRows && item.x + dx < effCols) used[item.y + dy]![item.x + dx] = true;
        }
      }
    }
    const out: Array<{ x: number; y: number }> = [];
    for (let y = 0; y < effRows; y++) {
      for (let x = 0; x < effCols; x++) {
        if (!used[y]![x]) out.push({ x, y });
      }
    }
    return out;
  }, [animate, effItems, effCols, effRows]);
  const moonNodes = useMemo(() => {
    if (m.gap !== 0) return [];
    const insideSpan = (x: number, y: number) =>
      effItems.some((i) => (i.w > 1 || i.h > 1) && x > i.x && x < i.x + i.w && y > i.y && y < i.y + i.h);
    const out: Array<{ x: number; y: number }> = [];
    for (let y = 0; y <= effRows; y++) {
      for (let x = 0; x <= effCols; x++) {
        if (!insideSpan(x, y)) out.push({ x, y });
      }
    }
    return out;
  }, [m.gap, effCols, effRows, effItems]);
  const value = useMemo(() => ({ side: m.side, gap: m.gap, cellW: m.cellW, cellH: m.cellH }), [m.side, m.gap, m.cellW, m.cellH]);
  return (
    <div ref={root} className="grid" dir="ltr">
      <DeckEnvContext.Provider value={env}>
      <DeckMetricsContext.Provider value={value}>
        <div
          ref={inner}
          className="grid-inner"
          style={{
            left: `max(${m.offsetX}px, env(safe-area-inset-left, 0px))`,
            top: `max(${m.offsetY}px, env(safe-area-inset-top, 0px))`,
            width: effCols * m.side + (effCols - 1) * m.gap,
            height: effRows * m.side + (effRows - 1) * m.gap,
            ["--side" as string]: `${m.side}px`,
            gridTemplateColumns: `repeat(${effCols}, ${m.side}px)`,
            gridTemplateRows: `repeat(${effRows}, ${m.side}px)`,
            gap: m.gap,
          }}
        >
          {sockets.map((s) => (
            <div
              key={`socket-${s.x}-${s.y}`}
              className="grid-socket"
              style={{ gridColumn: `${s.x + 1} / span 1`, gridRow: `${s.y + 1} / span 1` }}
              aria-hidden="true"
            />
          ))}
          {effItems.map((item) => (
            <Tile key={item.id} item={item} />
          ))}
          {moonNodes.map((n) => (
            <span
              key={`mn-${n.x}-${n.y}`}
              className="moon-cross"
              style={{ left: n.x * m.side, top: n.y * m.side }}
              aria-hidden="true"
            />
          ))}
        </div>
      </DeckMetricsContext.Provider>
      </DeckEnvContext.Provider>
    </div>
  );
}
