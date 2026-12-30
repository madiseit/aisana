import { useEffect, useState } from "react";
import { gbNumber, LANGUAGE_NAMES, sizeNumber, t, type IslandSettings, type Language, type VoiceMode, type VoiceSetArgs, type VoiceStatus, type VoiceTrainStatus, type WakeStatus } from "@aisana/shared";
import type { SavedGuide, VoiceModelTier, WorkMode } from "@aisana/ui";
import { call, onVoiceStatus } from "../ipc";
import Button from "../ui/Button";
import Banner from "../ui/Banner";
import Modal from "../ui/Modal";
import ChordField from "../editor/ChordField";
import { formatChord } from "../editor/addButton";
import VoiceCommands from "./VoiceCommands";
import VoiceHelp from "./VoiceHelp";
import SpeechLanguages, { speechDeleteText, speechLangsOf } from "./SpeechLanguages";
import UnheardBlock from "./UnheardBlock";
import type { PhrasesInfo, UnheardPhrase, VoiceCommandChoice } from "./voicePhrasesIpc";
import { loadVoiceExtras, saveDuckMusic, saveIsland } from "./voiceExtras";
import DictationBlock from "./DictationBlock";
import MemoryBlock from "./MemoryBlock";
import GuidesBlock from "./GuidesBlock";
import ModesBlock from "./ModesBlock";
import VoiceCheckPanel from "./VoiceCheckPanel";
import WakeWordBlock from "./WakeWordBlock";
import ReplyVoiceBlock from "./ReplyVoiceBlock";
import VoiceTrainModal from "./VoiceTrainModal";
import { voiceErrorCopy, type VoiceCheckStep } from "./voiceM28Types";
import { Group, PageHeader, Row, SectionHeader } from "../ui/SettingsGroup";
import Disclosure from "../ui/Disclosure";
import Select from "../ui/Select";
import Switch from "../ui/Switch";
import Segmented from "../ui/Segmented";
import { downloadingText, enableLabel, useDownloadEta } from "./downloadEta";

const MODEL_9B_GB = 6.4;

const DEFAULT_STATUS: VoiceStatus = {
  state: "off",
  hardware: { ramGb: 16 },
  model: "standard",
  downloadGb: 3.2,
  hotkey: ["ctrl", "alt", "space"],
  keepLoaded: false,
  unloadAfterMin: 10,
  speak: false,
  speechPercent: 105, phoneButton: true,
  smart: { ready: false, leftBytes: 0 }, mics: [],
};

/** T54.1: the mode in force; an older agent without `mode` says it with `commandsOnly`. */
export function voiceMode(status: Pick<VoiceStatus, "mode" | "commandsOnly">): VoiceMode {
  return status.mode ?? (status.commandsOnly ? "commands" : "ai");
}

export function supports9bModel(hw: { vramGb?: number; ramGb: number }): boolean {
  return hw.ramGb >= 16 || (hw.vramGb ?? 0) >= 8;
}

export function formatHardware(
  hw: { gpu?: string; vramGb?: number; ramGb: number },
  model: VoiceModelTier,
  commandsOnly = false,
): string {
  const parts: string[] = [];
  if (hw.gpu) {
    if (hw.vramGb != null) parts.push(`${hw.gpu} (${t("size.gb", { n: sizeNumber(Math.round(hw.vramGb), 0) })})`);
    else parts.push(hw.gpu);
  }
  parts.push(`${t("size.gb", { n: sizeNumber(hw.ramGb, 1) })} RAM`);
  if (commandsOnly) {
    return t("voice.hw_summary_commands_only", { details: parts.join(", ") });
  }
  const modelName = t(
    model === "light"
      ? "voice.model_light_short"
      : model === "9b"
        ? "m27.model_9b_short"
        : "voice.model_standard_short",
  );
  return t("voice.hw_summary", { details: parts.join(", "), model: modelName });
}

