import { useEffect, useState } from "react";
import { t, type NotificationsItem } from "@aisana/shared";
import { useDeckEnv } from "../deckEnv";
import { relTime } from "./relTime";
import { LEVEL_COLOR } from "./statusOrder";
import WidgetEmpty from "./WidgetEmpty";

const REFRESH_MS = 30_000;

export default function Notifications(_props: { item: NotificationsItem }) {
  const { notifications: list, vars, onDismiss, onOpenNotification } = useDeckEnv();
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), REFRESH_MS);
    return () => window.clearInterval(timer);
  }, []);

  if (!list || list.length === 0) {
    const off = vars["notif.windows"] !== true;
    return (
      <WidgetEmpty
        icon={off ? "lucide:bell-off" : "lucide:bell"}
        text={off ? t("widget.notif_off") : t("widget.no_notifications")}
        hint={off ? t("widget.notif_off_hint") : undefined}
      />
    );
  }
  return (
    // Vertical scrolling stays inside the widget: its pointerdown never reaches the page swipe handler.
    <div className="notifs" onPointerDown={(e) => e.stopPropagation()}>
      {list.map((n) => (
        <div className="notif" key={n.id} style={{ borderLeftColor: LEVEL_COLOR[n.level] }} onClick={() => (n.openable === true && onOpenNotification ? onOpenNotification(n.id) : onDismiss(n.id))}>
          <div className="notif-main">
            {/* A hidden notification came without its text (DATA_MODEL.md 11.5): `title` is only the name of the program. */}
            <div className="notif-title">{n.hidden === true ? t("notif.hidden") : n.title}</div>
            {n.hidden === true ? <div className="notif-body">{n.title}</div> : n.body && <div className="notif-body">{n.body}</div>}
          </div>
          <div className="notif-meta">{[n.source, relTime(n.ts, now)].filter(Boolean).join(" · ")}</div>
        </div>
      ))}
    </div>
  );
}
