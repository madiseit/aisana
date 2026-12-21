import { useEffect, useState } from "react";
import { locale, t } from "@aisana/shared";
import { call } from "../ipc";
import { releasePageOf, type useUpdates } from "../updates";
import ActionsTab from "./ActionsTab";
import CommandsTab from "./CommandsTab";
import IntegrationsTab from "./IntegrationsTab";
import SettingsTab from "./SettingsTab";
import VoiceSection from "./VoiceSection";
import VoiceHelp from "./VoiceHelp";
import ScreenHelpTab from "./ScreenHelpTab";
import NotesTab from "./NotesTab";
import RemindersTab from "./RemindersTab";
import { isMoreSection, type MoreSection } from "./moreSections";
import Banner from "../ui/Banner";
import Button from "../ui/Button";
import Disclosure from "../ui/Disclosure";
import { formatDateTime } from "../ui/formatDate";
import { Group, PageHeader, Row, SectionHeader } from "../ui/SettingsGroup";
import Switch from "../ui/Switch";
import { RingFace } from "@aisana/ui";

type Updates = ReturnType<typeof useUpdates>;

export type { MoreSection };
export { isMoreSection };

/** T31.3/T37.3: a ZIP on the desktop for troubleshooting. Its content is shown first; the owner decides whether to send it. */
export function ProblemReport({ initialFiles }: { initialFiles?: { name: string; text: string }[] } = {}) {
  const [busy, setBusy] = useState(false);
  const [files, setFiles] = useState(initialFiles ?? null);
  const [saved, setSaved] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function work(job: () => Promise<void>) {
    setBusy(true);
    setError(null);
    try {
      await job();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  const open = () =>
    work(async () => {
      setSaved(null);
      setFiles(await call("preview_problem_report"));
    });
  const save = () => work(async () => setSaved(await call("save_problem_report")));

  return (
    <>
      <SectionHeader id="section-about-report" title={t("about.report")} />
      <Group>
        <Row title={t("about.report_row")} description={t("about.report_hint")}>
          <Button disabled={busy} onClick={() => void open()}>
            {busy ? t("about.report_busy") : t("m37.report_open")}
          </Button>
        </Row>
        {files && (
          <div className="report-preview">
            <p className="muted">{t("m37.report_preview")}</p>
            {files.map((file) => (
              <details key={file.name}>
                <summary>{file.name}</summary>
                <pre>{file.text}</pre>
              </details>
            ))}
            <div className="row" style={{ gap: 8 }}>
              <Button variant="primary" disabled={busy} onClick={() => void save()}>
                {t("about.report_save")}
              </Button>
              <Button disabled={busy} onClick={() => setFiles(null)}>
                {t("common.close")}
              </Button>
            </div>
          </div>
        )}
      </Group>
      {saved && <p className="ok-text" role="status">{t("about.report_saved", { path: saved })}</p>}
      {error && <Banner kind="error">{error}</Banner>}
    </>
  );
}

/** The version, what is new, and the daily check for a newer release (ARCHITECTURE.md 8a). */
export function About({ updates, onNavigate }: { updates: Updates; onNavigate?: (target: string) => void }) {
  const [version, setVersion] = useState<string | null>(null);
  const [enabled, setEnabled] = useState(true);
  const { status, check, checking } = updates;

  // Opening `About` asks GitHub at once (ARCHITECTURE.md 8a), unless the check is switched off.
  useEffect(() => {
    call("get_status").then((s) => setVersion(s.version), () => {});
    call("get_config").then(
      (c) => {
        setEnabled(c.updateCheck !== false);
        if (c.updateCheck !== false) void check();
      },
      () => {},
    );
  }, [check]);

  async function toggle(on: boolean) {
    setEnabled(on);
    try {
      const config = await call("get_config");
      await call("save_config", { config: { ...config, updateCheck: on } });
    } catch {
      setEnabled(!on);
    }
  }

  const isUpToDate = Boolean(status && !status.failed && status.checkedAt != null && !status.available);
  const checked =
    status?.checkedAt != null
      ? `${t("about.last_check", { time: formatDateTime(status.checkedAt) })}${isUpToDate ? ` · ${t("about.up_to_date_short")}` : ""}`
      : t("about.never_checked");
  return (
    <div className="page-container">
      <PageHeader icon="info" title={t("more.about")} />

      <Group id="about-version">
        <div style={{ padding: "16px 0", display: "flex", gap: 18, alignItems: "center" }}>
          <RingFace state="idle" variant="mini" size={96} staticFrame />
          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <div style={{ fontSize: 22, fontWeight: 600, lineHeight: 1.2 }}>
              {t("sidebar.group.assistant")}
            </div>
            {version && (
              <div className="muted" style={{ fontSize: 13 }}>
                {`v${version}`}
              </div>
            )}
            <p style={{ margin: "4px 0 0", fontSize: 15, fontWeight: 400 }}>{t("about.text")}</p>
            <p className="muted" style={{ margin: 0, fontSize: 12 }}>{t("about.licence")}</p>
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 8 }}>
              <Button onClick={() => void call("open_release", { url: "https://aisana.madiseit.com" })}>
                {t("about.website")}
              </Button>
              <Button onClick={() => void call("open_release", { url: "https://github.com/madiseit/aisana" })}>
                {t("about.github")}
              </Button>
            </div>
          </div>
        </div>
      </Group>

      <SectionHeader id="section-about-data" title={t("about.data")} />
      <Group>
        <div className="about-data-row">
          <span className="about-data-hint">{t("about.run_setup_hint")}</span>
          <div className="row" style={{ gap: 8, flexWrap: "nowrap", flex: "none" }}>
            <Button onClick={() => window.dispatchEvent(new CustomEvent("aisana:run-setup", { detail: { step: 0 } }))}>
              {t("about.run_setup")}
            </Button>
            {onNavigate && (
              <Button variant="secondary" onClick={() => onNavigate("settings")}>
                {t("about.backup_link")}
              </Button>
            )}
          </div>
        </div>
      </Group>

      <SectionHeader id="section-about-updates" title={t("about.updates")} />
      <Group>
        <Row title={t("about.updates_toggle")} description={t("about.updates_hint")}>
          <Switch checked={enabled} onChange={(val) => void toggle(val)} />
        </Row>
        <Row title={t("about.check_now")} description={checked}>
          <Button disabled={checking} onClick={() => void check()}>
            {checking ? t("about.checking") : t("about.check_now")}
          </Button>
        </Row>
      </Group>

      {status?.failed && <p className="warn-text">{t("about.check_failed")}</p>}

      <ProblemReport />

      <Disclosure title={t("about.licenses")} className="about-licenses">
        <p className="muted">{t("about.models")}</p>
      </Disclosure>
    </div>
  );
}

/** The sections of the more group, now navigated directly from the sidebar (DESIGN.md 4.14). */
export default function MoreTab({ section, updates, onNavigate }: { section: MoreSection; onSection?: (s: MoreSection) => void; updates: Updates; onNavigate?: (target: string) => void }) {
  return (
    <div className="more-body">
      {section === "commands" && <CommandsTab />}
      {section === "actions" && <ActionsTab />}
      {section === "integrations" && <IntegrationsTab />}
      {section === "settings" && <SettingsTab />}
      {section === "voice" && <VoiceSection />}
      {section === "screen_help" && <ScreenHelpTab />}
      {section === "notes" && <NotesTab />}
      {section === "reminders" && <RemindersTab />}
      {section === "about" && <About updates={updates} onNavigate={onNavigate} />}
    </div>
  );
}
