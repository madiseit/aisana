import { useCallback, useMemo } from "react";
import { resolveFaceGlow, t, BACK_PAGE } from "@aisana/shared";
import { EMPTY_DATA, pressErrorTitle, type DeckCallbacks, type DeckData } from "@aisana/ui";
import { dismiss, openNotification, press, sendLyricsOffset, toggleListItem } from "../app/controller";
import { lastTouchWokeScreen, useNightActive } from "../display/idle";
import { hapticEvent } from "../platform/haptics";
import { getState, goBack, navigateManually, openPopup, pushToast, openPermHistory, reopenPerm, signalAttention, useAppState } from "../store/store";
import { confirmVoice, startVoice, stopVoice, useVoiceLevel, useVoiceRecording, useVoiceState } from "../voice/api";

const ERROR_TOAST_MS = 4000;
const NO_ICONS: Record<string, string> = {};

/** Everything `@aisana/ui` needs from the app: the data of the current state and the callbacks wired to the controller. */
export function useDeckProps(): { data: DeckData } & Required<DeckCallbacks> {
  const online = useAppState((s) => s.conn === "online");
  const vars = useAppState((s) => s.state?.vars);
  const sys = useAppState((s) => s.state?.sys);
  const statuses = useAppState((s) => s.state?.statuses);
  const notifications = useAppState((s) => s.state?.notifications);
  const media = useAppState((s) => s.state?.media);
  const lyrics = useAppState((s) => s.state?.lyrics);
  const weather = useAppState((s) => s.state?.weather);
  const obs = useAppState((s) => s.state?.obs);
  const ai = useAppState((s) => s.state?.ai);
  const twitch = useAppState((s) => s.state?.twitch);
  const youtube = useAppState((s) => s.state?.youtube);
  const battery = useAppState((s) => s.state?.battery);
  const mail = useAppState((s) => s.state?.mail);
  const calendar = useAppState((s) => s.state?.calendar);
  const reminders = useAppState((s) => s.state?.reminders);
  const lists = useAppState((s) => s.state?.lists);
  const icons = useAppState((s) => s.state?.icons);
  const face = useAppState((s) => s.state?.face);
  const voice = useVoiceState();
  const voiceRecording = useVoiceRecording();
  const voiceLevel = useVoiceLevel();
  const display = useAppState((s) => s.state?.layout.display ?? null);
  const nightActive = useNightActive(display);
  const allPages = useAppState((s) => s.state?.layout.pages);
  const focusApp = useAppState((s) => s.state?.focus?.app);
  // Only the pages that follow an app matter to the context widget; the list is stable until one of them changes.
  const appPages = useMemo(() => allPages?.filter((p) => p.apps !== undefined && p.apps.length > 0), [allPages]);
  const keyFace = display?.keyFace;
  const keyLabels = display?.keyLabels;
  const assistantEnabled = display?.assistant !== false;
  const faceGlow = resolveFaceGlow(display?.faceGlow, nightActive);
  const voiceReady = vars?.["voice.ready"] === true;

  const data: DeckData = useMemo(
    () => ({
      online,
      vars: vars ?? EMPTY_DATA.vars,
      sys: sys ?? null,
      statuses: statuses ?? EMPTY_DATA.statuses,
      notifications: notifications ?? EMPTY_DATA.notifications,
      media: media ?? null,
      lyrics: lyrics ?? null,
      weather: weather ?? null,
      obs: obs ?? null,
      ai: ai ?? null,
      twitch: twitch ?? null,
      youtube: youtube ?? null,
      battery: battery ?? null,
      mail: mail ?? null,
      calendar: calendar ?? null,
      reminders: reminders ?? null,
      lists: lists ?? null,
      icons: icons ?? NO_ICONS,
      face: face ?? null,
      voice,
      voiceReady,
      voiceRecording,
      voiceLevel,
      assistantEnabled,
      faceGlow,
      ...(appPages !== undefined ? { pages: appPages } : {}),
      ...(focusApp !== undefined ? { focusApp } : {}),
      ...(keyFace !== undefined ? { keyFace } : {}),
      ...(keyLabels !== undefined ? { keyLabels } : {}),
    }),
    [online, vars, sys, statuses, notifications, media, lyrics, weather, obs, ai, twitch, youtube, battery, mail, calendar, reminders, lists, icons, face, voice, voiceReady, voiceRecording, voiceLevel, assistantEnabled, faceGlow, appPages, focusApp, keyFace, keyLabels],
  );

  const onPressError = useCallback((e: { code: string; message?: string }) => {
    hapticEvent({ type: "press_result", ok: false });
    pushToast({ level: "error", title: pressErrorTitle(e), ms: ERROR_TOAST_MS });
  }, []);
  const onTimerDone = useCallback(() => {
    pushToast({ level: "warning", title: t("timer.done") });
    signalAttention("warning"); // a warning wakes the screen from dimming and the screensaver
  }, []);
  const onNavigate = useCallback((pageId: string) => {
    if (pageId === BACK_PAGE) {
      hapticEvent({ type: "page_change", manual: true });
      goBack();
      return;
    }
    const index = getState().state?.layout.pages.findIndex((p) => p.id === pageId) ?? -1;
    if (index >= 0) {
      hapticEvent({ type: "page_change", manual: true });
      navigateManually(index);
    }
  }, []);
  const onFeedback = useCallback((moment: "touch" | "confirm") => {
    hapticEvent(moment === "touch" ? { type: "touch", wokeScreen: lastTouchWokeScreen() } : { type: "confirm" });
  }, []);
  const onOpenPopup = useCallback((popupId: string, anchor: { x: number; y: number; width: number; height: number }) => {
    hapticEvent({ type: "popup_open" });
    openPopup(popupId, anchor);
  }, []);
  const onVoiceTap = useCallback(() => {
    if (voiceRecording) stopVoice();
    else if (voice?.state !== "listening") void startVoice("tap").catch(() => {});
  }, [voiceRecording, voice?.state]);

  return { data, onPress: press, onPressError, onNavigate, onDismiss: dismiss, onOpenNotification: openNotification, onOpenPopup, onFeedback, onTimerDone, onOpenPerm: reopenPerm, onOpenPermHistory: openPermHistory, onToggleListItem: toggleListItem, onLyricsOffset: sendLyricsOffset, onVoiceTap, onVoiceConfirm: confirmVoice };
}
