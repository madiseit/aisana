import { useCallback, useEffect, useState } from "react";
import { t, type ConfigFile, type DisplaySettings, type LanguageSetting, type LayoutFile, type ValidationIssue, type WindowStyle, type WindowTheme } from "@aisana/shared";
import { applyAccent } from "../accent";
import { call } from "../ipc";
import { saveLanguage, saveLayoutKeepingLanguage } from "../language";
import { applyWindowTheme } from "../windowTheme";
import { applyWindowStyle, normalizeWindowStyle } from "../windowStyle";
import { languageSelectOptions } from "./LanguageOptions";
import Banner from "../ui/Banner";
import Button from "../ui/Button";
import ColorPicker from "../ui/ColorPicker";
import Disclosure from "../ui/Disclosure";
import { Group, PageHeader, Row, SectionHeader } from "../ui/SettingsGroup";
import Switch from "../ui/Switch";
import Segmented from "../ui/Segmented";
import Select from "../ui/Select";
import { useAutosave } from "../ui/useAutosave";
import BackupSection from "./BackupSection";
import BlockedAppsSection from "./BlockedAppsSection";
import TrayFavoritesSection from "./TrayFavoritesSection";

export default function SettingsTab({ embedded = false }: { embedded?: boolean } = {}) {
  const [config, setConfig] = useState<ConfigFile | null>(null);
  const [savedConfig, setSavedConfig] = useState<ConfigFile | null>(null);
  const [issues, setIssues] = useState<ValidationIssue[]>([]);
  const [needsRestart, setNeedsRestart] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [adbMissing, setAdbMissing] = useState(false);
  const [language, setLanguage] = useState<LanguageSetting>("auto");
  const [display, setDisplay] = useState<DisplaySettings | null>(null);

  const load = useCallback(async () => {
    const fresh = await call("get_config");
    setConfig(fresh);
    setSavedConfig(fresh);
    call("get_status").then((s) => setAdbMissing(!s.usb.adbFound), () => {});
    call("get_layout").then((l) => {
      setLanguage(l.display.language ?? "auto");
      setDisplay(l.display);
    }, () => {});
  }, []);

  const updateDisplay = (patch: Partial<DisplaySettings>) => {
    setDisplay((prev) => {
      if (!prev) return prev;
      const next = { ...prev, ...patch };
      void call("get_layout").then((fresh: LayoutFile) => saveLayoutKeepingLanguage({ ...fresh, display: next }), () => {});
      return next;
    });
  };

  useEffect(() => {
    load().catch((e) => setError(String(e)));
  }, [load]);

  useAutosave({
    value: config,
    enabled: config !== null && savedConfig !== null,
    debounceMs: 400,
    onSave: async (currentConfig) => {
      if (!currentConfig) return { ok: true };
      const result = await call("save_config", { config: currentConfig });
      if (!result || !result.ok) {
        setIssues(result?.issues ?? []);
        return { ok: false, error: result?.issues?.[0]?.message };
      }
      setIssues([]);
      setSavedConfig(currentConfig);
      const status = await call("get_status");
      setNeedsRestart(
        status.listening === null ||
          status.listening.port !== currentConfig.port ||
          status.listening.bind !== currentConfig.bind,
      );
      return { ok: true };
    },
    onRollback: (prevConfig) => {
      if (prevConfig) setConfig(prevConfig);
    },
  });

  if (error) return <Banner kind="error">{error}</Banner>;
  if (!config) return <p>{t("common.loading")}</p>;

  const edit = (patch: Partial<ConfigFile>) => {
    setConfig({ ...config, ...patch });
  };

  async function restart() {
    await call("restart_server");
    setNeedsRestart(false);
  }

  return (
    <div className="page-container">
      {!embedded && <PageHeader icon="gear-six" title={t("more.settings")} />}

      <SectionHeader title={t("look.window_title")} />
      <Group>
        <Row id="look-window-theme" title={t("look.window_theme")}>
          <Segmented
            aria-label={t("look.window_theme")}
            options={[
              { value: "system", label: t("theme.system") },
              { value: "light", label: t("theme.light") },
              { value: "dark", label: t("theme.dark") },
            ]}
            value={display?.windowTheme ?? "system"}
            onChange={(val) => {
              const next = val as WindowTheme;
              updateDisplay({ windowTheme: next });
              applyWindowTheme(next);
            }}
          />
        </Row>
        <Row id="look-window-style" title={t("look.window_style")} className="row-window-style">
          <div className="window-style-grid" role="radiogroup" aria-label={t("look.window_style")}>
            {(["moon", "graphite", "classic"] as const).map((styleId) => {
              const active = normalizeWindowStyle(display?.windowStyle) === styleId;
              const resolvedDark =
                display?.windowTheme === "dark" ||
                (display?.windowTheme !== "light" &&
                  typeof window !== "undefined" &&
                  window.matchMedia?.("(prefers-color-scheme: dark)").matches);
              return (
                <button
                  key={styleId}
                  type="button"
                  role="radio"
                  aria-checked={active}
                  className={`window-style-card${active ? " active" : ""}`}
                  onClick={() => {
                    const next: WindowStyle = styleId;
                    updateDisplay({ windowStyle: next });
                    applyWindowStyle(next);
                  }}
                >
                  <div className={`window-style-thumb is-${styleId}${resolvedDark ? " is-dark" : " is-light"}`} aria-hidden="true">
                    <div className="wst-side">
                      <span className="wst-dot" />
                      <span className="wst-nav active" />
                      <span className="wst-nav" />
                      <span className="wst-nav" />
                    </div>
                    <div className="wst-main">
                      <div className="wst-hero">
                        <span className="wst-ring" />
                        <div className="wst-lines">
                          <span className="wst-h" />
                          <span className="wst-btn" />
                        </div>
                      </div>
                      <div className="wst-cards">
                        <span className="wst-card" />
                        <span className="wst-card" />
                      </div>
                    </div>
                  </div>
                  <div className="row" style={{ gap: 6, alignItems: "center", justifyContent: "center" }}>
                    <span className="window-style-label">{t(`style.${styleId}`)}</span>
                    <span className="theme-device-tag">{t("theme.device_pc")}</span>
                  </div>
                </button>
              );
            })}
          </div>
        </Row>
        <Row id="section-look-accent" title={t("look.accent")} description={t("look.accent_hint_new")}>
          <ColorPicker
            value={display?.accent ?? "#49C9F4"}
            onChange={(nextAccent) => {
              updateDisplay({ accent: nextAccent });
              applyAccent(nextAccent);
            }}
          />
        </Row>
      </Group>

      <Group>
        <Row id="section-settings-language" title={t("settings.language")}>
          <Select
            aria-label={t("settings.language")}
            value={language}
            options={languageSelectOptions()}
            onChange={(val) => {
              const next = val as LanguageSetting;
              setLanguage(next);
              void saveLanguage(next);
            }}
          />
        </Row>
        <Row id="settings-pc-name" title={t("settings.pc_name")} description={t("settings.pc_name_hint")}>
          <input value={config.agentName} maxLength={40} onChange={(e) => edit({ agentName: e.target.value })} />
        </Row>
        <Row id="section-settings-autostart" title={t("settings.autostart")}>
          <Switch checked={config.autostart} onChange={(checked) => edit({ autostart: checked })} />
        </Row>
        <Row id="section-settings-usb" title={t("settings.usb")} description={t("settings.usb_hint")}>
          <Switch checked={config.usb.enabled} onChange={(checked) => edit({ usb: { ...config.usb, enabled: checked } })} />
        </Row>
        {config.usb.enabled && adbMissing && (
          <Row title={t("settings.adb")} description={t("settings.adb_missing_hint")}>
            <input value={config.usb.adbPath} onChange={(e) => edit({ usb: { ...config.usb, adbPath: e.target.value } })} />
          </Row>
        )}
      </Group>

      <Disclosure title={t("common.more_options")} style={{ marginTop: 24 }}>
        <div id="settings-network">
          <SectionHeader title={t("settings.port")} />
          <Group>
            <Row id="section-settings-port" title={t("settings.port")} description={t("settings.port_hint")}>
              <input type="number" value={config.port} onChange={(e) => edit({ port: Number(e.target.value) })} />
            </Row>
            <Row title={t("settings.who_connects")}>
              <Segmented
                options={[
                  { value: "0.0.0.0", label: t("settings.bind_all") },
                  { value: "127.0.0.1", label: t("settings.bind_usb") },
                ]}
                value={config.bind}
                onChange={(val) => edit({ bind: val })}
              />
            </Row>
            <Row title={t("settings.sys")}>
              <div className="row">
                <Switch
                  checked={config.collectors.sys.enabled}
                  onChange={(checked) => edit({ collectors: { ...config.collectors, sys: { ...config.collectors.sys, enabled: checked } } })}
                />
                <span className="muted">{t("settings.refresh")}</span>
                <input
                  type="number"
                  style={{ width: 80 }}
                  value={config.collectors.sys.intervalSec}
                  onChange={(e) => edit({ collectors: { ...config.collectors, sys: { ...config.collectors.sys, intervalSec: Number(e.target.value) } } })}
                />
              </div>
            </Row>
            <Row title={t("settings.adb")} description={t("settings.adb_hint")}>
              <input value={config.usb.adbPath} onChange={(e) => edit({ usb: { ...config.usb, adbPath: e.target.value } })} />
            </Row>
          </Group>
        </div>
      </Disclosure>

      <BlockedAppsSection />

      <TrayFavoritesSection />

      <BackupSection onRestored={load} />

      {issues.length > 0 && (
        <div style={{ marginTop: 16 }}>
          <Banner kind="error">
            <ul>
              {issues.map((i, n) => (
                <li key={n}>
                  <code>{i.path || "/"}</code>: {i.message}
                </li>
              ))}
            </ul>
          </Banner>
        </div>
      )}
      {needsRestart && (
        <div style={{ marginTop: 16 }}>
          <Banner kind="warning">
            <span>{t("settings.restart_needed")}</span>
            <Button variant="primary" onClick={() => void restart()}>
              {t("settings.restart_now")}
            </Button>
          </Banner>
        </div>
      )}
    </div>
  );
}
