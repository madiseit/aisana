import { useEffect, useState } from "react";
import { LANGUAGE_NAMES, sizeNumber, t, type Language, type LanguageSetting, type LayoutFile, type VoiceStatus } from "@aisana/shared";
import { RingFace } from "@aisana/ui";
import { call, onVoiceStatus } from "../ipc";
import { saveLanguage } from "../language";
import { languageSelectOptions } from "./LanguageOptions";
import Banner from "../ui/Banner";
import Button from "../ui/Button";
import Disclosure from "../ui/Disclosure";
import Modal from "../ui/Modal";
import PhIcon from "../ui/PhIcon";
import Select from "../ui/Select";
import { Group, PageHeader, Row } from "../ui/SettingsGroup";
import PairingTab from "./PairingTab";
import { formatHardware, voiceMode } from "./VoiceSection";
import SpeechLanguages, { speechLangsOf } from "./SpeechLanguages";
import { voiceErrorCopy } from "./voiceM28Types";
import { downloadingText, enableLabel, useDownloadEta } from "./downloadEta";
import { formatChord } from "../editor/addButton";
import VoiceTrainModal from "./VoiceTrainModal";

export const WIZARD_KEY = "decka.wizard.done.v1";

/** The guide is shown once: the flag lives in this window's storage (it may be blocked, then it simply shows again). */
export function wizardDone(storage: Pick<Storage, "getItem"> | undefined = safeStorage()): boolean {
  try {
    return storage?.getItem(WIZARD_KEY) === "1";
  } catch {
    return false;
  }
}

export function markWizardDone(storage: Pick<Storage, "setItem"> | undefined = safeStorage()): void {
  try {
    storage?.setItem(WIZARD_KEY, "1");
  } catch {
    // storage blocked: nothing to remember it with
  }
}

function safeStorage(): Storage | undefined {
  try {
    return window.localStorage;
  } catch {
    return undefined;
  }
}

/** The model this PC should take (DATA_MODEL.md 12.2, `ai::hardware::recommend_model`). */
export const recommendedModel = (hw: VoiceStatus["hardware"]): "standard" | "light" => ((hw.vramGb ?? 0) >= 6 || hw.ramGb >= 16 ? "standard" : "light");

