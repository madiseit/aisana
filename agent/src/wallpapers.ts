// T74.1: the window has no web server behind it, the pictures of the wallpapers come from the agent. One comes with the
// installer, the others are downloaded when they are chosen.
import type { WallpaperId } from "@aisana/shared";
import { normalizeGlassWallpaper, setWallpaperData, WALLPAPER_FILES, type GradientWallpaper } from "@aisana/ui";
import { call } from "./ipc";

/** Hands the files that are on this PC to the previews; whether both of this wallpaper are there. */
async function load(id: GradientWallpaper): Promise<boolean> {
  const files = [WALLPAPER_FILES[id].portrait, WALLPAPER_FILES[id].landscape];
  const urls = await Promise.all(files.map((file) => call("wallpaper_get", { file })));
  urls.forEach((url, i) => url && setWallpaperData(files[i]!, url));
  return urls.every(Boolean);
}

export function loadWallpapers(): void {
  for (const id of Object.keys(WALLPAPER_FILES) as GradientWallpaper[]) void load(id).catch(() => {});
}

/** Makes a chosen wallpaper ready, downloading it when needed; `onDownload` is told that this takes a while. */
export async function ensureWallpaper(wallpaper: WallpaperId, onDownload: () => void): Promise<boolean> {
  if (wallpaper === "album") return true;
  const id = normalizeGlassWallpaper(wallpaper);
  try {
    if (await load(id)) return true;
    onDownload();
    await call("wallpaper_fetch", { id });
    return await load(id);
  } catch {
    return false;
  }
}