/** T43.2: "Wait for a follow-up": off, or 2..10 seconds. */
export const FOLLOW_UP_CHOICES = [0, 2, 3, 4, 5, 6, 7, 8, 9, 10];

/** The quiet minutes shown in the list: the old "keep loaded" switch is the same as 0. */
export const unloadChoice = (s: Pick<VoiceStatus, "keepLoaded" | "unloadAfterMin">): number => (s.keepLoaded ? 0 : s.unloadAfterMin);

export function unloadOptions(current: number): { value: string; label: string }[] {
  const minutes = [1, 5, 10, 30, 60];
  if (current > 0 && !minutes.includes(current)) minutes.push(current);
  return [
    ...minutes.sort((a, b) => a - b).map((n) => ({ value: String(n), label: t("voice.unload_min", { n }) })),
    { value: "0", label: t("voice.keep_loaded") },
  ];
}

export interface VoiceSectionProps {
  initialStatus?: VoiceStatus;
  initialModelTier?: VoiceModelTier;
  initialNotices?: boolean;
  initialContext?: boolean;
  initialDuckMusic?: boolean;
  initialIslandRest?: "bar" | "lyrics";
  initialIslandBarHeight?: number;
  initialIslandBarPosition?: "left" | "center" | "right";
  initialCheckSteps?: VoiceCheckStep[];
  previewGuides?: SavedGuide[];
  previewModes?: WorkMode[];
  openAdvanced?: boolean;
  initialWakeWord?: WakeStatus;
  initialTrainStatus?: VoiceTrainStatus;
  initialTrainOpen?: boolean;
  initialUnheardPhrases?: UnheardPhrase[];
  initialTeachCommands?: VoiceCommandChoice[];
  initialPhrasesInfo?: PhrasesInfo;
}

