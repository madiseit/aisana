import { useCallback, useEffect, useMemo, useState } from "react";
import { t, type ConfigFile, type HttpCheck, type LyricsPcOverlay, type ValidationIssue } from "@aisana/shared";
import { call } from "../ipc";
import Banner from "../ui/Banner";
import Button from "../ui/Button";
import Field from "../ui/Field";
import PhIcon from "../ui/PhIcon";
import SearchField from "../ui/SearchField";
import { Group, PageHeader, Row, SectionHeader } from "../ui/SettingsGroup";
import { makeActionId } from "../editor/addButton";
import WeatherSection from "./WeatherSection";
import ObsSection from "./ObsSection";
import AiSection from "./AiSection";
import TwitchSection from "./TwitchSection";
import YoutubeSection from "./YoutubeSection";
import MailSection from "./MailSection";
import WinNotifSection from "./WinNotifSection";
import LyricsSection from "./LyricsSection";
import HaSection from "./HaSection";
import CalendarSection from "./CalendarSection";
import { lyricsGet, lyricsOverlaySet, lyricsSet } from "./lyricsIpc";
import Switch from "../ui/Switch";
import Disclosure from "../ui/Disclosure";
import Modal from "../ui/Modal";
import ConnectAgentSection from "./ConnectAgentSection";
import type { ConnectAgentData } from "./smartModeSample";
import {
  buildIntegrationsList,
  filterIntegrations,
  type IntegrationCategory,
  type IntegrationDef,
  type IntegrationFilterChip,
} from "./integrationsCatalog";

function CopyButton({ text }: { text: string }) {
  const [done, setDone] = useState(false);
  return (
    <Button
      onClick={() => {
        void navigator.clipboard.writeText(text).then(() => {
          setDone(true);
          window.setTimeout(() => setDone(false), 1500);
        });
      }}
    >
      {done ? t("common.copied") : t("common.copy")}
    </Button>
  );
}

function CommandBox({ title, command }: { title: string; command: string }) {
  return (
    <div className="command-box" style={{ marginBottom: 12 }}>
      <div className="row between">
        <strong>{title}</strong>
        <CopyButton text={command} />
      </div>
      <textarea className="mono" readOnly rows={command.split("\n").length} value={command} onFocus={(e) => e.currentTarget.select()} />
    </div>
  );
}

const newCheck = (n: number): HttpCheck => ({ id: `check-${n}`, label: "", url: "https://", intervalSec: 60, timeoutSec: 5 });

/** The ID of a check is made from its name and never typed. */
const checkId = (label: string, existing: HttpCheck[]): string => makeActionId(label || "check", Object.fromEntries(existing.map((c) => [c.id, 1])));

