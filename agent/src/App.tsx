import { lazy, Suspense, useCallback, useEffect, useState } from "react";
import { t, type LanguageSetting, type WindowTheme } from "@aisana/shared";
import { useApplyLanguage } from "@aisana/ui";
import { applyAccent } from "./accent";
import { loadWallpapers } from "./wallpapers";
import { call, onNavigate } from "./ipc";
import { requestCatalogItem } from "./editor/pendingCatalog";
import { LANGUAGE_EVENT } from "./language";
import { useApplyWindowTheme, WINDOW_THEME_EVENT } from "./windowTheme";
import { useApplyWindowStyle, WINDOW_STYLE_EVENT } from "./windowStyle";
import ToastContainer from "./ui/Toast";
import UpdateBanner from "./tabs/UpdateBanner";
import FilesNotice from "./tabs/FilesNotice";
import Banner from "./ui/Banner";
import { FILES_READ_EVENT, busyLine, filesRead } from "./busyFiles";
import { useUpdates } from "./updates";
import { showVoiceCommands } from "./tabs/showVoiceCommands";
import FirstRun, { wizardDone } from "./tabs/FirstRun";
import { isMoreSection } from "./tabs/moreSections";
import Sidebar from "./ui/Sidebar";
import type { SearchTargetPage } from "./ui/searchRegistry";
import type { SmartSettingsData, SmartTaskCardData } from "./tabs/smartModeSample";

// T73.2 Stage A: smart mode preview is completely off in normal builds (compiled away by Vite).
const SMART_DEMO = import.meta.env.VITE_SMART_DEMO === "1";

// T31.5 / T71.3 (D-61) / T71.5 (D-62): 5 top-level sections — Talk, Assistant, Deck, Tasks, Settings.
const TalkTab = lazy(() => import("./tabs/TalkTab"));
const AssistantPage = lazy(() => import("./tabs/AssistantPage"));
const DeckHubTab = lazy(() => import("./tabs/DeckHubTab"));
const TasksTab = lazy(() => import("./tabs/TasksTab"));
const SettingsHubTab = lazy(() => import("./tabs/SettingsHubTab"));

export type TabId = "talk" | "assistant" | "deck" | "tasks" | "settings";
export type RouteTarget =
  | { tab: "talk"; modal?: "commands" | "screen_help" }
  | { tab: "assistant"; scrollTo?: "smart" }
  | { tab: "deck"; sub?: "buttons" | "actions" | "look" | "phone" }
  | { tab: "tasks"; filter?: "all" | "reminders" | "lists" | "notes" }
  | { tab: "settings"; sub?: "voice" | "links" | "general" | "about" };

/**
 * Maps both the 4 new sections and all legacy tab/section names (tray, notifications, help, editor)
 * so no link breaks (T71.3 / D-61).
 */
export function resolveTarget(target: string): RouteTarget | null {
  const [name = "", sub = ""] = target.split(":");
  switch (name) {
    case "talk":
    case "home":
      return { tab: "talk" };
    case "assistant":
      return sub === "smart" ? { tab: "assistant", scrollTo: "smart" } : { tab: "assistant" };
    case "commands":
    case "voice-commands":
      return { tab: "talk", modal: "commands" };
    case "screen_help":
      return { tab: "talk", modal: "screen_help" };
    case "deck":
    case "keys":
    case "layout":
      return { tab: "deck", sub: "buttons" };
    case "actions":
      return { tab: "deck", sub: "actions" };
    case "look":
    case "appearance":
      return { tab: "deck", sub: "look" };
    case "phone":
    case "status":
    case "pairing":
      return { tab: "deck", sub: "phone" };
    case "tasks":
      return { tab: "tasks", filter: "all" };
    case "notes":
      return { tab: "tasks", filter: "notes" };
    case "reminders":
      return { tab: "tasks", filter: "reminders" };
    case "voice":
      return { tab: "settings", sub: "voice" };
    case "integrations":
      return { tab: "settings", sub: "links" };
    case "settings":
    case "more":
      return { tab: "settings", sub: "general" };
    case "about":
      return { tab: "settings", sub: "about" };
    default:
      return isMoreSection(name) ? { tab: "settings", sub: "general" } : null;
  }
}

function getActivePage(tab: TabId): SearchTargetPage {
  switch (tab) {
    case "talk":
      return "home";
    case "assistant":
      return "assistant";
    case "deck":
      return "deck";
    case "tasks":
      return "reminders";
    case "settings":
      return "settings";
  }
}

