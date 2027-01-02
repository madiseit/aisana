import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { gbNumber, gbText, LANGUAGE_NAMES, sizeNumber, t, type IslandSettings, type Language, type VoiceMode, type VoiceSetArgs, type VoiceStatus, type VoiceTrainStatus, type WakeStatus } from "@aisana/shared";
import type { SavedGuide, VoiceModelTier, WorkMode } from "@aisana/ui";
import { call, listen, onVoiceStatus } from "../ipc";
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
import WakeWordBlock, { wakeStateText } from "./WakeWordBlock";
import ReplyVoiceBlock, { previewId, type ReplyVoiceState } from "./ReplyVoiceBlock";
import VoiceTrainModal from "./VoiceTrainModal";
import { voiceErrorCopy, type VoiceCheckStep } from "./voiceM28Types";
import { Group, PageHeader, Row, SectionHeader } from "../ui/SettingsGroup";
import Disclosure from "../ui/Disclosure";
import Select from "../ui/Select";
import Switch from "../ui/Switch";
import Segmented from "../ui/Segmented";
import { downloadingText, enableLabel, useDownloadEta } from "./downloadEta";
import {
  invokeSmartDownload,
  invokeSmartPause,
  isNoSpace,
  resolveSmartState,
  smartBytesLabel,
  smartProgressText,
} from "./voiceSmart";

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
/** `voice_set` refused "Smart" because its model is not here yet (PROTOCOL 11). */
export function needsSmartDownload(error: unknown): boolean {
  return String(error).includes("not_downloaded");
}