export default function IntegrationsTab({ connectAgent }: { connectAgent?: ConnectAgentData } = {}) {
  const [config, setConfig] = useState<ConfigFile | null>(null);
  const [port, setPort] = useState(9247);
  const [showToken, setShowToken] = useState(false);
  const [confirmRegen, setConfirmRegen] = useState(false);
  const [checks, setChecks] = useState<HttpCheck[]>([]);
  const [editing, setEditing] = useState<{ index: number; check: HttpCheck } | null>(null);
  const [issues, setIssues] = useState<ValidationIssue[]>([]);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Catalog UI state
  const [activeIntegration, setActiveIntegration] = useState<string | null>(null);
  const [filterChip, setFilterChip] = useState<IntegrationFilterChip>("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [lyricsEnabled, setLyricsEnabled] = useState(false);
  const [lyricsPc, setLyricsPc] = useState<LyricsPcOverlay>("auto");
  const [use, setUse] = useState({ webhooks: false, batteryWidget: false });

  const load = useCallback(async () => {
    const c = await call("get_config");
    const s = await call("get_status");
    const lyr = await lyricsGet();
    const [actions, layout] = await Promise.all([call("get_actions"), call("get_layout")]);
    setUse({
      webhooks: Object.values(actions.actions).some((a) => a.type === "http"),
      batteryWidget: layout.pages.some((p) => p.items.some((item) => item.kind === "battery")),
    });
    setConfig(c);
    setChecks(c.collectors.checks);
    setPort(s.listening?.port ?? c.port);
    setLyricsEnabled(lyr.enabled);
    setLyricsPc(lyr.pcOverlay);
  }, []);

  const toggleLyrics = useCallback(async (next: boolean) => {
    const prev = lyricsEnabled;
    setLyricsEnabled(next);
    try {
      await lyricsSet(next);
      setMessage(t("common.saved"));
    } catch (e) {
      setLyricsEnabled(prev);
      setError(String(e));
    }
  }, [lyricsEnabled]);

  const changeLyricsPc = useCallback(async (next: LyricsPcOverlay) => {
    const prev = lyricsPc;
    setLyricsPc(next);
    try {
      await lyricsOverlaySet(next);
      setMessage(t("common.saved"));
    } catch (e) {
      setLyricsPc(prev);
      setError(String(e));
    }
  }, [lyricsPc]);

  useEffect(() => {
    load().catch((e) => setError(String(e)));
  }, [load]);

  const integrationsList: IntegrationDef[] = useMemo(() => {
    if (!config) return [];
    return buildIntegrationsList(config, checks.length, lyricsEnabled, use);
  }, [config, checks.length, lyricsEnabled, use]);

  const catalogIntegrations = useMemo(() => integrationsList.filter((i) => i.id !== "api_token"), [integrationsList]);

  const filteredIntegrations = useMemo(() => {
    return filterIntegrations(catalogIntegrations, filterChip, searchQuery);
  }, [catalogIntegrations, filterChip, searchQuery]);

  const connectedList = useMemo(() => {
    return catalogIntegrations.filter((i) => i.connected);
  }, [catalogIntegrations]);

  if (error) return <Banner kind="error">{error}</Banner>;
  if (!config) return <p>{t("common.loading")}</p>;

  const token = config.apiToken;
  const base = `http://127.0.0.1:${port}`;
  const auth = `-H "Authorization: Bearer ${token}"`;

  // JSON goes through a file: Windows PowerShell 5.1 mangles quotes in arguments of native programs.
  const curlJson = [
    `Set-Content -Path notify.json -Encoding ascii -Value '{"title":"Deploy finished","body":"web@1.4.2","level":"success","source":"ci"}'`,
    `curl.exe -s -X POST ${base}/api/notify ${auth} -H "Content-Type: application/json" --data-binary "@notify.json"`,
  ].join("\n");
  const curlText = `curl.exe -s -X POST ${base}/api/notify ${auth} -H "Content-Type: text/plain" -d "Backup finished"`;
  const powershell = `Invoke-RestMethod -Method Post -Uri ${base}/api/notify -Headers @{ Authorization = "Bearer ${token}" } -ContentType "application/json" -Body (@{ title = "Deploy finished"; level = "success" } | ConvertTo-Json)`;
  const curlStatus = [
    `Set-Content -Path status.json -Encoding ascii -Value '{"id":"my-job","label":"My job","state":"running","text":"working","group":"jobs","ttlSec":900}'`,
    `curl.exe -s -X POST ${base}/api/status ${auth} -H "Content-Type: application/json" --data-binary "@status.json"`,
  ].join("\n");

  async function regenerate() {
    setConfirmRegen(false);
    const result = await call("regenerate_api_token");
    setConfig({ ...config!, apiToken: result.apiToken });
  }

  async function saveChecks(next: HttpCheck[]) {
    const result = await call("save_config", { config: { ...config!, collectors: { ...config!.collectors, checks: next } } });
    if (result.ok) {
      setIssues([]);
      setMessage(t("common.saved"));
      await load();
    } else {
      setIssues(result.issues);
      setMessage(null);
    }
  }

  // If a detail section is opened
  if (activeIntegration !== null) {
    return (
      <div className="page-container">
        <div className="integrations-detail-header">
          <Button variant="secondary" onClick={() => setActiveIntegration(null)}>
            <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
              <PhIcon name="arrow-left" size={16} />
              {t("integ.back_to_catalog")}
            </span>
          </Button>
        </div>

        {activeIntegration === "obs" && <ObsSection config={config} onSaved={load} />}
        {activeIntegration === "twitch" && <TwitchSection config={config} onSaved={load} />}
        {activeIntegration === "youtube" && <YoutubeSection config={config} onSaved={load} />}
        {activeIntegration === "mail" && <MailSection config={config} onSaved={load} />}
        {activeIntegration === "winnotif" && <WinNotifSection config={config} onSaved={load} />}
        {activeIntegration === "weather" && <WeatherSection config={config} onSaved={load} />}
        {activeIntegration === "ai" && <AiSection config={config} onSaved={load} />}
        {activeIntegration === "lyrics" && <LyricsSection enabled={lyricsEnabled} onToggle={(v) => void toggleLyrics(v)} pcOverlay={lyricsPc} onPcOverlay={(m) => void changeLyricsPc(m)} />}
        {activeIntegration === "ha" && <HaSection onSaved={() => void load()} />}
        {activeIntegration === "calendar" && <CalendarSection onSaved={() => void load()} />}
        {activeIntegration === "bluetooth" && (
          <div>
            <PageHeader title={t("m29.integ_bt_name")} subtitle={t("m29.integ_bt_desc")} />
            <Group>
              <div style={{ padding: "14px 16px", fontSize: "var(--font-sm)", color: "var(--text-muted)" }}>
                {t("m29.integ_bt_hint")}
              </div>
            </Group>
          </div>
        )}
        {activeIntegration === "webhook" && (
          <div>
            <PageHeader title={t("m29.integ_webhook_name")} subtitle={t("m29.integ_webhook_desc")} />
            <Group>
              <div style={{ padding: "14px 16px", fontSize: "var(--font-sm)", color: "var(--text-muted)" }}>
                {t("m29.integ_webhook_hint")}
              </div>
            </Group>
          </div>
        )}

        {activeIntegration === "api_token" && (
          <div>
            <PageHeader title={t("integ.api_token")} />
            <Group>
              <div style={{ padding: "14px 0" }}>
                <div className="row">
                  <input className="mono grow" readOnly type={showToken ? "text" : "password"} value={token} aria-label={t("integ.api_token")} />
                  <Button onClick={() => setShowToken(!showToken)}>{showToken ? t("integ.hide") : t("integ.show")}</Button>
                  <CopyButton text={token} />
                  <Button variant="danger" onClick={() => setConfirmRegen(true)}>
                    {t("integ.regenerate")}
                  </Button>
                </div>
                {confirmRegen && (
                  <div style={{ marginTop: 12 }}>
                    <Banner kind="warning">
                      <span>{t("integ.regenerate_warning")}</span>
                      <span className="row">
                        <Button variant="danger" onClick={() => void regenerate()}>
                          {t("integ.regenerate")}
                        </Button>
                        <Button onClick={() => setConfirmRegen(false)}>{t("common.cancel")}</Button>
                      </span>
                    </Banner>
                  </div>
                )}
                <div style={{ marginTop: 12 }}>
                  <Button variant="secondary" onClick={() => setActiveIntegration("examples")}>
                    {t("integ.show_examples")}
                  </Button>
                </div>
              </div>
            </Group>
          </div>
        )}

        {activeIntegration === "checks" && (
          <div>
            <PageHeader title={t("integ.checks")} subtitle={t("integ.checks_hint")} />
            <Group>
              <div style={{ padding: "14px 0" }}>
                {checks.length === 0 && <p className="muted">{t("integ.no_checks")}</p>}
                <ul className="plain-list" style={{ marginBottom: 12 }}>
                  {checks.map((c, i) => (
                    <li key={i} className="check-row" style={{ display: "flex", gap: 10, alignItems: "center", padding: "8px 0" }}>
                      <span className="status-dot wait" aria-hidden="true" />
                      <strong>{c.label}</strong>
                      <span className="muted grow">{c.url}</span>
                      <Button onClick={() => setEditing({ index: i, check: c })}>{t("integ.edit")}</Button>
                      <Button onClick={() => void saveChecks(checks.filter((_, n) => n !== i))}>{t("integ.remove")}</Button>
                    </li>
                  ))}
                </ul>
                {issues.length > 0 && (
                  <div style={{ marginBottom: 12 }}>
                    <Banner kind="error">
                      <ul>
                        {issues.map((iss, n) => (
                          <li key={n}>{iss.message}</li>
                        ))}
                      </ul>
                    </Banner>
                  </div>
                )}
                {message && (
                  <div style={{ marginBottom: 12 }}>
                    <Banner kind="success">{message}</Banner>
                  </div>
                )}
                <div className="row">
                  <Button variant="primary" disabled={checks.length >= 20} onClick={() => setEditing({ index: -1, check: newCheck(checks.length + 1) })}>
                    {t("integ.add_check")}
                  </Button>
                </div>
              </div>
            </Group>

            {editing && (
              <Modal
                persistent
                title={editing.index < 0 ? t("integ.add_check") : t("integ.edit_check")}
                onClose={() => setEditing(null)}
                footer={
                  <>
                    <Button onClick={() => setEditing(null)}>{t("common.cancel")}</Button>
                    <Button
                      variant="primary"
                      onClick={() => {
                        const next = editing.index < 0 ? [...checks, { ...editing.check, id: checkId(editing.check.label, checks) }] : checks.map((c, n) => (n === editing.index ? editing.check : c));
                        setEditing(null);
                        void saveChecks(next);
                      }}
                    >
                      {t("common.save")}
                    </Button>
                  </>
                }
              >
                <Field label={t("integ.check_name")}>
                  <input autoFocus value={editing.check.label} onChange={(e) => setEditing({ ...editing, check: { ...editing.check, label: e.target.value } })} />
                </Field>
                <Field label={t("integ.check_address")}>
                  <input value={editing.check.url} onChange={(e) => setEditing({ ...editing, check: { ...editing.check, url: e.target.value } })} />
                </Field>
                <Disclosure title={t("common.more_options")}>
                  <div className="grid-4">
                    <Field label={t("integ.check_every")}>
                      <input type="number" value={editing.check.intervalSec} onChange={(e) => setEditing({ ...editing, check: { ...editing.check, intervalSec: Number(e.target.value) } })} />
                    </Field>
                    <Field label={t("integ.give_up")}>
                      <input type="number" value={editing.check.timeoutSec} onChange={(e) => setEditing({ ...editing, check: { ...editing.check, timeoutSec: Number(e.target.value) } })} />
                    </Field>
                    <Field label={t("integ.expected")} hint={t("integ.expected_hint")}>
                      <input
                        type="number"
                        placeholder="200"
                        value={editing.check.expectStatus ?? ""}
                        onChange={(e) => setEditing({ ...editing, check: { ...editing.check, expectStatus: e.target.value === "" ? undefined : Number(e.target.value) } })}
                      />
                    </Field>
                    <Field label={t("integ.group")}>
                      <input value={editing.check.group ?? ""} onChange={(e) => setEditing({ ...editing, check: { ...editing.check, group: e.target.value || undefined } })} />
                    </Field>
                  </div>
                </Disclosure>
              </Modal>
            )}
          </div>
        )}

        {activeIntegration === "examples" && (
          <div>
            <PageHeader title={t("integ.show_examples")} />
            <SectionHeader title={t("integ.send_notification")} />
            <Group>
              <div style={{ padding: "14px 0" }}>
                <CommandBox title="curl.exe (JSON)" command={curlJson} />
                <CommandBox title={t("integ.curl_plain")} command={curlText} />
                <CommandBox title="PowerShell" command={powershell} />
                <div>
                  <Button onClick={() => void call("send_test_notification")}>{t("integ.send_test")}</Button>
                </div>
              </div>
            </Group>

            <SectionHeader title={t("integ.update_status")} />
            <Group>
              <div style={{ padding: "14px 0" }}>
                <CommandBox title="curl.exe" command={curlStatus} />
              </div>
            </Group>
          </div>
        )}
      </div>
    );
  }

  // Catalog View
  return (
    <div className="page-container integrations-page">
      <PageHeader icon="plugs-connected" title={t("integ.catalog_title")} />

      {/* Top Status Bar: up to 4 overlapping connected icons and N connected with caret-right */}
      {/* Search + Filter Chips in one row */}
      <div className="integrations-toolbar">
        <SearchField
          value={searchQuery}
          onChange={setSearchQuery}
          placeholder={t("sidebar.search")}
          ariaLabel={t("sidebar.search")}
          clearLabel={t("library.clear")}
        />

        <div className="integrations-chips" role="radiogroup">
          {(
            [
              { id: "all", label: t("integ.filter_all") },
              { id: "connected", label: `${t("integ.filter_connected")} (${connectedList.length})` },
              { id: "streaming", label: t("integ.filter_streaming") },
              { id: "notifications", label: t("integ.filter_notifications") },
              { id: "data", label: t("integ.filter_data") },
              { id: "developers", label: t("integ.filter_developers") },
            ] as const
          ).map((chip) => (
            <button
              key={chip.id}
              type="button"
              className={`integrations-chip${filterChip === chip.id ? " active" : ""}`}
              onClick={() => setFilterChip(chip.id)}
            >
              {chip.label}
            </button>
          ))}
        </div>
      </div>

      {/* Cards Grid: 3 cols >= 1000px, 2 cols < 1000px, 1 col <= 640px */}
      <div className="integrations-grid">
        {filteredIntegrations.map((item) => {
          const desc = t(item.descKey);
          return (
            <div
              key={item.id}
              id={`section-integrations-${item.id}`}
              className="integration-card"
              onClick={() => setActiveIntegration(item.id)}
              role="button"
              tabIndex={0}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  setActiveIntegration(item.id);
                }
              }}
            >
              <div className="integration-badge">
                <PhIcon name={item.icon} size={22} />
              </div>
              <div className="integration-card-content">
                <div className="integration-card-head">
                  <span className="integration-card-name">{item.name}</span>
                  {!item.toggle && item.connected && (
                    <span className="integration-connected-badge">
                      <span className="check-icon">
                        <PhIcon name="check" size={14} />
                      </span>
                      {t("integ.connected")}
                    </span>
                  )}
                </div>
                <div className="integration-card-desc" title={desc}>
                  {desc}
                </div>
              </div>
              <div className="integration-card-action">
                {item.toggle ? (
                  <span onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.stopPropagation()}>
                    <Switch
                      checked={item.connected}
                      onChange={(next) => void toggleLyrics(next)}
                      aria-label={item.name}
                    />
                  </span>
                ) : (
                  <PhIcon name="caret-right" size={16} color="var(--muted)" />
                )}
              </div>
            </div>
          );
        })}
      </div>

      {/* T73.2 Stage A v2: standalone "Connect your agent" section above Local API */}
      {connectAgent && <ConnectAgentSection data={connectAgent} />}

      {/* Local API kept separate from connected external accounts (T70.6b, item 13) */}
      <SectionHeader title={t("integ.local_api_section")} />
      <Group>
        <Row title={t("integ.api_token")} description={t("integ.item_api_desc")} icon="key">
          <Button variant="secondary" onClick={() => setActiveIntegration("api_token")}>
            {t("integ.show_examples")}
          </Button>
        </Row>
      </Group>
    </div>
  );
}
