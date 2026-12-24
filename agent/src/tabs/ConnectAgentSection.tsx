import { useEffect, useRef, useState } from "react";
import { t, type McpCommand, type McpInfo } from "@aisana/shared";
import { call, onMcpChanged } from "../ipc";
import Button from "../ui/Button";
import Disclosure from "../ui/Disclosure";
import { formatDateTime } from "../ui/formatDate";
import PhIcon from "../ui/PhIcon";
import { Group, Row, SectionHeader } from "../ui/SettingsGroup";
import Switch from "../ui/Switch";

export type McpAgentId = "claude" | "codex" | "antigravity";

const MCP_AGENTS: { id: McpAgentId; name: string }[] = [
  { id: "claude", name: "Claude Code" },
  { id: "codex", name: "Codex" },
  { id: "antigravity", name: "Antigravity CLI" },
];

/** Official global MCP config path from https://antigravity.google/docs/mcp/ */
const ANTIGRAVITY_MCP_CONFIG_PATH = "%USERPROFILE%\\.gemini\\config\\mcp_config.json";

function hintKeyForAgent(id: McpAgentId) {
  switch (id) {
    case "claude":
      return "smart.connect_hint_claude" as const;
    case "codex":
      return "smart.connect_hint_codex" as const;
    case "antigravity":
      return "smart.connect_hint_antigravity" as const;
  }
}

export interface ConnectAgentSectionProps {
  /** Optional initial state for unit tests; normal app always reads from `mcp_info` + `mcp_changed`. */
  initialInfo?: McpInfo;
  /** Optional initial command snippet for unit tests. */
  initialCommand?: McpCommand;
  /** Optional initial selected agent for unit tests. */
  initialAgent?: McpAgentId;
}

/**
 * T73.2 Stage B (D-65, PROTOCOL.md §11): "Connect your agent" section in Settings -> Links.
 * Uses real `mcp_info`, `mcp_set`, `mcp_command`, `mcp_reset`, and `mcp_changed`.
 * Tokens are always masked in the UI (`shown`/`configShown`); real secrets (`copy`/`configCopy`)
 * never enter DOM text, aria-label, title, or logs.
 */
