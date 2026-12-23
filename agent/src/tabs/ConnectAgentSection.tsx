import { useState } from "react";
import { t } from "@aisana/shared";
import Button from "../ui/Button";
import Disclosure from "../ui/Disclosure";
import PhIcon from "../ui/PhIcon";
import { Group, SectionHeader } from "../ui/SettingsGroup";
import type { ConnectAgentData } from "./smartModeSample";

export interface ConnectAgentSectionProps {
  data: ConnectAgentData;
  onChange?: (next: ConnectAgentData) => void;
}

/**
 * T73.2 Stage A v2: standalone "Connect your agent" section in Settings -> Links (above Local API).
 * Shows masked token on screen while copying the full command/config (placeholders only in Stage A).
 */
export default function ConnectAgentSection({ data, onChange }: ConnectAgentSectionProps) {
  const [local, setLocal] = useState<ConnectAgentData>(data);
  const [copiedCmd, setCopiedCmd] = useState(false);
  const [copiedCfg, setCopiedCfg] = useState(false);

  const state = onChange ? data : local;
  const update = (patch: Partial<ConnectAgentData>) => {
    const next = { ...state, ...patch };
    if (onChange) onChange(next);
    else setLocal(next);
  };

  const agent = state.agents.find((a) => a.id === state.selectedAgent) ?? state.agents[0];

  const copyText = (text: string, markCopied: (v: boolean) => void) => {
    if (!navigator.clipboard?.writeText) return;
    void navigator.clipboard.writeText(text).then(
      () => {
        markCopied(true);
        window.setTimeout(() => markCopied(false), 1500);
      },
      (err) => {
        console.warn("Failed to copy agent setup snippet:", err);
      },
    );
  };

  return (
    <section className="smart-connect-section" aria-label={t("smart.connect_title")}>
      <SectionHeader title={t("smart.connect_title")} />
      <p className="smart-connect-subtitle">
        {t("smart.connect_subtitle")}
      </p>

      <Group>
        <div className="smart-connect-body">
          <div className="smart-connect-step">
            <div className="smart-block-label">{t("smart.connect_step1")}</div>
            <div
              className="smart-connect-agents"
              role="radiogroup"
              aria-label={t("smart.connect_step1")}
            >
              {state.agents.map((entry) => {
                const selected = entry.id === agent?.id;
                return (
                  <button
                    key={entry.id}
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    className={`smart-connect-agent-btn${selected ? " is-selected" : ""}`}
                    onClick={() => update({ selectedAgent: entry.id })}
                  >
                    <span>{entry.name}</span>
                    {selected && <PhIcon name="check" size={14} />}
                  </button>
                );
              })}
            </div>
          </div>

          {agent && (
            <div className="smart-connect-step">
              <div className="smart-block-label">{t("smart.connect_step2")}</div>
              <div className="smart-command-row">
                <pre className="smart-mcp-code smart-command-code" tabIndex={0}>
                  <code>{agent.displayCommand}</code>
                </pre>
                <Button
                  variant="secondary"
                  onClick={() => copyText(agent.copyCommand, setCopiedCmd)}
                >
                  {copiedCmd ? t("common.copied") : t("common.copy")}
                </Button>
              </div>
              <p className="smart-note">{t(agent.pasteHintKey)}</p>
            </div>
          )}

          <div className="smart-connect-config-wrap">
            <Disclosure title={t("smart.show_config")} defaultOpen={false} className="smart-mcp-disclosure">
              <div className="smart-mcp-body">
                <pre className="smart-mcp-code" tabIndex={0}>
                  <code>{state.displayConfig}</code>
                </pre>
                <div className="smart-mcp-actions">
                  <Button
                    variant="secondary"
                    onClick={() => copyText(state.copyConfig, setCopiedCfg)}
                  >
                    {copiedCfg ? t("common.copied") : t("common.copy")}
                  </Button>
                </div>
              </div>
            </Disclosure>
          </div>

          <div className="smart-connect-status" role="status">
            {state.status === "waiting" && (
              <div className="smart-connect-status-row">
                <span className="smart-connect-status-info">
                  <PhIcon name="circle-notch" size={15} className="talk-spin" />
                  <span>{t("smart.connect_waiting")}</span>
                </span>
              </div>
            )}

            {state.status === "connected" && (
              <div className="smart-connect-status-row">
                <span className="smart-connect-status-info">
                  <span className="smart-agent-dot is-ready" aria-hidden="true" />
                  <span className="smart-connect-status-text">{t("smart.connect_connected")}</span>
                </span>
                <button
                  type="button"
                  className="talk-btn-text smart-connect-action"
                  onClick={() => update({ status: "waiting" })}
                >
                  {t("smart.connect_disconnect")}
                </button>
              </div>
            )}

            {state.status === "failed" && (
              <div className="smart-connect-failed-block">
                <div className="smart-connect-status-row">
                  <span className="smart-connect-status-info">
                    <span className="smart-agent-dot" aria-hidden="true" />
                    <span className="smart-connect-status-text">{t("smart.connect_failed")}</span>
                  </span>
                  <button
                    type="button"
                    className="talk-btn-text smart-connect-action"
                    onClick={() => update({ status: "waiting" })}
                  >
                    {t("smart.connect_retry")}
                  </button>
                </div>
                <p className="smart-note">{t("smart.connect_failed_hint")}</p>
              </div>
            )}
          </div>
        </div>
      </Group>
    </section>
  );
}
