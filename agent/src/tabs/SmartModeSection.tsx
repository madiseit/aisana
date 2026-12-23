import { useState } from "react";
import { t } from "@aisana/shared";
import PhIcon from "../ui/PhIcon";
import { Row } from "../ui/SettingsGroup";
import Switch from "../ui/Switch";
import type {
  SmartAgentEntry,
  SmartAgentId,
  SmartSettingsData,
  SmartWhenMode,
} from "./smartModeSample";

export interface SmartModeSectionProps {
  data: SmartSettingsData;
  onChange?: (next: SmartSettingsData) => void;
}

function statusText(status: SmartAgentEntry["status"]): string {
  switch (status) {
    case "ready":
      return t("smart.state_ready");
    case "login_needed":
      return t("smart.state_login_needed");
    case "not_found":
      return t("smart.state_not_found");
  }
}

/**
 * T73.2 Stage A v2: quiet "Smart mode" section inside Assistant -> "How to work".
 * Controlled/uncontrolled on sample data only; no IPC calls in Stage A.
 */
export default function SmartModeSection({ data, onChange }: SmartModeSectionProps) {
  const [local, setLocal] = useState<SmartSettingsData>(data);
  const [openInstallId, setOpenInstallId] = useState<SmartAgentId | null>(null);

  const state = onChange ? data : local;
  const update = (patch: Partial<SmartSettingsData>) => {
    const next = { ...state, ...patch };
    if (onChange) onChange(next);
    else setLocal(next);
  };

  const selectedEntry = state.agents.find((a) => a.id === state.selectedAgent);
  const needsLogin =
    state.status === "login_needed" ||
    (state.status === "ready" && selectedEntry?.status === "login_needed");

  return (
    <div className="smart-mode-wrap">
      <Row title={t("smart.title")}>
        <Switch
          checked={state.enabled}
          label={t("smart.title")}
          onChange={(enabled) => update({ enabled })}
        />
      </Row>

      {state.enabled && (
        <div className="smart-mode-body">
          {state.status === "searching" ? (
            <div className="smart-searching" role="status">
              <PhIcon name="circle-notch" size={16} className="talk-spin" />
              <span>{t("smart.searching")}</span>
            </div>
          ) : (
            <>
              {state.status === "none" && (
                <p className="smart-note smart-none-note">{t("smart.none_found")}</p>
              )}

              <div className="smart-block-label">{t("smart.agents_label")}</div>
              <div className="smart-agents-list" role="radiogroup" aria-label={t("smart.agents_label")}>
                {state.agents.map((agent) => {
                  const selectable = agent.status !== "not_found";
                  const selected = selectable && state.selectedAgent === agent.id;
                  const installOpen = openInstallId === agent.id;
                  return (
                    <div key={agent.id} className="smart-agent-item">
                      <div className={`smart-agent-row${selected ? " is-selected" : ""}`}>
                        {selectable ? (
                          <button
                            type="button"
                            role="radio"
                            aria-checked={selected}
                            className="smart-agent-btn"
                            onClick={() => update({ selectedAgent: agent.id })}
                          >
                            <span className="smart-agent-name">{agent.name}</span>
                            <span className="smart-agent-meta">
                              <span
                                className={`smart-agent-dot${agent.status === "ready" ? " is-ready" : ""}`}
                                aria-hidden="true"
                              />
                              <span>{statusText(agent.status)}</span>
                            </span>
                            <span className="smart-agent-check" aria-hidden="true">
                              {selected && <PhIcon name="check" size={16} />}
                            </span>
                          </button>
                        ) : (
                          <div className="smart-agent-static">
                            <span className="smart-agent-name is-muted">{agent.name}</span>
                            <span className="smart-agent-meta">
                              <span>{statusText(agent.status)}</span>
                            </span>
                            <button
                              type="button"
                              className="talk-btn-text smart-install-link"
                              aria-expanded={installOpen}
                              onClick={() => setOpenInstallId(installOpen ? null : agent.id)}
                            >
                              {t("smart.how_to_install")}
                            </button>
                          </div>
                        )}
                      </div>
                      {installOpen && agent.status === "not_found" && (
                        <div className="smart-install-hint">
                          <a
                            href={agent.installUrl}
                            target="_blank"
                            rel="noreferrer"
                            className="talk-btn-text smart-install-page-link"
                          >
                            <span>{t("smart.open_install_page")}</span>
                            <PhIcon name="arrow-square-out" size={15} />
                          </a>
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>

              {needsLogin && (
                <p className="smart-note" role="status">
                  {t("smart.login_hint")}
                </p>
              )}

              {state.status !== "none" && (
                <div className="smart-when-block">
                  <div className="smart-block-label">{t("smart.when_label")}</div>
                  <div className="smart-when-options" role="radiogroup" aria-label={t("smart.when_label")}>
                    {(["fallback", "always"] as SmartWhenMode[]).map((mode) => {
                      const active = state.when === mode;
                      return (
                        <button
                          key={mode}
                          type="button"
                          role="radio"
                          aria-checked={active}
                          className={`smart-when-btn${active ? " is-active" : ""}`}
                          onClick={() => update({ when: mode })}
                        >
                          <span>{mode === "fallback" ? t("smart.when_fallback") : t("smart.when_always")}</span>
                          <span className="smart-agent-check" aria-hidden="true">
                            {active && <PhIcon name="check" size={16} />}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              )}

              {state.status !== "none" && (
                <p className="smart-privacy-note">{t("smart.privacy_note")}</p>
              )}
            </>
          )}
        </div>
      )}
    </div>
  );
}