/** T31.4b first-run wizard: 3 steps (Phone -> Voice -> Done), Skip on every step. */
export default function FirstRun({
  onClose,
  startStep = 0,
  initialVoiceStatus,
}: {
  onClose: () => void;
  startStep?: number;
  initialVoiceStatus?: VoiceStatus;
}) {
  const [step, setStep] = useState(startStep);
  const [layout, setLayout] = useState<LayoutFile | null>(null);
  // `null` until the PC answers: nothing about its hardware or the download is made up.
  const [voice, setVoice] = useState<VoiceStatus | null>(initialVoiceStatus ?? null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [trainOpen, setTrainOpen] = useState(false);
  const [langsOpen, setLangsOpen] = useState(false);

  useEffect(() => {
    let active = true;
    call("get_layout").then(
      (l) => active && setLayout(l),
      (e) => active && setError(String(e)),
    );
    if (!initialVoiceStatus) {
      call("voice_status").then(
        (s) => active && setVoice(s),
        (e) => active && setError(String(e)),
      );
      let off: (() => void) | null = null;
      onVoiceStatus((s) => {
        if (active) setVoice(s);
      }).then(
        (unlisten) => {
          if (active) off = unlisten;
          else unlisten();
        },
        (e) => active && setError(String(e)),
      );
      return () => {
        active = false;
        off?.();
      };
    }
    return () => {
      active = false;
    };
  }, [initialVoiceStatus]);

  function finish() {
    markWizardDone();
    onClose();
  }

  function chooseLanguage(next: LanguageSetting) {
    setLayout((l) => (l ? { ...l, display: { ...l.display, language: next } } : l));
    void saveLanguage(next);
  }

  async function selectModel(model: "standard" | "light") {
    setBusy(true);
    setError(null);
    try {
      setVoice(await call("voice_set", { model }));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function selectSpeech(speechLangs: string[]) {
    setError(null);
    try {
      setVoice(await call("voice_set", { speechLangs }));
    } catch (e) {
      setError(String(e));
    }
  }

  async function runVoice(cmd: "voice_enable" | "voice_cancel") {
    setBusy(true);
    setError(null);
    try {
      const next = await call(cmd);
      setVoice(next);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  const eta = useDownloadEta(voice);
  // T37.1: the last step says what is true now: how to talk, that the download still runs, or that voice is off.
  const doneHint = !voice
    ? ""
    : voice.state === "ready" || voice.state === "loading"
      ? t("m37.how_to_talk", { hotkey: formatChord(voice.hotkey) })
      : voice.state === "downloading"
        ? [
            downloadingText(voice.progress, sizeNumber(voice.downloadGb, 1), "m37.done_downloading"),
            eta,
          ].filter(Boolean).join(" ")
        : t("m37.done_voice_off");
  const titles = [
    t("wizard.welcome.title"),
    t("wizard.phone.connect_first"),
    t("m31.wizard_voice_title"),
    t("m31.wizard_done_title"),
  ];
  const downloadSize = voice ? sizeNumber(voice.downloadGb, 1) : "";
  const phrases = t("voice.home_examples")
    .split("\n")
    .map((s) => s.trim())
    .filter(Boolean)
    .slice(0, 3);

  const voiceRatio =
    voice?.progress && voice.progress.total > 0 ? voice.progress.done / voice.progress.total : undefined;

  return (
    <div className="wizard" role="dialog" aria-label={t("wizard.welcome.title")}>
      <div className="wizard-card">
        <div className="wizard-topbar">
          <div className="wizard-steps-bar" aria-hidden="true">
            {[0, 1, 2, 3].map((n) => (
              <span
                key={n}
                className={`wizard-step-pill${n === step ? " active" : n < step ? " done" : ""}`}
              />
            ))}
          </div>
          <span className="wizard-step-label">{t("wizard.step", { n: step + 1, title: titles[step] ?? "" })}</span>
          {step === 0 && (
            <div className="wizard-lang">
              <Select
                aria-label={t("settings.language")}
                value={layout?.display.language ?? "auto"}
                options={languageSelectOptions()}
                onChange={(val) => chooseLanguage(val as LanguageSetting)}
              />
            </div>
          )}
        </div>

        {error && <Banner kind="error">{error}</Banner>}

        {step === 0 && (
          <div className="wizard-hero" style={{ flexDirection: "column", textAlign: "center", padding: "20px 0 8px" }}>
            <RingFace state="idle" variant="mini" size={160} />
            <PageHeader title={t("wizard.welcome.title")} subtitle={t("wizard.welcome.desc")} />
          </div>
        )}

        {step === 1 && (
          <div className="wizard-body">
            <PageHeader icon="device-mobile" title={t("wizard.phone.connect_first")} />
            <PairingTab embedded />
          </div>
        )}

        {step === 2 && (
          <div className="wizard-body">
            {!voice && !error && <p className="muted">{t("common.loading")}</p>}
            {voice && (() => {
              const chosenLangs = speechLangsOf(voice)
                .map((c) => LANGUAGE_NAMES[c as Language] ?? c)
                .join(", ");
              return (
                <>
                  <Group>
                    {voice.state === "downloading" ? (
                      <div style={{ padding: "18px 4px" }}>
                        <div style={{ display: "flex", alignItems: "center", gap: 12, marginBottom: 8 }}>
                          <RingFace state="work" variant="mini" size={40} progress={voiceRatio} />
                          <p style={{ margin: 0 }}>
                            {downloadingText(voice.progress, downloadSize)}
                            {eta && ` · ${eta}`}
                          </p>
                        </div>
                        <div className="progress-bar">
                          <div
                            className="progress-fill"
                            style={{
                              width: `${
                                voice.progress && voice.progress.total > 0
                                  ? Math.min(100, Math.round((voice.progress.done / voice.progress.total) * 100))
                                  : 0
                              }%`,
                            }}
                          />
                        </div>
                        <p style={{ marginTop: 10, marginBottom: 0 }}>{t("m37.download_background")}</p>
                        <div style={{ marginTop: 12 }}>
                          <Button disabled={busy} onClick={() => void runVoice("voice_cancel")}>
                            {t("m37.pause_download")}
                          </Button>
                          <p className="muted" style={{ fontSize: 13, marginTop: 8, marginBottom: 0 }}>
                            {t("m37.download_kept")}
                          </p>
                        </div>
                      </div>
                    ) : voice.state === "loading" ? (
                      <div style={{ padding: "18px 4px" }}>
                        <p className="muted">{t("voice.loading")}</p>
                      </div>
                    ) : voice.state === "ready" ? (
                      <div style={{ padding: "18px 4px" }}>
                        <div style={{ display: "flex", alignItems: "center", gap: 8, color: "var(--text)" }}>
                          <PhIcon name="check" size={16} color="var(--muted)" />
                          <span>{t("m31.wizard_voice_ready")}</span>
                        </div>
                        <div className="row" style={{ marginTop: 14, justifyContent: "space-between", alignItems: "center", gap: 12 }}>
                          <div>
                            <div style={{ fontWeight: 500 }}>{t("train.title")}</div>
                            <div className="muted" style={{ fontSize: 13 }}>{t("train.wizard_step_hint")}</div>
                          </div>
                          <Button disabled={busy} onClick={() => setTrainOpen(true)}>
                            {t("train.start_btn")}
                          </Button>
                        </div>
                      </div>
                    ) : (
                      <div className="voice-off-card">
                        <h2 className="voice-off-title">{t("voice.enable_heading")}</h2>
                        <p style={{ margin: "2px 0 8px" }}>{t("voice.try_after_download")}</p>
                        {voice.state === "error" && voice.error && (
                          <Banner kind="error">{voice.reason ? voiceErrorCopy(voice.reason, voice.exitCode).reason : voice.error}</Banner>
                        )}
                        <div>
                          <Button variant="primary" disabled={busy} onClick={() => void runVoice("voice_enable")}>
                            {voice.remainingBytes ? enableLabel(voice, downloadSize) : t("voice.smart_download_btn", { size: t("size.gb", { n: downloadSize }) })}
                          </Button>
                        </div>
                        <p className="muted" style={{ fontSize: 13, margin: "4px 0 0" }}>
                          {t("voice.local_offline")}
                        </p>
                        <div className="voice-off-langs">
                          <span>{t("voice.langs_inline", { langs: chosenLangs })}</span>
                          <button type="button" className="voice-text-btn" disabled={busy} onClick={() => setLangsOpen(true)}>
                            {t("common.change")}
                          </button>
                        </div>
                      </div>
                    )}
                  </Group>
                  <Disclosure title={t("voice.other_options")} style={{ marginTop: 8 }}>
                    <Group>
                      <Row title={t("voice.title")} description={formatHardware(voice.hardware, voice.model)} icon="cpu" />
                      {(["standard", "light"] as const).map((tier) => {
                        const selected = voice.model === tier;
                        const description = [
                          tier === recommendedModel(voice.hardware) ? t("m31.wizard_voice_recommended") : "",
                          selected ? `~${t("size.gb", { n: downloadSize })}` : "",
                        ]
                          .filter(Boolean)
                          .join(" · ");
                        return (
                          <Row
                            key={tier}
                            title={t(tier === "light" ? "voice.model_light" : "voice.model_standard")}
                            description={description || undefined}
                            icon="waveform"
                          >
                            <Button
                              variant="secondary"
                              aria-pressed={selected}
                              disabled={busy || voice.state === "downloading"}
                              onClick={() => void selectModel(tier)}
                            >
                              {selected && <PhIcon name="check" size={14} />}
                              {tier === "light" ? t("voice.model_light_short") : t("voice.model_standard_short")}
                            </Button>
                          </Row>
                        );
                      })}
                    </Group>
                  </Disclosure>
                </>
              );
            })()}
          </div>
        )}

        {step === 3 && (
          <div className="wizard-body">
            <div style={{ display: "flex", alignItems: "center", gap: 16, marginBottom: 14 }}>
              <RingFace state="happy" variant="mini" size={72} />
              <PageHeader title={t("m31.wizard_done_title")} subtitle={doneHint} />
            </div>
            <Group>
              {phrases.map((phrase, idx) => (
                <Row key={idx} icon="chats-circle" title={phrase} />
              ))}
            </Group>
          </div>
        )}

        <div className="row wizard-actions">
          <Button onClick={() => setStep((s) => Math.max(0, s - 1))} disabled={step === 0 || busy}>
            {t("picker.back")}
          </Button>
          <span style={{ flex: 1 }} />
          {step === 2 ? (
            voice?.state === "downloading" || voice?.state === "ready" ? (
              <Button variant="primary" disabled={busy} onClick={() => setStep(3)}>
                {t("tips.next")}
              </Button>
            ) : (
              <button type="button" className="voice-text-btn" disabled={busy} onClick={() => setStep(3)}>
                {t("common.later")}
              </button>
            )
          ) : (
            <>
              {step < 3 && (
                <Button onClick={() => setStep(step + 1)} disabled={busy}>
                  {t("wizard.skip")}
                </Button>
              )}
              {step < 3 ? (
                <Button variant="primary" disabled={busy} onClick={() => setStep(step + 1)}>
                  {step === 0 ? t("wizard.welcome.cta") : t("tips.next")}
                </Button>
              ) : (
                <Button variant="primary" disabled={busy} onClick={finish}>
                  {t("wizard.done.cta")}
                </Button>
              )}
            </>
          )}
        </div>
      </div>
      {langsOpen && voice && (
        <Modal
          title={t("voice.speech_langs_title")}
          onClose={() => setLangsOpen(false)}
          footer={
            <Button variant="primary" onClick={() => setLangsOpen(false)}>
              {t("common.done")}
            </Button>
          }
        >
          <SpeechLanguages
            status={voice}
            commands={voiceMode(voice) === "commands"}
            disabled={busy || voice.state === "downloading"}
            onChange={(langs) => void selectSpeech(langs)}
          />
        </Modal>
      )}
      {trainOpen && <VoiceTrainModal onClose={() => setTrainOpen(false)} />}
    </div>
  );
}