function TabBody({
  route,
  updates,
  onNavigate,
  windowTheme,
  smart,
  smartCards,
}: {
  route: RouteTarget;
  updates: ReturnType<typeof useUpdates>;
  onNavigate: (target: string) => void;
  windowTheme: "light" | "dark";
  smart?: SmartSettingsData;
  smartCards?: SmartTaskCardData[];
}) {
  switch (route.tab) {
    case "talk":
      return <TalkTab onNavigate={onNavigate} theme={windowTheme} initialModal={route.modal ?? null} smartCards={smartCards} />;
    case "assistant":
      return <AssistantPage theme={windowTheme} smart={smart} scrollTo={route.scrollTo} />;
    case "deck":
      return <DeckHubTab initialSub={route.sub ?? "buttons"} />;
    case "tasks":
      return <TasksTab initialFilter={route.filter ?? "all"} />;
    case "settings":
      return <SettingsHubTab initialSub={route.sub ?? "general"} updates={updates} onNavigate={onNavigate} />;
  }
}

/** T77.8: the files the agent has not read yet; looked at every second while there are any. */
function useBusyFiles(): string[] {
  const [busy, setBusy] = useState<string[]>([]);
  useEffect(() => {
    let timer: number | undefined;
    let gone = false;
    let held: string[] = [];
    const look = () => {
      call("get_status").then(
        (status) => {
          if (gone) return;
          const now = status?.busyFiles ?? [];
          setBusy(now);
          if (filesRead(held, now)) window.dispatchEvent(new CustomEvent(FILES_READ_EVENT));
          held = now;
          if (now.length > 0) timer = window.setTimeout(look, 1000);
        },
        () => {},
      );
    };
    look();
    return () => {
      gone = true;
      window.clearTimeout(timer);
    };
  }, []);
  return busy;
}

