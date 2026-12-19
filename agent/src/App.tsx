import { lazy, Suspense, useCallback, useEffect, useState } from "react";
import { t, type LanguageSetting, type WindowTheme } from "@aisana/shared";
import { useApplyLanguage } from "@aisana/ui";
import { applyAccent } from "./accent";
import { call, onNavigate } from "./ipc";
import { requestCatalogItem } from "./editor/pendingCatalog";
import { LANGUAGE_EVENT } from "./language";
import { useApplyWindowTheme, WINDOW_THEME_EVENT } from "./windowTheme";
import { useApplyWindowStyle, WINDOW_STYLE_EVENT } from "./windowStyle";
import ToastContainer from "./ui/Toast";
import UpdateBanner from "./tabs/UpdateBanner";
import { useUpdates } from "./updates";
import { showVoiceCommands } from "./tabs/showVoiceCommands";
import FirstRun, { wizardDone } from "./tabs/FirstRun";
import { isMoreSection, type MoreSection } from "./tabs/moreSections";
import Sidebar from "./ui/Sidebar";
import type { SearchTargetPage } from "./ui/searchRegistry";

// T31.5: the pages are loaded when shown, so the frame of the window (the menu) is on screen first.
const AppearanceTab = lazy(() => import("./tabs/AppearanceTab"));
const HomeTab = lazy(() => import("./tabs/HomeTab"));
const LayoutTab = lazy(() => import("./tabs/LayoutTab"));
const MoreTab = lazy(() => import("./tabs/MoreTab"));
const PhoneTab = lazy(() => import("./tabs/PhoneTab"));

type TabId = "home" | "deck" | "look" | "phone" | "more";

const TAB_IDS: TabId[] = ["home", "deck", "look", "phone", "more"];

const isTab = (s: string): s is TabId => (TAB_IDS as string[]).includes(s);

/**
 * Where a name goes: the tabs and sections of the sidebar menu, and the old names of the tray,
 * the editor and the first-run guide (`status`, `pairing` -> Phone; `appearance` -> Look; `layout`/`keys` -> Deck; `actions`, `integrations`, `settings`, `voice`, `reminders`, `about` -> More).
 */
export function resolveTarget(target: string): { tab: TabId; section?: MoreSection } | null {
  const name = target.split(":")[0] ?? "";
  if (isTab(name)) return { tab: name };
  switch (name) {
    case "keys":
    case "layout":
      return { tab: "deck" };
    case "status":
    case "pairing":
      return { tab: "phone" };
    case "appearance":
      return { tab: "look" };
    // T38.2: the list of what can be said, on the voice page.
    case "voice-commands":
      return { tab: "more", section: "voice" };
    default:
      return isMoreSection(name) ? { tab: "more", section: name } : null;
  }
}

function getActivePage(tab: TabId, section: MoreSection): SearchTargetPage {
  if (tab === "home") return "home";
  if (tab === "deck") return "deck";
  if (tab === "look") return "look";
  if (tab === "phone") return "phone";
  return section;
}

function TabBody({
  tab,
  section,
  updates,
  onNavigate,
  windowTheme,
}: {
  tab: TabId;
  section: MoreSection;
  updates: ReturnType<typeof useUpdates>;
  onNavigate: (target: string) => void;
  windowTheme: "light" | "dark";
}) {
  switch (tab) {
    case "home":
      return <HomeTab onNavigate={onNavigate} updates={updates} theme={windowTheme} />;
    case "deck":
      return <LayoutTab />;
    case "look":
      return <AppearanceTab />;
    case "phone":
      return <PhoneTab />;
    case "more":
      return <MoreTab section={section} updates={updates} onNavigate={onNavigate} />;
  }
}

export default function App() {
  const [tab, setTab] = useState<TabId>("home");
  const updates = useUpdates();
  const [section, setSection] = useState<MoreSection>("actions");
  const open = useCallback((target: string) => {
    const r = resolveTarget(target);
    if (!r) return;
    setTab(r.tab);
    if (r.section) setSection(r.section);
    requestCatalogItem(target);
    if (target === "voice-commands") showVoiceCommands();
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

  const handleSidebarNavigate = useCallback((target: { tab: TabId; section?: MoreSection }) => {
    setTab(target.tab);
    if (target.section) setSection(target.section);
  }, []);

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
        activePage={getActivePage(tab, section)}
        onNavigate={handleSidebarNavigate}
        updateAvailable={updates.status?.available != null}
        windowTheme={resolvedTheme}
      />
      <main className="content">
        <UpdateBanner status={updates.status} />
        <Suspense fallback={<p className="muted">{t("common.loading")}</p>}>
          <TabBody tab={tab} section={section} updates={updates} onNavigate={open} windowTheme={resolvedTheme} />
        </Suspense>
      </main>
      <ToastContainer />
      {firstRun && (
        <FirstRun
          key={wizardStep}
          startStep={wizardStep}
          onClose={() => {
            setFirstRun(false);
            refreshAccent();
          }}
        />
      )}
    </div>
  );
}
