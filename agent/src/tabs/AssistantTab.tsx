import { useEffect, useMemo, useState } from "react";
import { t, type AssistInfo } from "@aisana/shared";
import { call, onAssistChanged } from "../ipc";
import Button from "../ui/Button";
import Select from "../ui/Select";
import { Group, Row, SectionHeader } from "../ui/SettingsGroup";
import Switch from "../ui/Switch";

interface NamedApp {
  exe: string;
  name: string;
}

function displayNameFor(exe: string, namedMap: Map<string, string>): string {
  const known = namedMap.get(exe.toLowerCase());
  if (known) return known;
  const stem = exe.replace(/\.exe$/i, "");
  return stem ? stem[0]!.toUpperCase() + stem.slice(1) : exe;
}

/**
 * T72.8: Settings -> Assistant tab.
 * - "Don't click on my behalf" (`showOnly`)
 * - "Don't touch": read-only "Always protected" (gray rows, no Delete) + editable "Added by you".
 */
export default function AssistantTab() {
  const [info, setInfo] = useState<AssistInfo | null>(null);
  const [running, setRunning] = useState<NamedApp[]>([]);
  const [selected, setSelected] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    let live = true;
    let off: (() => void) | undefined;
    void call("assist_get").then(
      (data) => {
        if (live) setInfo(data);
      },
      (err) => {
        if (live) setError(String(err));
      },
    );
    void call("list_window_apps_named").then(
      (apps) => {
        if (live) setRunning(apps);
      },
      () => {},
    );
    void onAssistChanged((data) => {
      if (live) setInfo(data);
    }).then(
      (fn) => {
        if (live) off = fn;
        else fn();
      },
      () => {},
    );
    return () => {
      live = false;
      off?.();
    };
  }, []);

  const refreshRunning = () => {
    void call("list_window_apps_named").then(setRunning, () => {});
  };

  const toggleShowOnly = async (next: boolean) => {
    if (!info) return;
    setSaving(true);
    setError(null);
    setInfo({ ...info, showOnly: next });
    try {
      await call("assist_set", { showOnly: next });
    } catch (err) {
      setInfo({ ...info, showOnly: !next });
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const saveBlocked = async (next: string[]) => {
    if (!info) return;
    setSaving(true);
    setError(null);
    try {
      await call("assist_set", { blockedApps: next });
      setInfo({ ...info, blockedApps: next });
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const protectedApps = info?.protectedApps ?? [];
  const blockedApps = info?.blockedApps ?? [];
  const protectedSet = useMemo(() => new Set(protectedApps.map((a) => a.exe.toLowerCase())), [protectedApps]);
  const blockedSet = useMemo(() => new Set(blockedApps.map((a) => a.toLowerCase())), [blockedApps]);
  const namedMap = useMemo(() => new Map(running.map((a) => [a.exe.toLowerCase(), a.name])), [running]);
  const candidates = useMemo(
    () => running.filter((a) => {
      const low = a.exe.toLowerCase();
      return !protectedSet.has(low) && !blockedSet.has(low);
    }),
    [running, protectedSet, blockedSet],
  );

  const addApp = () => {
    const exe = (selected || candidates[0]?.exe || "").trim().toLowerCase();
    if (!exe || !info || blockedSet.has(exe) || protectedSet.has(exe)) return;
    setSelected("");
    void saveBlocked([...blockedApps, exe]);
  };

  const removeApp = (exe: string) => {
    if (!info) return;
    void saveBlocked(blockedApps.filter((item) => item !== exe));
  };

  return (
    <div className="page-container">
      <Group>
        <Row title={t("talk.dont_press")} description={t("assist.dont_press_hint")}>
          <Switch
            checked={info?.showOnly ?? false}
            disabled={saving || info === null}
            onChange={(val) => void toggleShowOnly(val)}
            label={t("talk.dont_press")}
          />
        </Row>
      </Group>

      <SectionHeader id="section-assist-dont-touch" title={t("assist.dont_touch_title")} subtitle={t("assist.dont_touch_desc")} />

      <div className="assist-group-label">{t("assist.always_protected")}</div>
      <Group>
        {protectedApps.map((app) => (
          <Row key={app.exe} className="assist-protected-row" title={<span title={app.exe}>{app.name}</span>} />
        ))}
      </Group>

      <div className="assist-group-label">{t("assist.added_by_you")}</div>
      <Group>
        <Row title={t("assist.dont_touch_add_label")}>
          <div className="assist-blocked-add">
            <Select
              aria-label={t("assist.dont_touch_add_label")}
              value={selected || candidates[0]?.exe || ""}
              options={
                candidates.length > 0
                  ? candidates.map((app) => ({ value: app.exe, label: app.name }))
                  : [{ value: "", label: t("assist.dont_touch_no_apps") }]
              }
              onChange={(val) => setSelected(val)}
            />
            <Button
              disabled={saving || info === null || candidates.length === 0 || blockedApps.length >= 50}
              onClick={addApp}
            >
              {t("assist.dont_touch_add")}
            </Button>
            <Button variant="secondary" onClick={refreshRunning} disabled={saving}>
              {t("assist.dont_touch_refresh")}
            </Button>
          </div>
        </Row>

        {info && blockedApps.length === 0 && (
          <Row title={<span className="muted">{t("assist.dont_touch_empty")}</span>} />
        )}

        {blockedApps.map((exe) => (
          <Row key={exe} title={<span title={exe}>{displayNameFor(exe, namedMap)}</span>}>
            <button
              type="button"
              className="talk-btn-text"
              disabled={saving}
              onClick={() => removeApp(exe)}
            >
              {t("common.delete")}
            </button>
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