export default function ConnectAgentSection({ initialInfo, initialCommand, initialAgent }: ConnectAgentSectionProps = {}) {
  const [info, setInfo] = useState<McpInfo | null>(initialInfo ?? null);
  const [selectedAgent, setSelectedAgent] = useState<McpAgentId>(initialAgent ?? "claude");
  const [command, setCommand] = useState<McpCommand | null>(initialCommand ?? null);
  const [loadingCmd, setLoadingCmd] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirmReset, setConfirmReset] = useState(false);
  const [copiedCmd, setCopiedCmd] = useState(false);
  const [copiedCfg, setCopiedCfg] = useState(false);
  const cmdReqRef = useRef(0);

  useEffect(() => {
    if (initialInfo) return;
    let live = true;
    let off: (() => void) | undefined;

    void call("mcp_info").then(
      (data) => {
        if (live) setInfo(data);
      },
      (err) => {
        if (live) setError(err instanceof Error ? err.message : String(err));
      },
    );

    void onMcpChanged((next) => {
      if (!live) return;
      setInfo(next);
      if (!next.on || next.state === "off") {
        setConfirmReset(false);
      }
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
  }, [initialInfo]);

  useEffect(() => {
    if (!info?.on) return;
    if (initialCommand && selectedAgent === "claude") return;
    const reqId = ++cmdReqRef.current;
    setLoadingCmd(true);
    setError(null);
    void call("mcp_command", { agent: selectedAgent }).then(
      (cmd) => {
        if (cmdReqRef.current === reqId) {
          setCommand(cmd);
          setLoadingCmd(false);
        }
      },
      (err) => {
        if (cmdReqRef.current === reqId) {
          setCommand(null);
          setLoadingCmd(false);
          setError(err instanceof Error ? err.message : String(err));
        }
      },
    );
  }, [info?.on, selectedAgent, initialCommand]);

  const toggleAccess = async (on: boolean) => {
    setBusy(true);
    setError(null);
    setConfirmReset(false);
    try {
      await call("mcp_set", { on });
      const next = await call("mcp_info");
      setInfo(next);
      if (!on) {
        setCommand(null);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const resetAccess = async () => {
    setBusy(true);
    setError(null);
    setConfirmReset(false);
    try {
      await call("mcp_reset");
      const next = await call("mcp_info");
      setInfo(next);
      if (next.on) {
        const cmd = await call("mcp_command", { agent: selectedAgent });
        setCommand(cmd);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const copySecret = (text: string, markCopied: (v: boolean) => void) => {
    if (!text || !navigator.clipboard?.writeText) return;
    void navigator.clipboard.writeText(text).then(
      () => {
        markCopied(true);
        window.setTimeout(() => markCopied(false), 1500);
      },
      () => {
        // Do not log clipboard errors or secret values.
        setError(t("smart.connect_failed"));
      },
    );
  };

  const isOn = Boolean(info?.on);
  const isConnected = isOn && info?.state === "connected";
  const isFailed = isOn && info?.state === "failed";
  const hasCliCommand = Boolean(command?.copy);

  const renderSteps = () => (
    <div className="smart-connect-steps">
      <div className="smart-connect-step">
        <div className="smart-block-label">{t("smart.connect_step1")}</div>
        <div className="smart-connect-agents" role="radiogroup" aria-label={t("smart.connect_step1")}>
          {MCP_AGENTS.map((entry) => {
            const selected = entry.id === selectedAgent;
            return (
              <button
                key={entry.id}
                type="button"
                role="radio"
                aria-checked={selected}
                className={`smart-connect-agent-btn${selected ? " is-selected" : ""}`}
                onClick={() => {
                  setCopiedCmd(false);
                  setCopiedCfg(false);
                  setSelectedAgent(entry.id);
                }}
              >
                <span>{entry.name}</span>
                {selected && <PhIcon name="check" size={14} />}
              </button>
            );
          })}
        </div>
      </div>

      <div className="smart-connect-step">
        <div className="smart-block-label">
          {command && !hasCliCommand ? t("smart.connect_step2_config") : t("smart.connect_step2")}
        </div>
        {loadingCmd && !command ? (
          <div className="smart-searching" role="status">
            <PhIcon name="circle-notch" size={15} className="talk-spin" />
            <span>{t("common.loading")}</span>
          </div>
        ) : command ? (
          hasCliCommand ? (
            <>
              <div className="smart-command-row">
                <pre className="smart-mcp-code smart-command-code" tabIndex={0}>
                  <code>{command.shown}</code>
                </pre>
                <Button
                  variant="secondary"
                  onClick={() => copySecret(command.copy, setCopiedCmd)}
                >
                  {copiedCmd ? t("common.copied") : t("common.copy")}
                </Button>
              </div>
              <p className="smart-note">{t(hintKeyForAgent(selectedAgent))}</p>

              <div className="smart-connect-config-wrap">
                <Disclosure title={t("smart.show_config")} defaultOpen={false} className="smart-mcp-disclosure">
                  <div className="smart-mcp-body">
                    <pre className="smart-mcp-code" tabIndex={0}>
                      <code>{command.configShown}</code>
                    </pre>
                    <div className="smart-mcp-actions">
                      <Button
                        variant="secondary"
                        onClick={() => copySecret(command.configCopy, setCopiedCfg)}
                      >
                        {copiedCfg ? t("common.copied") : t("common.copy")}
                      </Button>
                    </div>
                  </div>
                </Disclosure>
              </div>
            </>
          ) : (
            <>
              {selectedAgent === "antigravity" && (
                <div className="smart-config-path">
                  <span className="smart-note">{t("smart.connect_config_path_label")}</span>
                  <code className="smart-config-path-code">{ANTIGRAVITY_MCP_CONFIG_PATH}</code>
                </div>
              )}
              <pre className="smart-mcp-code" tabIndex={0}>
                <code>{command.configShown}</code>
              </pre>
              <div className="smart-mcp-actions">
                <Button
                  variant="secondary"
                  onClick={() => copySecret(command.configCopy, setCopiedCfg)}
                >
                  {copiedCfg ? t("common.copied") : t("common.copy")}
                </Button>
              </div>
              <p className="smart-note">{t(hintKeyForAgent(selectedAgent))}</p>
            </>
          )
        ) : null}
      </div>
    </div>
  );

  return (
    <section className="smart-connect-section" aria-label={t("smart.connect_title")}>
      <SectionHeader title={t("smart.connect_title")} />
      <p className="smart-connect-subtitle">{t("smart.connect_subtitle")}</p>

      <Group>
        <Row title={t("smart.mcp_access_toggle")}>
          <Switch
            checked={isOn}
            disabled={busy || info === null}
            label={t("smart.mcp_access_toggle")}
            onChange={(next) => void toggleAccess(next)}
          />
        </Row>

        {isOn && (
          <div className="smart-connect-body">
            {isConnected ? (
              <>
                <div className="smart-connect-summary" role="status">
                  <div className="smart-connect-summary-info">
                    <span className="smart-connect-status-info">
                      <span className="smart-agent-dot is-ready" aria-hidden="true" />
                      <span className="smart-connect-status-text">{t("smart.connect_connected")}</span>
                      {info?.client && (
                        <>
                          <span aria-hidden="true">·</span>
                          <span className="smart-connect-client-name">{info.client}</span>
                        </>
                      )}
                    </span>
                    {typeof info?.lastSeenAt === "number" && (
                      <div className="smart-note">
                        {t("smart.connect_last_seen", { time: formatDateTime(info.lastSeenAt) })}
                      </div>
                    )}
                  </div>
                  {!confirmReset && (
                    <button
                      type="button"
                      className="talk-btn-text smart-connect-action"
                      disabled={busy}
                      onClick={() => setConfirmReset(true)}
                    >
                      {t("smart.connect_disconnect")}
                    </button>
                  )}
                </div>

                {confirmReset && (
                  <div className="smart-connect-confirm" role="alertdialog" aria-label={t("smart.connect_disconnect")}>
                    <p className="smart-note smart-connect-confirm-text">{t("smart.connect_disconnect_confirm")}</p>
                    <div className="talk-confirm-actions">
                      <Button variant="secondary" disabled={busy} onClick={() => void resetAccess()}>
                        {t("smart.connect_disconnect")}
                      </Button>
                      <button
                        type="button"
                        className="talk-btn-text smart-connect-action"
                        disabled={busy}
                        onClick={() => setConfirmReset(false)}
                      >
                        {t("common.cancel")}
                      </button>
                    </div>
                  </div>
                )}

                <div className="smart-connect-config-wrap">
                  <Disclosure title={t("smart.show_steps")} defaultOpen={false} className="smart-mcp-disclosure">
                    <div className="smart-connect-collapsed-steps">{renderSteps()}</div>
                  </Disclosure>
                </div>
              </>
            ) : (
              <>
                {renderSteps()}

                <div className="smart-connect-status" role="status">
                  {isFailed ? (
                    <div className="smart-connect-failed-block">
                      <div className="smart-connect-status-row">
                        <span className="smart-connect-status-info">
                          <span className="smart-agent-dot" aria-hidden="true" />
                          <span className="smart-connect-status-text">{t("smart.connect_failed")}</span>
                        </span>
                        {!confirmReset && (
                          <button
                            type="button"
                            className="talk-btn-text smart-connect-action"
                            disabled={busy}
                            onClick={() => setConfirmReset(true)}
                          >
                            {t("smart.connect_disconnect")}
                          </button>
                        )}
                      </div>
                      <p className="smart-note">{t("smart.connect_failed_hint")}</p>
                      {confirmReset && (
                        <div className="smart-connect-confirm" role="alertdialog" aria-label={t("smart.connect_disconnect")}>
                          <p className="smart-note smart-connect-confirm-text">{t("smart.connect_disconnect_confirm")}</p>
                          <div className="talk-confirm-actions">
                            <Button variant="secondary" disabled={busy} onClick={() => void resetAccess()}>
                              {t("smart.connect_disconnect")}
                            </Button>
                            <button
                              type="button"
                              className="talk-btn-text smart-connect-action"
                              disabled={busy}
                              onClick={() => setConfirmReset(false)}
                            >
                              {t("common.cancel")}
                            </button>
                          </div>
                        </div>
                      )}
                    </div>
                  ) : (
                    <div className="smart-connect-status-row">
                      <span className="smart-connect-status-info">
                        <PhIcon name="circle-notch" size={15} className="talk-spin" />
                        <span>{t("smart.connect_waiting")}</span>
                      </span>
                    </div>
                  )}
                </div>
              </>
            )}
          </div>
        )}

        {error && (
          <p className="assist-blocked-error smart-connect-error" role="alert">
            {error}
          </p>
        )}
      </Group>
    </section>
  );
}