export default function App() {
  const [route, setRoute] = useState<RouteTarget>({ tab: "talk" });
  const tab = route.tab;
  const updates = useUpdates();
  const [smartDemo, setSmartDemo] = useState<{
    smart?: SmartSettingsData;
    smartCards?: SmartTaskCardData[];
  }>({});
  useEffect(() => {
    if (!SMART_DEMO) return;
    const params = new URLSearchParams(window.location.search);
    const smartParam = params.get("smart");
    const cardsParam = params.get("smart_cards");
    if (!smartParam && !cardsParam) return;
    const langParam = params.get("lang") === "en" ? "en" : "ru";
    void import("./tabs/smartModeSample").then((m) => {
      setSmartDemo({
        ...(smartParam ? { smart: m.getSmartSettingsSample(smartParam) } : {}),
        ...(cardsParam ? { smartCards: m.getSmartTaskSamples(langParam) } : {}),
      });
    });
  }, []);
  const open = useCallback((target: string) => {
    const r = resolveTarget(target);
    if (!r) return;
    setRoute(r);
    requestCatalogItem(target);
    if (target === "voice-commands" || target === "commands") {
      window.setTimeout(() => window.dispatchEvent(new CustomEvent("aisana:open-commands")), 50);
      showVoiceCommands();
    } else if (target === "screen_help") {
      window.setTimeout(() => window.dispatchEvent(new CustomEvent("aisana:open-screen-help")), 50);
    }
  }, []);
  // A window that was created for a target finds it in its address (`?go=`).
  useEffect(() => {
    const go = new URLSearchParams(window.location.search).get("go");
    if (go) open(go);
  }, [open]);
  const [firstRun, setFirstRun] = useState(false);
  const [wizardStep, setWizardStep] = useState(0);

  // Other tabs ask for the guide (`Run setup again`, the empty page) or for another tab through window events.
  useEffect(() => {
    const run = (e: Event) => {
      setWizardStep((e as CustomEvent<{ step?: number }>).detail?.step ?? 0);
      setFirstRun(true);
    };
    const go = (e: Event) => {
      open((e as CustomEvent<{ tab?: string }>).detail?.tab ?? "");
    };
    window.addEventListener("aisana:run-setup", run);
    window.addEventListener("aisana:go", go);
    return () => {
      window.removeEventListener("aisana:run-setup", run);
      window.removeEventListener("aisana:go", go);
    };
  }, []);

  // The accent of the deck is also the accent of this window.
  // The language comes from the same layout (`display.language`; `auto` = the system language of this window).
  const [languageSetting, setLanguageSetting] = useState<LanguageSetting | undefined>(undefined);
  useApplyLanguage(languageSetting, navigator.language);
  useEffect(loadWallpapers, []);
  const [windowTheme, setWindowTheme] = useState<WindowTheme | undefined>(undefined);
  useApplyWindowTheme(windowTheme);
  const [windowStyle, setWindowStyle] = useState<import("@aisana/shared").WindowStyle | undefined>(undefined);
  useApplyWindowStyle(windowStyle);

  useEffect(() => {
    const changed = (e: Event) => setLanguageSetting((e as CustomEvent<{ language: LanguageSetting }>).detail.language);
    const themeChanged = (e: Event) => setWindowTheme((e as CustomEvent<{ theme: WindowTheme }>).detail.theme);
    const styleChanged = (e: Event) => setWindowStyle((e as CustomEvent<{ style: import("@aisana/shared").WindowStyle }>).detail.style);
    window.addEventListener(LANGUAGE_EVENT, changed);
    window.addEventListener(WINDOW_THEME_EVENT, themeChanged);
    window.addEventListener(WINDOW_STYLE_EVENT, styleChanged);
    return () => {
      window.removeEventListener(LANGUAGE_EVENT, changed);
      window.removeEventListener(WINDOW_THEME_EVENT, themeChanged);
      window.removeEventListener(WINDOW_STYLE_EVENT, styleChanged);
    };
  }, []);
  const refreshAccent = useCallback(() => {
    call("get_layout").then(
      (l) => {
        applyAccent(l.display.accent);
        setLanguageSetting(l.display.language);
        setWindowTheme(l.display.windowTheme);
        setWindowStyle(l.display.windowStyle ?? "moon");
      },
      () => {},
    );
  }, []);
  useEffect(refreshAccent, [tab, refreshAccent]);
  // T77.8: once the files are read, the accent and the language of the real deck apply.
  const busyFiles = useBusyFiles();
  useEffect(refreshAccent, [busyFiles.length, refreshAccent]);
  const busy = busyLine(tab, busyFiles);
  // T31.5: two animation frames after the first render the window is on screen; the agent logs the time since the click.
  useEffect(() => {
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        call("window_first_frame").catch((e) => console.warn("the first frame was not reported", e));
      }),
    );
  }, []);
  // A restored backup (T31.4) may bring another accent, language and window theme.
  useEffect(() => {
    window.addEventListener("aisana:restored", refreshAccent);
    return () => window.removeEventListener("aisana:restored", refreshAccent);
  }, [refreshAccent]);

  // The first-run guide: nothing paired, the layout untouched, and not dismissed before.
  useEffect(() => {
    if (wizardDone()) return;
    call("is_first_run").then((first) => setFirstRun(first), () => {});
  }, []);

  // The tray asks for a tab through `aisana://navigate`.
  useEffect(() => {
    let off: (() => void) | null = null;
    let disposed = false;
    onNavigate((target) => open(target)).then((unlisten) => {
      if (disposed) unlisten();
      else off = unlisten;
    });
    return () => {
      disposed = true;
      off?.();
    };
  }, []);

  const handleSidebarNavigate = useCallback((target: RouteTarget | { tab: TabId; section?: string }) => {
    if ("modal" in target && target.modal) {
      setRoute(target as RouteTarget);
      if (target.modal === "commands") {
        window.setTimeout(() => window.dispatchEvent(new CustomEvent("aisana:open-commands")), 50);
        showVoiceCommands();
      } else if (target.modal === "screen_help") {
        window.setTimeout(() => window.dispatchEvent(new CustomEvent("aisana:open-screen-help")), 50);
      }
      return;
    }
    if ("sub" in target || "filter" in target) {
      setRoute(target as RouteTarget);
      return;
    }
    open("section" in target && target.section ? target.section : target.tab);
  }, [open]);

  const resolvedTheme: "light" | "dark" =
    windowTheme === "light" || windowTheme === "dark"
      ? windowTheme
      : typeof window !== "undefined" && window.matchMedia?.("(prefers-color-scheme: light)").matches
        ? "light"
        : "dark";

  return (
    <div className="shell">
      <div className="shell-bleed" aria-hidden="true" />
      <div className="shell-noise" aria-hidden="true" />
      <Sidebar
        activePage={getActivePage(tab)}
        onNavigate={handleSidebarNavigate}
        updateAvailable={updates.status?.available != null}
        windowTheme={resolvedTheme}
      />
      <main className="content">
        <UpdateBanner status={updates.status} />
        <FilesNotice />
        {busy && <Banner kind="warning">{t(busy.line)}</Banner>}
        {!busy?.instead && (
          <Suspense fallback={<p className="muted">{t("common.loading")}</p>}>
            <TabBody
              route={route}
              updates={updates}
              onNavigate={open}
              windowTheme={resolvedTheme}
              smart={smartDemo.smart}
              smartCards={smartDemo.smartCards}
            />
          </Suspense>
        )}
      </main>
      <ToastContainer />
      {firstRun && (
        <FirstRun
          key={wizardStep}
          startStep={wizardStep}
          onClose={(target) => {
            setFirstRun(false);
            if (target === "talk") setRoute({ tab: "talk" });
            refreshAccent();
          }}
        />
      )}
    </div>
  );
}
