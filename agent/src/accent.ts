/** The accent of Aisana when no custom color was chosen (`display.accent`). */
const DEFAULT_ACCENTS = new Set(["#49c9f4", "#7fd8ff", "#7c5cff"]);

function relativeLuminance(hex: string): number {
  const clean = hex.replace(/^#/, "");
  const full = clean.length === 3 ? clean.replace(/(.)/g, "$1$1") : clean;
  if (!/^[0-9a-f]{6}$/i.test(full)) return 0;
  const rgb = [0, 2, 4].map((i) => {
    const c = parseInt(full.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * rgb[0]! + 0.7152 * rgb[1]! + 0.0722 * rgb[2]!;
}

/**
 * DESIGN §10.1 / §11.2: default accent is `#0A7DA8` (light) / `#7FD8FF` (dark) with `--on-accent`.
 * Legacy `#7c5cff` and `#49c9f4` migrate to the default; any custom accent sets `--accent-chosen` and
 * `--on-accent-chosen` by relative luminance (> 0.4 -> `#0b0b0f`, otherwise `#ffffff`).
 */
export function applyAccent(accent: string | undefined, root: HTMLElement = document.documentElement): void {
  const norm = accent?.trim().toLowerCase();
  if (!norm || DEFAULT_ACCENTS.has(norm)) {
    root.style.removeProperty("--accent-chosen");
    root.style.removeProperty("--on-accent-chosen");
    return;
  }
  root.style.setProperty("--accent-chosen", accent!);
  root.style.setProperty("--on-accent-chosen", relativeLuminance(norm) > 0.4 ? "#0b0b0f" : "#ffffff");
}
