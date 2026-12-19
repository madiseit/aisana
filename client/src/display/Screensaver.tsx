import { useEffect, useState } from "react";
import { resolveFaceGlow, t } from "@aisana/shared";
import { formatClock, formatDate, formatWorkCaption, RingFace } from "@aisana/ui";
import { useNightActive } from "./idle";
import { useAppState } from "../store/store";

/**
 * Full-screen `#000` sleep screen showing the "Кольцо" face driven by `state.face` (defaulting to `sleep`
 * with slow anti-burn-in drift, `DESIGN.md §9`), or a quiet digital clock when `display.assistant === false` (`DESIGN.md §9.2`).
 * First touch wakes the phone screen.
 */
export default function Screensaver() {
  const offline = useAppState((s) => s.conn === "offline");
  const errors = useAppState((s) => s.state?.statuses.filter((st) => st.state === "error").length ?? 0);
  const media = useAppState((s) => s.state?.media ?? null);
  const face = useAppState((s) => s.state?.face ?? null);
  const display = useAppState((s) => s.state?.layout?.display ?? null);
  const nightActive = useNightActive(display);
  const assistantOn = display?.assistant !== false;
  const glow = resolveFaceGlow(display?.faceGlow, nightActive);

  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    if (assistantOn) return;
    const timer = window.setInterval(() => setNow(new Date()), 10_000);
    return () => window.clearInterval(timer);
  }, [assistantOn]);

  const trackLine =
    media?.playing && media.title
      ? media.artist
        ? `${media.artist} — ${media.title}`
        : media.title
      : null;

  if (!assistantOn) {
    return (
      <div className="saver saver-clock-wrap" onPointerDown={(e) => e.stopPropagation()} onPointerUp={(e) => e.stopPropagation()}>
        <div className="saver-clock">
          <div className="saver-clock-time">{formatClock(now, false)}</div>
          <div className="saver-clock-date">{formatDate(now)}</div>
          {(offline || trackLine) && <div className="saver-clock-sub">{offline ? t("saver.offline") : trackLine}</div>}
        </div>
        {errors > 0 && <div className="saver-errors-dot" aria-hidden="true">● {errors}</div>}
      </div>
    );
  }

  const faceState = offline ? "sleep" : (face?.state ?? "sleep");
  const stateLabel =
    faceState === "work"
      ? formatWorkCaption(t("ring.state.work"), face?.progress)
      : faceState === "idle"
        ? t("ring.state.sleep")
        : t(`ring.state.${faceState}`);
  // No "Sleeping" caption on the screensaver: the face alone shows the sleep state (T48.R).
  const caption = offline
    ? t("saver.offline")
    : face && face.state !== "sleep" && face.state !== "idle"
      ? stateLabel
      : trackLine;

  return (
    <div className="saver" onPointerDown={(e) => e.stopPropagation()} onPointerUp={(e) => e.stopPropagation()}>
      <RingFace
        state={faceState}
        variant="phone"
        level={face?.level ?? 0}
        progress={face?.progress ?? 0}
        glow={glow}
        caption={caption}
        interactive
        aria-label={stateLabel}
      />
      {errors > 0 && <div className="saver-errors-dot" aria-hidden="true">● {errors}</div>}
    </div>
  );
}
