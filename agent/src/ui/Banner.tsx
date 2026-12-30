import type { ReactNode } from "react";
import { RingFace } from "@aisana/ui";
import PhIcon from "./PhIcon";

export default function Banner({ kind, children }: { kind: "info" | "error" | "success" | "warning"; children: ReactNode }) {
  return (
    <div className={`banner banner-${kind}`} role={kind === "error" ? "alert" : "status"}>
      {kind === "error" && <RingFace state="error" variant="mini" size={24} />}
      {kind === "warning" && <PhIcon name="warning" size={16} color="var(--muted)" className="banner-icon" />}
      <div className="banner-body">{children}</div>
    </div>
  );
}
