import { copyFileSync, mkdirSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const uiDir = join(here, "..");
const repoRoot = join(here, "..", "..", "..");
const outDir = join(uiDir, "public");

// public/ is generated (not in git): start clean so that no old picture is built into the shell.
rmSync(outDir, { recursive: true, force: true });
mkdirSync(outDir, { recursive: true });
// T60.F: the moon is the WebP that tools/make-moon-webp.py makes from docs/assets/aisana-moon-1024.png (shell <= 6 MB).
copyFileSync(join(uiDir, "assets", "aisana-moon-600.webp"), join(outDir, "aisana-moon-600.webp"));
copyFileSync(join(repoRoot, "agent", "src", "assets", "aisana-logo-96.png"), join(outDir, "aisana-logo-96.png"));
