import { useState } from "react";
import { t, type UpdateStatus } from "@aisana/shared";
import { call } from "../ipc";
import { installUpdate, type UpdatePhase } from "../updater";

/**
 * Quiet single-row update notice inside a 760 px column above the heading:
 * `Aisana X.Y.Z is available · Update · What's new` (DESIGN §14, T71.4d item 14).
 */
export default function UpdateBanner({ status }: { status: UpdateStatus | null }) {
  const [phase, setPhase] = useState<UpdatePhase>({ phase: "idle" });
  const found = status?.available;
  if (!found) return null;
  const busy = phase.phase === "downloading" || phase.phase === "installing";
  let line: string | null = null;
  if (phase.phase === "downloading") line = t("update.downloading", { pct: phase.pct });
  else if (phase.phase === "installing") line = t("update.installing");
  else if (phase.phase === "error") line = phase.kind === "signature" ? t("update.not_signed") : t("update.failed");
  const isError = phase.phase === "error";
  return (
    <div className={isError ? "update-quiet-row is-error" : "update-quiet-row"} role="status">
      <span className="update-quiet-text">{line ?? t("update.available", { version: found.version })}</span>
      {!busy && (
        <>
          <span className="update-quiet-sep" aria-hidden="true">·</span>
          <button type="button" className="update-quiet-link is-accent" onClick={() => void installUpdate(setPhase)}>
            {t("update.action")}
          </button>
          <span className="update-quiet-sep" aria-hidden="true">·</span>
          <button type="button" className="update-quiet-link" onClick={() => void call("open_release", { url: found.url })}>
            {t("about.changelog")}
          </button>
        </>
      )}
    </div>
  );
}
