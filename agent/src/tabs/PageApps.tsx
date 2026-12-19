import { useEffect, useState } from "react";
import { t, type Page } from "@aisana/shared";
import { call } from "../ipc";
import Button from "../ui/Button";
import Switch from "../ui/Switch";
import TimeField from "../ui/TimeField";
import { normalizeApp, withApps } from "./layoutOps";

interface Props {
  page: Page;
  /** The first page is the home page and cannot be a context page. */
  isFirst: boolean;
  onChange: (page: Page) => void;
  onCreateAppPage?: () => void;
  contextEnabled?: boolean;
  onEnableContext?: () => void;
}

/** "Show this page automatically when active": the applications that open this page on the phone. */
export default function PageApps({ page, isFirst, onChange, onCreateAppPage, contextEnabled = true, onEnableContext }: Props) {
  const [text, setText] = useState("");
  const [suggestions, setSuggestions] = useState<string[]>([]);
  const apps = page.apps ?? [];

  const refresh = () => {
    call("list_window_apps").then(setSuggestions, () => setSuggestions([]));
  };
  useEffect(refresh, []);

  function add() {
    const name = normalizeApp(text);
    if (name === null) return;
    setText("");
    if (!apps.includes(name)) onChange(withApps(page, [...apps, name]));
  }

  if (isFirst) {
    return (
      <section className="card">
        <h3>{t("pageapps.title")}</h3>
        <p className="muted">{t("pageapps.home")}</p>
        {onCreateAppPage && (
          <div>
            <Button variant="primary" onClick={onCreateAppPage}>
              {t("pageapps.create_for_app")}
            </Button>
          </div>
        )}
      </section>
    );
  }

  const listId = `apps-${page.id}`;
  return (
    <section className="card">
      <div className="row" style={{ justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: 8 }}>
        <h3 style={{ margin: 0 }}>{t("pageapps.title")}</h3>
        <div className="row" style={{ gap: 8, alignItems: "center" }}>
          <span className="muted" style={{ fontSize: 12 }}>
            {t("pageapps.auto_switch_status")} {contextEnabled ? t("tray.mic_on") : t("tray.mic_off")}
          </span>
          {!contextEnabled && onEnableContext && (
            <Button variant="primary" onClick={onEnableContext}>
              {t("pageapps.turn_on_now")}
            </Button>
          )}
        </div>
      </div>
      <div className="row wrap">
        {apps.map((app) => (
          <span key={app} className="chip">
            {app}
            <button type="button" className="chip-x" aria-label={t("pageapps.remove", { app })} onClick={() => onChange(withApps(page, apps.filter((a) => a !== app)))}>
              ×
            </button>
          </span>
        ))}
      </div>
      <div className="row">
        <input
          aria-label={t("pageapps.application")}
          list={listId}
          placeholder="code.exe"
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              add();
            }
          }}
        />
        <datalist id={listId}>
          {suggestions.filter((s) => !apps.includes(s)).map((s) => <option key={s} value={s} />)}
        </datalist>
        <Button onClick={add}>{t("picker.add")}</Button>
        <Button onClick={refresh}>{t("pageapps.refresh")}</Button>
      </div>
      <p className="muted">{t("pageapps.hint")}</p>
      <h4>{t("pageapps.time_title")}</h4>
      <div className="row">
        <label className="switch-row">
          <Switch
            checked={page.time !== undefined}
            label={t("pageapps.time_on")}
            onChange={(checked) => {
              const { time: _old, ...rest } = page;
              onChange(checked ? { ...rest, time: { from: "20:00", to: "23:00" } } : rest);
            }}
          />
          <span>{t("pageapps.time_on")}</span>
        </label>
        {page.time && (
          <>
            <TimeField aria-label={t("pageapps.time_from")} value={page.time.from} onChange={(from) => onChange({ ...page, time: { from, to: page.time!.to } })} />
            <span>–</span>
            <TimeField aria-label={t("pageapps.time_to")} value={page.time.to} onChange={(to) => onChange({ ...page, time: { from: page.time!.from, to } })} />
          </>
        )}
      </div>
      <p className="muted">{t("pageapps.time_hint")}</p>
    </section>
  );
}
