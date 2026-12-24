import { copyFileSync, mkdirSync, readdirSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import pkg from "../package.json"; // the one version of the agent, the client and the APK (ARCHITECTURE.md 8a)

const wallpapers = fileURLToPath(new URL("../shared/wallpapers", import.meta.url));

// T74.1: the APK carries every wallpaper; the client in the PC installer carries none, the agent serves them.
function wallpaperFiles(inBundle: boolean): Plugin {
  let out = "";
  return {
    name: "aisana-wallpapers",
    configResolved: (c) => void (out = join(c.root, c.build.outDir)),
    configureServer(server) {
      server.middlewares.use("/wallpapers", (req, res, next) => {
        const file = basename(req.url ?? "");
        if (!readdirSync(wallpapers).includes(file)) return next();
        res.setHeader("Content-Type", "image/webp");
        res.end(readFileSync(join(wallpapers, file)));
      });
    },
    writeBundle() {
      if (!inBundle) return;
      mkdirSync(join(out, "wallpapers"), { recursive: true });
      for (const file of readdirSync(wallpapers).filter((f) => f.endsWith(".webp"))) copyFileSync(join(wallpapers, file), join(out, "wallpapers", file));
    },
  };
}

export default defineConfig(({ mode }) => ({
  plugins: [react(), wallpaperFiles(mode === "apk")],
  base: "./",
  define: { "import.meta.env.VITE_APP_VERSION": JSON.stringify(pkg.version) },
  server: { port: 5173, strictPort: true, host: true },
  build: { target: "chrome90", outDir: "dist", emptyOutDir: true },
}));