/** The status says that another program holds the chord of the voice (`VoiceStatus.error` carries it). */
export function hotkeyTaken(status: Pick<VoiceStatus, "error">): boolean {
  return /\bhotkey\b.*used by another program/i.test(status.error ?? "");
}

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
  initialSmartPaused?: boolean;
  initialNeedsSmart?: boolean;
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
  /** Preview/test helper: open all 7 collapsed sections (never used in normal view). */
  openAllSections?: boolean;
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
  initialSmartPaused = false,
  initialNeedsSmart = false,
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
  openAllSections = false,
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
  const [langsOpen, setLangsOpen] = useState(false);
  const [checkOpen, setCheckOpen] = useState(false);
  const [hotkeyOpen, setHotkeyOpen] = useState(false);
  const [sttOpen, setSttOpen] = useState(Boolean(openAdvanced || openAllSections));
  const [wakeStatus, setWakeStatus] = useState<WakeStatus | null>(initialWakeWord ?? null);
  const [replyVoice, setReplyVoice] = useState<ReplyVoiceState | null>(null);
  const [smartBusy, setSmartBusy] = useState(false);
  const [smartError, setSmartError] = useState<string | null>(null);
  const [smartPaused, setSmartPaused] = useState(initialSmartPaused);
  /** T78.17: "Smart" was chosen before its download: said beside the choice, never as an error. */
  const [needsSmart, setNeedsSmart] = useState(initialNeedsSmart);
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
    call("wake_get").then(
      (w) => {
        if (active) setWakeStatus(w);
      },
      (e) => {
        if (active) setError(String(e));
      },
    );
    invoke<ReplyVoiceState>("reply_voice_get").then(
      (rv) => {
        if (active && rv) setReplyVoice(rv);
      },
      () => {},
    );

    let offWake: (() => void) | null = null;
    listen<WakeStatus>("wake-status", (e) => {
      if (active) setWakeStatus(e.payload);
    }).then(
      (unlisten) => {
        if (active) offWake = unlisten;
        else unlisten();
      },
      () => {},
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
      offWake?.();
    };
  }, [initialStatus]);

  // Also fetch wake_get / reply_voice_get for initialStatus preview ONLY if initialWakeWord omitted.
  useEffect(() => {
    if (!initialStatus) return;
    let active = true;
    if (!initialWakeWord) {
      call("wake_get").then((w) => { if (active) setWakeStatus(w); }, () => {});
    }
    invoke<ReplyVoiceState>("reply_voice_get").then((rv) => { if (active && rv) setReplyVoice(rv); }, () => {});
    return () => { active = false; };
  }, [initialStatus, initialWakeWord]);

  async function toggleWake(enabled: boolean) {
    setError(null);
    const sensitivity = wakeStatus?.sensitivity ?? "medium";
    try {
      const next = await call("wake_set", { enabled, sensitivity });
      setWakeStatus(next);
    } catch (e) {
      setError(String(e));
    }
  }

  async function handleSmartDownload() {
    setSmartBusy(true);
    setSmartError(null);
    setSmartPaused(false);
    setNeedsSmart(false);
    try {
      const next = await invokeSmartDownload();
      setStatus(next);
    } catch (e) {
      setSmartError(String(e));
    } finally {
      setSmartBusy(false);
    }
  }

  async function handleSmartPause() {
    setSmartBusy(true);
    setSmartError(null);
    try {
      const next = await invokeSmartPause();
      setStatus(next);
      setSmartPaused(true);
    } catch (e) {
      setSmartError(String(e));
    } finally {
      setSmartBusy(false);
    }
  }

  function previewReplyVoice() {
    if (!replyVoice) return;
    const lang = speechLangsOf(status)[0] ?? "en";
    const id =
      replyVoice.engine === "aisana"
        ? replyVoice.englishVoice === "heart"
          ? "heart"
          : previewId(replyVoice.timbre, replyVoice.aisana, lang)
        : replyVoice.selectedByLang[lang] ?? replyVoice.voices.find((v) => v.lang === lang)?.id;
    if (!id) return;
    void invoke("reply_voice_preview", { id }).catch((e) => setError(String(e)));
  }

  function activeReplyVoiceName(): string {
    if (!replyVoice) return "Aisana";
    if (replyVoice.engine === "windows") return t("m68.windows");
    if (replyVoice.engine === "piper") {
      const lang = speechLangsOf(status)[0] ?? "en";
      const id = replyVoice.selectedByLang[lang];
      const entry = replyVoice.voices.find((v) => v.id === id);
      return entry?.name ?? t("m33.engine_piper");
    }
    return replyVoice.englishVoice === "heart" ? t("m68.heart") : "Aisana";
  }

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
    if (args.mode) setNeedsSmart(false);
    try {
      const next = await call("voice_set", args);
      setStatus(next);
    } catch (e) {
      if (needsSmartDownload(e)) setNeedsSmart(true);
      else setError(String(e));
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

      {/* T78.14b (DESIGN §14.19): when voice is off, show heading, example, 1 primary button, offline line, languages row, and Other options. */}
      {status.state === "off" && (() => {
        const chosenLangs = speechLangsOf(status)
          .map((c) => LANGUAGE_NAMES[c as Language] ?? c)
          .join(", ");
        return (
          <>
            <Group>
              <div className="voice-off-card">
                <h2 className="voice-off-title">{t("voice.enable_heading")}</h2>
                <p style={{ margin: "2px 0 8px" }}>{t("voice.try_after_download")}</p>
                <div>
                  <Button variant="primary" disabled={busy} onClick={() => void run("voice_enable")}>
                    {status.remainingBytes ? enableLabel(status, sizeGb) : t("voice.smart_download_btn", { size: t("size.gb", { n: sizeGb }) })}
                  </Button>
                </div>
                <p className="muted" style={{ fontSize: 13, margin: "4px 0 0" }}>
                  {t("wizard.voice_local")}
                </p>
                <div className="voice-off-langs">
                  <span>{t("voice.langs_inline", { langs: chosenLangs })}</span>
                  <button type="button" className="voice-text-btn" disabled={busy} onClick={() => setLangsOpen(true)}>
                    {t("common.change")}
                  </button>
                </div>
              </div>
            </Group>
            <Disclosure title={t("voice.other_options")} defaultOpen={openAdvanced} style={{ marginTop: 16 }}>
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
                {needsSmart && (
                  <Row title={t("voice.smart_first")}>
                    <Button disabled={smartBusy || busy} onClick={() => void handleSmartDownload()}>
                      {t("voice.download_plain")}
                    </Button>
                  </Row>
                )}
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
        );
      })()}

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

      {status.state !== "off" && status.state !== "downloading" && (() => {
        const currentMode = voiceMode(status);
        const smartUi = resolveSmartState(status, currentMode, smartError, smartPaused);
        const smartProg = status.smart?.progress;
        const smartPct =
          smartProg && smartProg.total > 0
            ? Math.min(100, Math.round((smartProg.done / smartProg.total) * 100))
            : 0;
        const wakeHint = wakeStatus ? wakeStateText(wakeStatus) : null;
        const chosenLangs = speechLangsOf(status)
          .map((c) => LANGUAGE_NAMES[c as Language] ?? c)
          .join(", ");

        const smartDescription =
          smartUi === "weak_none" || smartUi === "weak_ready_on" || smartUi === "weak_ready_off" ? (
            <>
              <div>{t("voice.smart_desc")}</div>
              <div style={{ marginTop: 2 }}>{t("voice.smart_weak")}</div>
            </>
          ) : smartUi === "error" ? (
            <>
              <div>{t("voice.smart_desc")}</div>
              <div style={{ marginTop: 2 }}>{t(isNoSpace(smartError ?? status.error) ? "voice.smart_error_space" : "voice.smart_error")}</div>
            </>
          ) : smartUi === "ready_off" ? (
            <>
              <div>{t("voice.smart_desc")}</div>
              <div style={{ marginTop: 2 }}>{t("voice.smart_desc_commands")}</div>
            </>
          ) : (
            t("voice.smart_desc")
          );

        const smartControl = (() => {
          switch (smartUi) {
            case "none":
              return (
                <Button variant="primary" disabled={smartBusy || busy} onClick={() => void handleSmartDownload()}>
                  {t("voice.smart_download_btn", { size: smartBytesLabel(status.smart?.leftBytes) })}
                </Button>
              );
            case "weak_none":
              return (
                <Button disabled={smartBusy || busy} onClick={() => void handleSmartDownload()}>
                  {t("voice.smart_download_btn", { size: smartBytesLabel(status.smart?.leftBytes) })}
                </Button>
              );
            case "downloading":
              return (
                <div className="voice-smart-progress">
                  <div className="voice-smart-progress-row">
                    <span className="voice-inline-note" style={{ fontVariantNumeric: "tabular-nums" }}>
                      {smartProgressText(smartProg?.done ?? 0, smartProg?.total ?? 1)}
                    </span>
                    <button type="button" className="voice-text-btn" disabled={smartBusy} onClick={() => void handleSmartPause()}>
                      {t("voice.smart_pause_btn")}
                    </button>
                  </div>
                  <div className="voice-smart-bar" role="progressbar" aria-valuenow={smartPct} aria-valuemin={0} aria-valuemax={100}>
                    <div className="voice-smart-bar-fill" style={{ width: `${smartPct}%` }} />
                  </div>
                </div>
              );
            case "paused":
              return (
                <Button disabled={smartBusy || busy} onClick={() => void handleSmartDownload()}>
                  {status.smart && status.smart.leftBytes === 0
                    ? t("voice.smart_resume_plain")
                    : t("voice.smart_resume_btn", { size: smartBytesLabel(status.smart?.leftBytes) })}
                </Button>
              );
            case "ready_on":
            case "weak_ready_on":
              return (
                <div className="voice-inline-controls">
                  <span className="voice-inline-note">{t("voice.smart_downloaded")}</span>
                  <Switch
                    checked={true}
                    onChange={(on) => void setConfig({ mode: on ? "ai" : "commands" })}
                  />
                </div>
              );
            case "ready_off":
            case "weak_ready_off":
              return (
                <div className="voice-inline-controls">
                  <span className="voice-inline-note">{t("voice.smart_downloaded")}</span>
                  <Switch
                    checked={false}
                    onChange={(on) => void setConfig({ mode: on ? "ai" : "commands" })}
                  />
                </div>
              );
            case "error":
              return (
                <Button disabled={smartBusy || busy} onClick={() => void handleSmartDownload()}>
                  {t("common.retry")}
                </Button>
              );
          }
        })();

        return (
          <>
            {/* DESIGN §14.19: Essentials — strictly 1 card, 6 rows, zero technical jargon. */}
            <SectionHeader id="voice-essentials" title={t("voice.main_title")} />
            <Group>
              {/* 1. Wake word */}
              <Row
                id="section-voice-wake-toggle"
                title={t("voice.wake_short_title")}
                description={wakeHint ? <span style={{ color: wakeStatus?.micSilent ? "var(--warn)" : undefined }}>{wakeHint}</span> : undefined}
              >
                <Switch
                  checked={wakeStatus?.enabled ?? false}
                  disabled={wakeStatus === null}
                  onChange={(on) => void toggleWake(on)}
                />
              </Row>

              {/* 2. Smart answers (7 states) */}
              <Row id="section-voice-smart" title={t("voice.smart_title")} description={smartDescription}>
                {smartControl}
              </Row>

              {/* 3. Speech languages. T80.19: under them, quietly, the better recognition of Russian. */}
              <Row
                id="section-voice-langs-main"
                title={t("voice.speak_langs_row")}
                description={
                  status.recognitionUpgradeProgress ? (
                    <>
                      {chosenLangs}
                      <br />
                      {downloadingText(status.recognitionUpgradeProgress, gbNumber(status.recognitionUpgradeBytes ?? 0))}
                      {eta && ` · ${eta}`}
                    </>
                  ) : status.recognitionUpgradeBytes ? (
                    <>
                      {chosenLangs}
                      <br />
                      {t("voice.recognition_offer")}
                    </>
                  ) : (
                    chosenLangs
                  )
                }
              >
                <div className="voice-inline-controls">
                  {status.speechUpdateBytes != null && (
                    <Button variant="primary" disabled={busy} onClick={() => void run("voice_enable")}>
                      {t("voice.smart_download_btn", { size: `${gbNumber(status.speechUpdateBytes)}` })}
                    </Button>
                  )}
                  {status.recognitionUpgradeProgress ? (
                    <Button disabled={busy} onClick={() => void run("voice_cancel")}>
                      {t("m37.pause_download")}
                    </Button>
                  ) : (
                    status.recognitionUpgradeBytes != null && (
                      <Button disabled={busy} onClick={() => void run("voice_enable")}>
                        {t("voice.smart_download_btn", { size: gbText(status.recognitionUpgradeBytes) })}
                      </Button>
                    )
                  )}
                  <button type="button" className="voice-text-btn" disabled={busy} onClick={() => setLangsOpen(true)}>
                    {t("common.change")}
                  </button>
                </div>
              </Row>

              {/* 4. Microphone */}
              <Row id="section-voice-mic" title={t("voice.mic")}>
                <div className="voice-inline-controls">
                  <Select
                    aria-label={t("voice.mic")}
                    value={status.mic ?? ""}
                    options={[
                      { value: "", label: t("voice.mic_default") },
                      ...status.mics.map((m) => ({ value: m, label: m })),
                    ]}
                    onChange={(mic) => void setConfig({ mic })}
                  />
                  <button
                    type="button"
                    className="voice-text-btn"
                    onClick={() => setCheckOpen(true)}
                  >
                    {t("voice.check_btn")}
                  </button>
                </div>
              </Row>

              {/* 5. Reply aloud */}
              <Row id="section-voice-speak" title={t("voice.reply_aloud_short")}>
                <div className="voice-inline-controls">
                  {status.speak && (
                    <>
                      <span className="voice-inline-note">{activeReplyVoiceName()}</span>
                      <button type="button" className="voice-text-btn" onClick={previewReplyVoice}>
                        {t("m33.preview")}
                      </button>
                    </>
                  )}
                  <Switch checked={status.speak} onChange={(val) => void setConfig({ speak: val })} />
                </div>
              </Row>

              {/* 6. Shortcut (opens editor modal via Change) */}
              <Row id="section-voice-hotkey" title={t("voice.hotkey_short")} description={hotkeyTaken(status) ? t("voice.hotkey_taken") : undefined}>
                <div className="voice-inline-controls">
                  <span className="voice-chord-value">{formatChord(status.hotkey).replace(/\+/g, " + ")}</span>
                  <button type="button" className="voice-text-btn" onClick={() => setHotkeyOpen(true)}>
                    {t("common.change")}
                  </button>
                </div>
              </Row>
            </Group>

            {/* DESIGN §14.19: 7 collapsed sections below — nothing removed. */}
            <div className="voice-disclosures">
              <Disclosure id="voice-sec-wake" title={t("voice.sec_wake")} subtitle={t("voice.sec_wake_sub")} defaultOpen={openAllSections}>
                <WakeWordBlock initialStatus={initialWakeWord} hideHeader hideToggle />
                <Group style={{ marginTop: 12 }}>
                  <Row id="section-voice-hold" title={t("voice.hotkey_hold")} description={t("voice.hotkey_hold_desc", { hotkey: formatChord(status.hotkey) })}>
                    <Switch checked={status.hotkeyHold === true} onChange={(val) => void setConfig({ hotkeyHold: val })} />
                  </Row>
                  <Row title={t("voice.phone_button")}>
                    <Switch checked={status.phoneButton} onChange={(val) => void setConfig({ phoneButton: val })} />
                  </Row>
                  <Row id="section-voice-sound" title={t("m43.sound_title")}>
                    <Switch checked={status.startSound !== false} onChange={(val) => void setConfig({ startSound: val })} />
                  </Row>
                  <Row id="section-voice-namecheck" title={t("m43.namecheck_title")} description={t("m43.namecheck_desc")}>
                    <Switch checked={status.nameCheck === true} onChange={(val) => void setConfig({ nameCheck: val })} />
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
              </Disclosure>

              <Disclosure id="voice-sec-stt" title={t("voice.sec_stt")} subtitle={t("voice.sec_stt_sub")} open={sttOpen} onOpenChange={setSttOpen}>
                {currentMode === "commands" && !noWhisper && (
                  <Group>
                    <Row id="section-voice-lighter-stt" title={t("voice.lighter_stt")} description={t("voice.lighter_stt_desc")}>
                      <Switch checked={status.lighterStt === true} onChange={(val) => void setConfig({ lighterStt: val })} />
                    </Row>
                  </Group>
                )}
                {sttChoices}
                {status.state === "ready" && (
                  <Group>
                    <Row
                      id="section-voice-train"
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
              </Disclosure>

              <Disclosure id="voice-sec-reply" title={t("voice.sec_reply_voice")} subtitle={t("voice.sec_reply_voice_sub")} defaultOpen={openAllSections}>
                <ReplyVoiceBlock percent={status.speechPercent} speak={status.speak} onChange={(speechPercent) => void setConfig({ speechPercent })} onState={setReplyVoice} hideHeader />
                <Group>
                  <Row id="section-voice-duck" title={t("m29.voice_duck")} description={t("m29.voice_duck_hint")}>
                    <Switch checked={duckMusic} onChange={changeDuck} />
                  </Row>
                  <Row title={t("m27.notices_title")} description={t("m27.notices_desc")}>
                    <Switch checked={noticesEnabled} onChange={changeNotices} />
                  </Row>
                </Group>
              </Disclosure>

              <Disclosure id="voice-sec-dictation" title={t("voice.sec_dictation")} subtitle={t("voice.sec_dictation_sub")} defaultOpen={openAllSections}>
                <DictationBlock noAi={currentMode === "commands"} />
              </Disclosure>

              <Disclosure id="voice-sec-island" title={t("voice.sec_island")} subtitle={t("voice.sec_island_sub")} defaultOpen={openAllSections}>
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
                  {island.restingMode === "bar" && (
                    <Row id="section-island-bar-height" title={t("m29.island_bar_height")}>
                      <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                        <input
                          type="range"
                          aria-label={t("m29.island_bar_height")}
                          min={6}
                          max={16}
                          step={1}
                          value={island.barHeight}
                          style={{ accentColor: "var(--accent)" }}
                          onChange={(e) => {
                            changeIsland({ barHeight: Number(e.target.value) });
                          }}
                        />
                        <span style={{ fontSize: "var(--font-sm)", minWidth: 42, textAlign: "right", color: "var(--text-muted)", fontVariantNumeric: "tabular-nums" }}>
                          {island.barHeight} px
                        </span>
                      </div>
                    </Row>
                  )}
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
                </Group>
              </Disclosure>

              <Disclosure id="voice-sec-memory" title={t("voice.sec_memory")} subtitle={t("voice.sec_memory_sub")} defaultOpen={openAllSections}>
                <div className="voice-tri-grid">
                  <MemoryBlock />
                  <GuidesBlock initialGuides={previewGuides} />
                  <ModesBlock initialModes={previewModes} />
                </div>
              </Disclosure>

              <Disclosure id="voice-sec-models" title={t("voice.sec_models")} subtitle={t("voice.sec_models_sub")} defaultOpen={openAdvanced || openAllSections}>
                <Group>
                  {/* T78.19: without the model there is no "Model" row, and what the PC has is still told. */}
                  {status.commandsOnly && (
                    <p className="muted" style={{ margin: 0, padding: "12px 0" }}>{formatHardware(status.hardware, status.model, true)}</p>
                  )}
                  {!status.commandsOnly && !status.weakPc && (
                    <Row
                      title={t("voice.model")}
                      description={
                        <>
                          <div>
                            {supports9bModel(status.hardware)
                              ? t("voice.models_info", {
                                  llm: modelTier === "light" ? "Qwen3.5 2B" : modelTier === "9b" ? "Qwen3.5 9B" : "Qwen3.5 4B",
                                })
                              : t("m27.model_9b_req")}
                          </div>
                          <div style={{ marginTop: 2 }}>
                            {formatHardware(status.hardware, status.model, false)}
                          </div>
                        </>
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
                  <Row id="section-voice-unload" title={t("voice.unload_after")} description={t("voice.unload_after_hint")}>
                    <Select
                      aria-label={t("voice.unload_after")}
                      value={String(unloadChoice(status))}
                      options={unloadOptions(unloadChoice(status))}
                      onChange={(val) => void setConfig({ unloadAfterMin: Number(val), keepLoaded: false })}
                    />
                  </Row>
                  <Row title={t("voice.remove")} description={`~${t("size.gb", { n: sizeGb })}`}>
                    <Button variant="danger" disabled={busy} onClick={() => void run("voice_remove")}>
                      {t("voice.remove_short")}
                    </Button>
                  </Row>
                </Group>
              </Disclosure>
            </div>

            <div className="voice-what-link">
              <Disclosure id="voice-help" title={t("voice.what_i_can_do")}>
                <VoiceCommands />
                <VoiceHelp />
              </Disclosure>
            </div>
          </>
        );
      })()}

      {checkOpen && (
        <Modal
          title={t("m28.check_title")}
          onClose={() => setCheckOpen(false)}
          footer={
            <Button variant="primary" onClick={() => setCheckOpen(false)}>
              {t("common.done")}
            </Button>
          }
        >
          <VoiceCheckPanel initialSteps={initialCheckSteps} />
        </Modal>
      )}
      {hotkeyOpen && (
        <Modal
          title={t("voice.hotkey_short")}
          onClose={() => setHotkeyOpen(false)}
          footer={
            <Button variant="primary" onClick={() => setHotkeyOpen(false)}>
              {t("common.done")}
            </Button>
          }
        >
          <div style={{ padding: "8px 0" }}>
            <ChordField compact keys={status.hotkey} onChange={(keys) => void setConfig({ hotkey: keys })} />
            {hotkeyTaken(status) && (
              <p className="muted" role="status" style={{ margin: "8px 0 0" }}>
                {t("voice.hotkey_taken")}
              </p>
            )}
          </div>
        </Modal>
      )}
      {langsOpen && (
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
            status={status}
            commands={voiceMode(status) === "commands"}
            disabled={busy}
            onChange={(speechLangs) => void setConfig({ speechLangs })}
            onDelete={setDeleteLang}
          />
        </Modal>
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