/** Settings window: More → Voice (DATA_MODEL.md 12.7 + M27/M28 UI). */
export default function VoiceSection({
  initialStatus,
  initialModelTier,
  initialNotices = true,
  initialDuckMusic = true,
  initialIslandRest = "bar",
  initialIslandBarHeight = 10,
  initialIslandBarPosition = "center",
  initialCheckSteps,
  previewGuides,
  previewModes,
  openAdvanced,
  initialWakeWord,
  initialTrainStatus,
  initialTrainOpen = false,
  initialUnheardPhrases,
  initialTeachCommands,
  initialPhrasesInfo,
}: VoiceSectionProps = {}) {
  const [status, setStatus] = useState<VoiceStatus>(initialStatus ?? DEFAULT_STATUS);
  const [modelTier, setModelTier] = useState<VoiceModelTier>(initialModelTier ?? (initialStatus?.model ?? "standard"));
  const [noticesEnabled, setNoticesEnabled] = useState<boolean>(initialNotices);
  const [duckMusic, setDuckMusic] = useState<boolean>(initialDuckMusic);
  const [island, setIsland] = useState<IslandSettings>({ restingMode: initialIslandRest, barHeight: initialIslandBarHeight, barPosition: initialIslandBarPosition });
  const [confirm9bOpen, setConfirm9bOpen] = useState(false);
  const [deleteLang, setDeleteLang] = useState<string | null>(null);
  const [trainStatus, setTrainStatus] = useState<VoiceTrainStatus | null>(initialTrainStatus ?? null);
  const [trainOpen, setTrainOpen] = useState(initialTrainOpen);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const eta = useDownloadEta(status);
  // M56: where the languages of speech fix the model, the switches of the recognition change nothing.
  const speech = speechLangsOf(status);
  const fixedSpeech = speech.every((l) => l === "en" || l === "ru" || l === "kk");
  const noWhisper = speech.every((l) => l === "ru" || l === "kk");
  const sizeGb = sizeNumber(status.downloadGb || (status.model === "light" ? 1.8 : 3.2), 1);

  useEffect(() => {
    if (initialStatus) return;
    let active = true;
    call("voice_notices_get").then(
      (on) => active && setNoticesEnabled(on),
      (e) => active && setError(String(e)),
    );
    loadVoiceExtras(call).then(
      (extras) => {
        if (!active) return;
        setDuckMusic(extras.duckMusic);
        if (extras.island) setIsland(extras.island);
      },
      (e) => active && setError(String(e)),
    );
    call("voice_status").then(
      (s) => {
        if (!active) return;
        setStatus(s);
        setModelTier((cur) => (cur === "9b" ? cur : s.model));
      },
      () => {},
    );
    call("voice_train_status").then(
      (ts) => {
        if (active) setTrainStatus(ts);
      },
      (e) => {
        if (active) setError(String(e));
      },
    );

    let off: (() => void) | null = null;
    onVoiceStatus((s) => {
      if (active) setStatus(s);
    }).then(
      (unlisten) => {
        if (active) off = unlisten;
        else unlisten();
      },
      () => {},
    );

    return () => {
      active = false;
      off?.();
    };
  }, [initialStatus]);

  async function run(cmd: "voice_enable" | "voice_cancel" | "voice_remove" | "voice_redownload") {
    setBusy(true);
    setError(null);
    try {
      const next = await call(cmd);
      setStatus(next);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  /** T58.1: "Delete" of a downloaded language, after the confirmation. */
  async function deleteSpeech(lang: string) {
    setDeleteLang(null);
    setBusy(true);
    setError(null);
    try {
      setStatus(await call("voice_speech_delete", { lang }));
    } catch {
      setError(t("voice.speech_delete_failed"));
    } finally {
      setBusy(false);
    }
  }

  async function setConfig(args: VoiceSetArgs) {
    setError(null);
    try {
      const next = await call("voice_set", args);
      setStatus(next);
    } catch (e) {
      setError(String(e));
    }
  }

  /** A change is shown at once and put back when the PC refuses it. */
  function changeDuck(enabled: boolean) {
    const before = duckMusic;
    setError(null);
    setDuckMusic(enabled);
    saveDuckMusic(call, enabled).then(setDuckMusic, (e) => {
      setDuckMusic(before);
      setError(String(e));
    });
  }

  function changeIsland(change: Partial<IslandSettings>) {
    const before = island;
    setError(null);
    setIsland({ ...island, ...change });
    saveIsland(call, change).then(setIsland, (e) => {
      setIsland(before);
      setError(String(e));
    });
  }

  function changeNotices(enabled: boolean) {
    const before = noticesEnabled;
    setError(null);
    setNoticesEnabled(enabled);
    call("voice_notices_set", { enabled }).then(setNoticesEnabled, (e) => {
      setNoticesEnabled(before);
      setError(String(e));
    });
  }

  /** T29.P, T47.3: the light and the larger recognition model; chosen before the download too. */
  const sttChoices = !fixedSpeech && (
    <Group>
      {voiceMode(status) !== "commands" && (
        <Row
          id="section-voice-light-stt"
          title={t("voice.light_stt")}
          description={t(status.autoLightStt ? "voice.light_stt_cpu" : status.suggestLightStt ? "voice.light_stt_suggest" : "voice.light_stt_hint")}
        >
          <Switch checked={status.lightStt === true} onChange={(val) => void setConfig({ lightStt: val })} />
        </Row>
      )}
      <Row id="section-voice-accurate-stt" title={t("voice.accurate_stt")} description={t(voiceMode(status) === "commands" ? "voice.accurate_stt_commands" : status.accurateSttOk ? "voice.accurate_stt_hint" : "voice.accurate_stt_unavailable")}>
        <Switch checked={status.accurateStt === true} disabled={!status.accurateSttOk && status.accurateStt !== true} onChange={(val) => void setConfig({ accurateStt: val })} />
      </Row>
    </Group>
  );

  return (
    <div className="page-container">
      <PageHeader icon="microphone" title={t("more.voice")} />
      {error && <Banner kind="error">{error}</Banner>}
      {status.speechNotice && (() => {
        const [c1, c2] = speechLangsOf(status);
        const lang1 = c1 ? (LANGUAGE_NAMES[c1 as Language] ?? c1) : "";
        const lang2 = c2 ? (LANGUAGE_NAMES[c2 as Language] ?? c2) : "";
        return (
          <Banner kind="info">
            <span>{t("voice.speech_langs_notice", { lang1, lang2 })}</span>
            <Button onClick={() => void setConfig({ speechNoticeSeen: true })}>{t("tips.got_it")}</Button>
          </Banner>
        );
      })()}

      {/* T70.6b (item 10): when voice is off, show ONLY Recommended card + Other options. */}
      {status.state === "off" && (
        <>
          <Group>
            <div style={{ padding: "14px 0" }}>
              <strong>{t("voice.recommended_title")}</strong>
              <p style={{ margin: "6px 0" }}>{t("voice.try_phrase_example")}</p>
              <div style={{ marginTop: 12 }}>
                <Button variant="primary" disabled={busy} onClick={() => void run("voice_enable")}>
                  {enableLabel(status, sizeGb)}
                </Button>
                <p className="muted" style={{ fontSize: 12, marginTop: 8, marginBottom: 0 }}>
                  {t("voice.privacy")}
                </p>
              </div>
            </div>
          </Group>
          <Disclosure title={t("voice.other_options")} defaultOpen={openAdvanced} style={{ marginTop: 12 }}>
            <Group>
              <Row id="section-voice-mode" title={t("voice.mode")} description={voiceMode(status) === "commands" ? t("voice.mode_commands_desc") : undefined}>
                <Segmented
                  aria-label={t("voice.mode")}
                  value={voiceMode(status)}
                  options={[
                    { value: "ai", label: t("voice.mode_ai") },
                    { value: "commands", label: t("voice.mode_commands") },
                  ]}
                  onChange={(mode) => void setConfig({ mode })}
                />
              </Row>
              {voiceMode(status) === "commands" && !noWhisper && (
                <Row id="section-voice-lighter-stt" title={t("voice.lighter_stt")} description={t("voice.lighter_stt_desc")}>
                  <Switch checked={status.lighterStt === true} onChange={(val) => void setConfig({ lighterStt: val })} />
                </Row>
              )}
            </Group>
            <Group>
              <SpeechLanguages status={status} commands={voiceMode(status) === "commands"} disabled={busy} onChange={(speechLangs) => void setConfig({ speechLangs })} onDelete={setDeleteLang} />
              {status.speechUpdateBytes != null && (
                <div style={{ padding: "0 0 14px" }}>
                  <Button variant="primary" disabled={busy} onClick={() => void run("voice_enable")}>
                    {t("voice.speech_get", { size: gbNumber(status.speechUpdateBytes) })}
                  </Button>
                </div>
              )}
            </Group>
            {sttChoices}
            <Group>
              <div style={{ padding: "12px 0" }}>
                <p style={{ margin: "0 0 6px" }}>{t("voice.desc")}</p>
                <p className="muted" style={{ margin: 0 }}>{formatHardware(status.hardware, status.model, status.commandsOnly === true)}</p>
              </div>
            </Group>
          </Disclosure>
        </>
      )}

      {status.state === "downloading" && (
        <Group>
          <div style={{ padding: "14px 0" }}>
            <p>
              {downloadingText(status.progress, sizeGb)}
              {eta && ` · ${eta}`}
            </p>
            <div className="progress-bar">
              <div
                className="progress-fill"
                style={{
                  width: `${
                    status.progress && status.progress.total > 0
                      ? Math.min(100, Math.round((status.progress.done / status.progress.total) * 100))
                      : 0
                  }%`,
                }}
              />
            </div>
            <div style={{ marginTop: 12 }}>
              <Button disabled={busy} onClick={() => void run("voice_cancel")}>
                {t("m37.pause_download")}
              </Button>
              <p className="muted" style={{ fontSize: 12, marginTop: 8, marginBottom: 0 }}>
                {t("m37.download_kept")}
              </p>
            </div>
          </div>
        </Group>
      )}

      {status.state === "loading" && (
        <Group>
          <div style={{ padding: "14px 0" }}>
            <p className="muted">{t("voice.loading")}</p>
          </div>
        </Group>
      )}

      {status.state === "error" && (() => {
        const found = status.reason ? voiceErrorCopy(status.reason, status.exitCode) : null;
        // The light model is on already: there is nothing to switch to, only another try.
        const copy = found && found.action === "switch_light" && status.model === "light"
          ? { ...found, action: "retry" as const, buttonLabel: t("m28.err_btn_retry") }
          : found;
        return (
          <Group>
            <div style={{ padding: "14px 0" }}>
              <Banner kind="error">
                {copy ? (
                  <>
                    <strong>{copy.reason}</strong>
                    <div style={{ marginTop: 4 }}>{copy.hint}</div>
                  </>
                ) : (
                  status.error ?? ""
                )}
              </Banner>
              <div style={{ marginTop: 12, display: "flex", gap: 8 }}>
                {copy ? (
                  <Button
                    variant="primary"
                    disabled={busy}
                    onClick={() => {
                      if (copy.action === "switch_light") {
                        setModelTier("light");
                        void setConfig({ model: "light" });
                      } else if (copy.action === "check_mic") {
                        document.getElementById("voice-check")?.scrollIntoView({ behavior: "smooth" });
                      } else if (copy.action === "redownload") {
                        void run("voice_redownload");
                      } else {
                        void run("voice_enable");
                      }
                    }}
                  >
                    {copy.buttonLabel}
                  </Button>
                ) : (
                  <Button variant="primary" disabled={busy} onClick={() => void run("voice_enable")}>
                    {t("voice.turn_on", { size: sizeGb })}
                  </Button>
                )}
              </div>
            </div>
          </Group>
        );
      })()}

      {/* T28.1: the 4B model on a PC with little memory: offered, never switched by itself. */}
      {status.state !== "off" && status.suggestLight && status.state !== "downloading" && !(status.state === "error" && (status.reason === "vram" || status.reason === "ram")) && (
        <Group>
          <Row id="section-voice-light" title={t("voice.light_better")}>
            <Button
              disabled={busy}
              onClick={() => {
                setModelTier("light");
                void setConfig({ model: "light" });
              }}
            >
              {t("m28.err_btn_switch_light")}
            </Button>
          </Row>
        </Group>
      )}

      {status.state !== "off" && status.state !== "downloading" && (
        <>
          {/* 1. How to call */}
          <SectionHeader id="voice-how-to-call" title={t("voice.sec_how_to_call")} />
          <WakeWordBlock initialStatus={initialWakeWord} hideHeader />
          <Group>
            <Row
              id="section-voice-hotkey"
              className="row-hotkey"
              title={t("voice.hotkey")}
              description={
                status.commandsOnly ? (
                  <>
                    <span>{t("voice.ready", { hotkey: formatChord(status.hotkey) })}</span>
                    <span style={{ display: "block", marginTop: 4 }}>
                      {formatHardware(status.hardware, status.model, true)}
                    </span>
                  </>
                ) : (
                  t("voice.ready", { hotkey: formatChord(status.hotkey) })
                )
              }
            >
              <ChordField compact keys={status.hotkey} onChange={(keys) => void setConfig({ hotkey: keys })} />
            </Row>

            <Row id="section-voice-hold" title={t("voice.hotkey_hold")} description={t("voice.hotkey_hold_desc", { hotkey: formatChord(status.hotkey) })}>
              <Switch checked={status.hotkeyHold === true} onChange={(val) => void setConfig({ hotkeyHold: val })} />
            </Row>

            <Row title={t("voice.phone_button")}>
              <Switch checked={status.phoneButton} onChange={(val) => void setConfig({ phoneButton: val })} />
            </Row>

            <Row id="section-voice-mic" title={t("voice.mic")}>
              <Select
                aria-label={t("voice.mic")}
                value={status.mic ?? ""}
                options={[
                  { value: "", label: t("voice.mic_default") },
                  ...status.mics.map((m) => ({ value: m, label: m })),
                ]}
                onChange={(mic) => void setConfig({ mic })}
              />
            </Row>

            <Row id="section-voice-sound" title={t("m43.sound_title")}>
              <Switch checked={status.startSound !== false} onChange={(val) => void setConfig({ startSound: val })} />
            </Row>

            <Row id="section-voice-namecheck" title={t("m43.namecheck_title")} description={t("m43.namecheck_desc")}>
              <Switch checked={status.nameCheck === true} onChange={(val) => void setConfig({ nameCheck: val })} />
            </Row>
          </Group>

          {/* 2. What I hear */}
          <SectionHeader id="voice-what-i-hear" title={t("voice.sec_what_i_hear")} />
          <Group>
            <Row id="section-voice-mode" title={t("voice.mode")} description={voiceMode(status) === "commands" ? t("voice.mode_commands_desc") : undefined}>
              <Segmented
                aria-label={t("voice.mode")}
                value={voiceMode(status)}
                options={[
                  { value: "ai", label: t("voice.mode_ai") },
                  { value: "commands", label: t("voice.mode_commands") },
                ]}
                onChange={(mode) => void setConfig({ mode })}
              />
            </Row>
            {voiceMode(status) === "commands" && !noWhisper && (
              <Row id="section-voice-lighter-stt" title={t("voice.lighter_stt")} description={t("voice.lighter_stt_desc")}>
                <Switch checked={status.lighterStt === true} onChange={(val) => void setConfig({ lighterStt: val })} />
              </Row>
            )}
          </Group>
          <Group>
            <SpeechLanguages status={status} commands={voiceMode(status) === "commands"} disabled={busy} onChange={(speechLangs) => void setConfig({ speechLangs })} onDelete={setDeleteLang} />
            {status.speechUpdateBytes != null && (
              <div style={{ padding: "0 0 14px" }}>
                <Button variant="primary" disabled={busy} onClick={() => void run("voice_enable")}>
                  {t("voice.speech_get", { size: gbNumber(status.speechUpdateBytes) })}
                </Button>
              </div>
            )}
          </Group>
          {sttChoices}
          <Group>
            <Row id="section-voice-unload" title={t("voice.unload_after")} description={t("voice.unload_after_hint")}>
              <Select
                aria-label={t("voice.unload_after")}
                value={String(unloadChoice(status))}
                options={unloadOptions(unloadChoice(status))}
                onChange={(val) => void setConfig({ unloadAfterMin: Number(val), keepLoaded: false })}
              />
            </Row>
            <Row id="section-voice-follow" title={t("m43.follow_title")} description={t("m43.follow_desc")}>
              <Select
                aria-label={t("m43.follow_title")}
                value={String(status.followUpSec ?? 4)}
                options={FOLLOW_UP_CHOICES.map((sec) => ({ value: String(sec), label: sec === 0 ? t("m43.follow_off") : t("m43.follow_sec", { sec }) }))}
                onChange={(val) => void setConfig({ followUpSec: Number(val) })}
              />
            </Row>
          </Group>
          {status.state === "ready" && (
            <Group>
              <Row
                id="section-voice-train"
                icon="waveform"
                title={t("train.title")}
                description={
                  <>
                    {t("train.desc")}
                    {trainStatus?.trained && trainStatus.at != null && (
                      <span style={{ display: "block", marginTop: 4 }}>
                        {t("train.status_done", { date: new Date(trainStatus.at).toLocaleDateString() })}
                        {trainStatus.keptRecordings > 0
                          ? ` · ${t("train.status_kept", { count: trainStatus.keptRecordings })}`
                          : ""}
                      </span>
                    )}
                  </>
                }
              >
                <Button id="btn-voice-train" disabled={busy} onClick={() => setTrainOpen(true)}>
                  {trainStatus?.trained ? t("train.repeat_btn") : t("train.start_btn")}
                </Button>
              </Row>
            </Group>
          )}
          {trainStatus?.retrainAsk && (
            <p className="muted" role="status">
              {t("train.old_name")}
            </p>
          )}
          <UnheardBlock
            keepPhrases={status.keepPhrases === true}
            busy={busy}
            onKeepPhrasesChange={(keepPhrases) => void setConfig({ keepPhrases })}
            initialPhrases={initialUnheardPhrases}
            initialCommands={initialTeachCommands}
            initialPhrasesInfo={initialPhrasesInfo}
            hideHeader
          />
          <VoiceCheckPanel initialSteps={initialCheckSteps} />
          <DictationBlock noAi={voiceMode(status) === "commands"} />

          {/* 3. How I reply */}
          <SectionHeader id="voice-how-i-reply" title={t("voice.sec_how_i_reply")} />
          <ReplyVoiceBlock percent={status.speechPercent} speak={status.speak} onChange={(speechPercent) => void setConfig({ speechPercent })} hideHeader />
          <Group>
            <Row id="section-voice-speak" title={t("m29.voice_speak")} description={t("m29.voice_speak_hint")}>
              <Switch checked={status.speak} onChange={(val) => void setConfig({ speak: val })} />
            </Row>
            <Row id="section-voice-duck" title={t("m29.voice_duck")} description={t("m29.voice_duck_hint")}>
              <Switch checked={duckMusic} onChange={changeDuck} />
            </Row>
            <Row title={t("m27.notices_title")} description={t("m27.notices_desc")}>
              <Switch checked={noticesEnabled} onChange={changeNotices} />
            </Row>
          </Group>
          <Group>
            <Row id="section-island-rest" title={t("m29.island_rest")}>
              <Select
                aria-label={t("m29.island_rest")}
                value={island.restingMode}
                options={[
                  { value: "bar", label: t("m29.island_rest_bar") },
                  { value: "lyrics", label: t("m29.island_rest_lyrics") },
                ]}
                onChange={(val) => {
                  changeIsland({ restingMode: val as IslandSettings["restingMode"] });
                }}
              />
            </Row>

            {island.restingMode === "bar" ? (
              <div className="settings-row island-bar-fields-row">
                <div id="section-island-bar-height" className="island-bar-field">
                  <span className="settings-row-title">{t("m29.island_bar_height")}</span>
                  <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                    <input
                      type="range"
                      aria-label={t("m29.island_bar_height")}
                      min={6}
                      max={16}
                      step={1}
                      value={island.barHeight}
                      onChange={(e) => {
                        changeIsland({ barHeight: Number(e.target.value) });
                      }}
                    />
                    <span style={{ fontSize: "var(--font-sm)", minWidth: 42, textAlign: "right", color: "var(--text-muted)", fontVariantNumeric: "tabular-nums" }}>
                      {island.barHeight} px
                    </span>
                  </div>
                </div>
                <div id="section-island-bar-pos" className="island-bar-field">
                  <span className="settings-row-title">{t("m29.island_bar_pos")}</span>
                  <Select
                    aria-label={t("m29.island_bar_pos")}
                    value={island.barPosition}
                    options={[
                      { value: "left", label: t("m29.island_pos_left") },
                      { value: "center", label: t("m29.island_pos_center") },
                      { value: "right", label: t("m29.island_pos_right") },
                    ]}
                    onChange={(val) => {
                      changeIsland({ barPosition: val as IslandSettings["barPosition"] });
                    }}
                  />
                </div>
              </div>
            ) : (
              <Row id="section-island-bar-pos" title={t("m29.island_bar_pos")}>
                <Select
                  aria-label={t("m29.island_bar_pos")}
                  value={island.barPosition}
                  options={[
                    { value: "left", label: t("m29.island_pos_left") },
                    { value: "center", label: t("m29.island_pos_center") },
                    { value: "right", label: t("m29.island_pos_right") },
                  ]}
                  onChange={(val) => {
                    changeIsland({ barPosition: val as IslandSettings["barPosition"] });
                  }}
                />
              </Row>
            )}
          </Group>

          <Disclosure title={t("voice.advanced")} defaultOpen={openAdvanced} style={{ marginTop: 16 }}>
            <Group>
              {!status.commandsOnly && !status.weakPc && (
                <Row
                  title={t("voice.model")}
                  description={
                    supports9bModel(status.hardware)
                      ? t("voice.models_info", {
                          llm: modelTier === "light" ? "Qwen3.5 2B" : modelTier === "9b" ? "Qwen3.5 9B" : "Qwen3.5 4B",
                        })
                      : t("m27.model_9b_req")
                  }
                >
                  <Select
                    aria-label={t("voice.model")}
                    value={modelTier}
                    options={[
                      { value: "standard", label: t("voice.model_standard") },
                      { value: "light", label: t("voice.model_light") },
                      ...(supports9bModel(status.hardware) ? [{ value: "9b", label: t("m27.model_9b") }] : []),
                    ]}
                    onChange={(val) => {
                      const tier = val as VoiceModelTier;
                      if (tier === "9b") {
                        setConfirm9bOpen(true);
                        return;
                      }
                      setModelTier(tier);
                      void setConfig({ model: tier });
                    }}
                  />
                </Row>
              )}
              <Row title={t("voice.remove")}>
                <Button variant="danger" disabled={busy} onClick={() => void run("voice_remove")}>
                  {t("voice.remove")}
                </Button>
              </Row>
            </Group>
          </Disclosure>

          <div className="voice-tri-grid">
            <MemoryBlock />
            <GuidesBlock initialGuides={previewGuides} />
            <ModesBlock initialModes={previewModes} />
          </div>
          <div id="voice-help" style={{ marginTop: 24 }}>
            <VoiceCommands />
            <VoiceHelp />
          </div>
        </>
      )}

      {deleteLang !== null && (
        <Modal
          title={t("voice.speech_delete")}
          onClose={() => setDeleteLang(null)}
          footer={
            <>
              <Button onClick={() => setDeleteLang(null)}>{t("common.cancel")}</Button>
              <Button variant="danger" disabled={busy} onClick={() => void deleteSpeech(deleteLang)}>
                {t("common.delete")}
              </Button>
            </>
          }
        >
          <p>{speechDeleteText(deleteLang, status.speechFiles?.[deleteLang] ?? 0)}</p>
        </Modal>
      )}

      {confirm9bOpen && (
        <Modal
          title={t("m27.model_9b_confirm_title")}
          onClose={() => setConfirm9bOpen(false)}
          footer={
            <>
              <Button onClick={() => setConfirm9bOpen(false)}>{t("common.cancel")}</Button>
              <Button
                variant="primary"
                onClick={() => {
                  setModelTier("9b");
                  setConfirm9bOpen(false);
                  call("voice_set_model_tier", { model: "9b" }).then(setModelTier, (e) => {
                    setModelTier(status.model);
                    setError(String(e));
                  });
                }}
              >
                {t("m27.model_9b_confirm_ok", { size: sizeNumber(MODEL_9B_GB, 1) })}
              </Button>
            </>
          }
        >
          <p>{t("m27.model_9b_confirm_body", { size: sizeNumber(MODEL_9B_GB, 1) })}</p>
        </Modal>
      )}

      {trainOpen && (
        <VoiceTrainModal
          onClose={() => setTrainOpen(false)}
          onFinished={() => {
            call("voice_train_status").then(setTrainStatus, (e) => setError(String(e)));
          }}
        />
      )}
    </div>
  );
}
