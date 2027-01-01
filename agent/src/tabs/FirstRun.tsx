import { useEffect, useState } from "react";
import { sizeNumber, t, type LanguageSetting, type LayoutFile, type VoiceStatus } from "@aisana/shared";
import { RingFace } from "@aisana/ui";
import { call, onVoiceStatus } from "../ipc";
import { saveLanguage } from "../language";
import { languageSelectOptions } from "./LanguageOptions";
import Banner from "../ui/Banner";
import Button from "../ui/Button";
import Disclosure from "../ui/Disclosure";
import PhIcon from "../ui/PhIcon";
import Select from "../ui/Select";
import { Group, PageHeader, Row } from "../ui/SettingsGroup";
import { formatHardware, voiceMode } from "./VoiceSection";
import SpeechLanguages from "./SpeechLanguages";
import { enableLabel } from "./downloadEta";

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
export const recommendedModel = (hw: VoiceStatus["hardware"]): "standard" | "light" =>
  (hw.vramGb ?? 0) >= 6 || hw.ramGb >= 16 ? "standard" : "light";

/**
 * T80.17: single-screen first-run guide.
 * Shows the ring, greeting, language picker, "Download voice · size", quiet "Later",
 * and collapsed "Other options" (recognition languages + model choice).
 * Both buttons go straight to Talk. `startStep` is kept for callers like MoreTab/LayoutTab.
 */
export default function FirstRun({
  onClose,
  startStep = 0,
  initialVoiceStatus,
}: {
  onClose: (target?: "talk") => void;
  startStep?: number;
  initialVoiceStatus?: VoiceStatus;
}) {
  // Single screen regardless of legacy startStep values (0..3).
  void startStep;

  const [layout, setLayout] = useState<LayoutFile | null>(null);
  // `null` until the PC answers: nothing about its hardware or the download is made up.
  const [voice, setVoice] = useState<VoiceStatus | null>(initialVoiceStatus ?? null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    call("get_layout").then(
      (l) => active && setLayout(l),
      (e) => active && setError(e instanceof Error ? e.message : String(e)),
    );
    if (!initialVoiceStatus) {
      call("voice_status").then(
        (s) => active && setVoice(s),
        (e) => active && setError(e instanceof Error ? e.message : String(e)),
      );
      let off: (() => void) | null = null;
      onVoiceStatus((s) => {
        if (active) setVoice(s);
      }).then(
        (unlisten) => {
          if (active) off = unlisten;
          else unlisten();
        },
        (e) => active && setError(e instanceof Error ? e.message : String(e)),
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
    onClose("talk");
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
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  async function selectSpeech(speechLangs: string[]) {
    setError(null);
    try {
      setVoice(await call("voice_set", { speechLangs }));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }

  async function startDownloadAndOpenTalk() {
    setBusy(true);
    setError(null);
    try {
      await call("voice_enable");
      finish();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setBusy(false);
    }
  }

  const downloadSize = voice ? sizeNumber(voice.downloadGb, 1) : "";
  const downloadLabel = !voice
    ? t("common.loading")
    : voice.remainingBytes
      ? enableLabel(voice, downloadSize)
      : t("wizard.download_voice_btn", { size: t("size.gb", { n: downloadSize }) });

  return (
    <div className="wizard" role="dialog" aria-label={t("wizard.welcome.title")}>
      <div className="wizard-card wizard-card-single">
        <div className="wizard-topbar wizard-topbar-single">
          <div className="wizard-lang">
            <Select
              aria-label={t("settings.language")}
              value={layout?.display.language ?? "auto"}
              options={languageSelectOptions()}
              onChange={(val) => chooseLanguage(val as LanguageSetting)}
            />
          </div>
        </div>

        {error && <Banner kind="error">{error}</Banner>}

        <div className="wizard-hero wizard-hero-single">
          <RingFace state="idle" variant="mini" size={160} />
          <PageHeader title={t("wizard.welcome.title")} subtitle={t("wizard.welcome.desc")} />

          <div className="wizard-primary-actions">
            <Button
              variant="primary"
              disabled={busy || !voice}
              onClick={() => void startDownloadAndOpenTalk()}
            >
              {downloadLabel}
            </Button>
            <button
              type="button"
              className="voice-text-btn"
              disabled={busy}
              onClick={finish}
            >
              {t("common.later")}
            </button>
          </div>

          <p className="muted wizard-offline-note">{t("voice.local_offline")}</p>
        </div>

        {voice && (
          <Disclosure title={t("voice.other_options")} className="wizard-other-options">
            <div className="wizard-options-body">
              <Group>
                <SpeechLanguages
                  status={voice}
                  commands={voiceMode(voice) === "commands"}
                  disabled={busy || voice.state === "downloading"}
                  onChange={(langs) => void selectSpeech(langs)}
                />
              </Group>
              <Group>
                <Row
                  title={t("voice.title")}
                  description={formatHardware(voice.hardware, voice.model)}
                  icon="cpu"
                />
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
            </div>
          </Disclosure>
        )}
      </div>
    </div>
  );
}
