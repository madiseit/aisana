import type { LayoutItem, Orientation } from "@decka/shared";

export interface GridMetrics {
  side: number;
  cellW: number;
  cellH: number;
  gap: number;
  offsetX: number;
  offsetY: number;
}

export const GRID_GAP = 8;
export const GRID_PAD = 8;
/** Under the grid: room for the page dots (DESIGN.md 8.4). */
export const GRID_PAD_BOTTOM = 22;

/**
 * Square keys (DESIGN.md 8.4): `side = min(cellW, cellH)`, widgets span `N * side + (N - 1) * gap`,
 * and any leftover space is split equally around the grid so it sits centered.
 */
export function gridMetrics(viewport: { w: number; h: number }, cols: number, rows: number, gap = GRID_GAP): GridMetrics {
  const c = Math.max(1, cols);
  const r = Math.max(1, rows);
  const w = Math.max(1, viewport.w);
  const h = Math.max(1, viewport.h);
  const availW = Math.max(c, w - 2 * GRID_PAD - (c - 1) * gap);
  const availH = Math.max(r, h - GRID_PAD - GRID_PAD_BOTTOM - (r - 1) * gap);
  const side = Math.max(1, Math.min(availW / c, availH / r));
  const gridW = c * side + (c - 1) * gap;
  const gridH = r * side + (r - 1) * gap;
  const offsetX = Math.max(GRID_PAD, (w - gridW) / 2);
  const offsetY = Math.max(GRID_PAD, GRID_PAD + (h - GRID_PAD - GRID_PAD_BOTTOM - gridH) / 2);
  return { side, cellW: side, cellH: side, gap, offsetX, offsetY };
}

export function spanSize(m: Pick<GridMetrics, "side" | "gap"> & { cellW?: number; cellH?: number }, w: number, h: number): { width: number; height: number } {
  const cw = m.cellW ?? m.side;
  const ch = m.cellH ?? m.side;
  return { width: w * cw + (w - 1) * m.gap, height: h * ch + (h - 1) * m.gap };
}

/** Where a rectangle of cells lies on the screen of the phone, in CSS pixels. */
export function cellRect(m: GridMetrics, x: number, y: number, w: number, h: number): { left: number; top: number; width: number; height: number } {
  return { left: m.offsetX + x * (m.cellW + m.gap), top: m.offsetY + y * (m.cellH + m.gap), ...spanSize(m, w, h) };
}

/**
 * The grid a screen shows. A landscape layout on a phone held upright is turned (7x4 -> 4x7); a layout made for the upright
 * phone is shown as it is, also when it is wider than tall (5x4).
 */
export function deckGeometry(viewport: { w: number; h: number }, grid: { cols: number; rows: number }, orientation?: Orientation, gap?: number) {
  const turned = orientation !== "portrait" && viewport.h > viewport.w && grid.cols > grid.rows;
  const cols = turned ? grid.rows : grid.cols;
  const rows = turned ? grid.cols : grid.rows;
  return { turned, cols, rows, metrics: gridMetrics(viewport, cols, rows, gap) };
}

/** How many tiles of a landscape page cannot keep their size (or find no place) when the phone is held upright. */
export function turnedMisfits(items: readonly LayoutItem[], grid: { cols: number; rows: number }): number {
  if (grid.cols <= grid.rows) return 0;
  const turned = new Map(transposeItemsForGrid(items, grid.cols, grid.rows, grid.rows, grid.cols).map((i) => [i.id, i]));
  return items.filter((i) => {
    const now = turned.get(i.id);
    return !now || now.w !== i.w || now.h !== i.h;
  }).length;
}

/**
 * Transpose a grid's items when rotating portrait <-> landscape (e.g. 7x4 -> 4x7),
 * keeping items in linear reading order (row by row, left to right) without overlaps.
 */
export function transposeItemsForGrid(
  items: readonly LayoutItem[],
  srcCols: number,
  srcRows: number,
  dstCols: number,
  dstRows: number,
): LayoutItem[] {
  if (srcCols === dstCols && srcRows === dstRows) return items as LayoutItem[];
  const ordered = [...items].sort((a, b) => a.y - b.y || a.x - b.x || a.id.localeCompare(b.id));
  const used = Array.from({ length: dstRows }, () => Array<boolean>(dstCols).fill(false));
  const out: LayoutItem[] = [];

  const fitsAt = (x: number, y: number, w: number, h: number) => {
    if (x + w > dstCols || y + h > dstRows) return false;
    for (let dy = 0; dy < h; dy++) {
      for (let dx = 0; dx < w; dx++) {
        if (used[y + dy]![x + dx]) return false;
      }
    }
    return true;
  };

  const occupy = (x: number, y: number, w: number, h: number) => {
    for (let dy = 0; dy < h; dy++) {
      for (let dx = 0; dx < w; dx++) {
        used[y + dy]![x + dx] = true;
      }
    }
  };

  for (const item of ordered) {
    const w = Math.max(1, Math.min(item.w, dstCols));
    const h = Math.max(1, Math.min(item.h, dstRows));
    let placed = false;
    for (let y = 0; y < dstRows && !placed; y++) {
      for (let x = 0; x < dstCols && !placed; x++) {
        if (fitsAt(x, y, w, h)) {
          occupy(x, y, w, h);
          out.push({ ...item, x, y, w, h });
          placed = true;
        }
      }
    }
    // No room for its size: it shrinks to the largest rectangle that is still free, never onto another tile.
    if (!placed) {
      const sizes: [number, number][] = [];
      for (let sw = w; sw >= 1; sw--) for (let sh = h; sh >= 1; sh--) sizes.push([sw, sh]);
      sizes.sort((a, b) => b[0] * b[1] - a[0] * a[1]);
      for (const [sw, sh] of sizes) {
        for (let y = 0; y < dstRows && !placed; y++) {
          for (let x = 0; x < dstCols && !placed; x++) {
            if (fitsAt(x, y, sw, sh)) {
              occupy(x, y, sw, sh);
              out.push({ ...item, x, y, w: sw, h: sh });
              placed = true;
            }
          }
        }
        if (placed) break;
      }
    }
    // No free cell at all: the tile is left out rather than drawn over another one or outside the grid; the editor says so
    // (`turnedMisfits`).
  }
  return out;
}
