import { useEffect, useState } from "react";
import { t } from "@aisana/shared";
import { call, onAssistChanged } from "../ipc";
import { Group, Row, SectionHeader } from "../ui/SettingsGroup";
import Select from "../ui/Select";

const ALWAYS_BLOCKED = new Set(["aisana-agent.exe", "aisana.exe"]);

/**
 * T71.3b / T72.6: "Don't touch" blocked apps list under Settings -> General.
 * Uses `assist_get`, `assist_set({ blockedApps })`, `assist_changed`, and `list_window_apps`.
 */
export default function BlockedAppsSection() {
  const [blocked, setBlocked] = useState<string[] | null>(null);
  const [running, setRunning] = useState<string[]>([]);
  const [selected, setSelected] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    let live = true;
    let off: (() => void) | undefined;
    void call("assist_get").then(
      (info) => {
        if (live) setBlocked(info.blockedApps);
      },
      (err) => {
        if (live) setError(String(err));
      },
    );
    void call("list_window_apps").then(
      (apps) => {
        if (live) setRunning(apps);
      },
      () => {},
    );
    void onAssistChanged((info) => {
      if (live) setBlocked(info.blockedApps);
    }).then((fn) => {
      if (live) off = fn;
      else fn();
    }, () => {});
    return () => {
      live = false;
      off?.();
    };
  }, []);

  const refreshRunning = () => {
    void call("list_window_apps").then(setRunning, () => {});
  };

  const saveList = async (next: string[]) => {
    setSaving(true);
    setError(null);
    try {
      await call("assist_set", { blockedApps: next });
      setBlocked(next);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const blockedSet = new Set((blocked ?? []).map((a) => a.toLowerCase()));
  const candidates = running.filter((app) => {
    const low = app.toLowerCase();
    return !blockedSet.has(low) && !ALWAYS_BLOCKED.has(low);
  });

  const addApp = () => {
    const app = (selected || candidates[0] || "").trim().toLowerCase();
    if (!app || !blocked || blockedSet.has(app)) return;
    setSelected("");
    void saveList([...blocked, app]);
  };

  const removeApp = (app: string) => {
    if (!blocked || ALWAYS_BLOCKED.has(app.toLowerCase())) return;
    void saveList(blocked.filter((item) => item !== app));
  };

  return (
    <div id="section-assist-blocked" className="assist-blocked-section">
      <SectionHeader title={t("assist.dont_touch_title")} subtitle={t("assist.dont_touch_desc")} />
      <Group>
        <Row title={t("assist.dont_touch_add_label")}>
          <div className="assist-blocked-add">
            <Select
              aria-label={t("assist.dont_touch_add_label")}
              value={selected || candidates[0] || ""}
              options={
                candidates.length > 0
                  ? candidates.map((app) => ({ value: app, label: app }))
                  : [{ value: "", label: t("assist.dont_touch_no_apps") }]
              }
              onChange={(val) => setSelected(val)}
            />
            <button
              type="button"
              className="talk-btn-primary"
              disabled={saving || blocked === null || candidates.length === 0 || (blocked?.length ?? 0) >= 50}
              onClick={addApp}
            >
              {t("assist.dont_touch_add")}
            </button>
            <button
              type="button"
              className="talk-btn-text"
              onClick={refreshRunning}
              disabled={saving}
            >
              {t("assist.dont_touch_refresh")}
            </button>
          </div>
        </Row>

        {blocked && blocked.length === 0 && (
          <Row title={t("assist.dont_touch_empty")} />
        )}

        {blocked &&
          blocked.map((app) => (
            <Row key={app} title={app}>
              {!ALWAYS_BLOCKED.has(app.toLowerCase()) && (
                <button
                  type="button"
                  className="talk-btn-text"
                  disabled={saving}
                  onClick={() => removeApp(app)}
                >
                  {t("common.delete")}
                </button>
              )}
            </Row>
          ))}
      </Group>
      {error && (
        <p className="assist-blocked-error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
