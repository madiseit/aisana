import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const uiDir = join(here, "..");
const repoRoot = join(here, "..", "..", "..");
const outDir = join(uiDir, "public");

mkdirSync(outDir, { recursive: true });
copyFileSync(join(repoRoot, "docs", "assets", "aisana-moon-1024.png"), join(outDir, "aisana-moon-1024.png"));
copyFileSync(join(repoRoot, "agent", "src", "assets", "aisana-logo-96.png"), join(outDir, "aisana-logo-96.png"));
