import { useEffect, useState } from "react";
import { isRtl, setLanguage, t, type Language } from "@aisana/shared";
import { RingFace, type RingState } from "@aisana/ui";
import { setupBridge, type SetupInfo } from "./bridge";

type Screen = "welcome" | "progress" | "done" | "error";

const SUPPORTED_LANGS = new Set<Language>([
  "en",
  "ru",
  "kk",
  "zh",
  "ja",
  "hi",
  "ar",
  "fr",
  "es",
  "pt",
  "de",
]);

function normalizeLanguage(raw: string): Language {
  const short = raw.trim().toLowerCase().split("-")[0] as Language;
  return SUPPORTED_LANGS.has(short) ? short : "en";
}

function useReducedMotion(): boolean {
  const [reduced, setReduced] = useState(() =>
    typeof window !== "undefined" && typeof window.matchMedia === "function"
      ? window.matchMedia("(prefers-reduced-motion: reduce)").matches
      : false,
  );
  useEffect(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return;
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    const onChange = () => setReduced(mq.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);
  return reduced;
}

function UpdateTitle({ version }: { version: string }) {
  const template = t("setup.welcome.update_title", { version: "{version}" });
  const idx = template.indexOf("{version}");
  if (idx === -1) return <>{template}</>;
  return (
    <>
      {template.slice(0, idx)}
      <em className="setup-version-serif">{version}</em>
      {template.slice(idx + "{version}".length)}
    </>
  );
}

export default function App() {
  const [info, setInfo] = useState<SetupInfo>({
    version: "0.82.0",
    mode: "install",
    lang: "en",
  });
  const [screen, setScreen] = useState<Screen>(setupBridge.initialScreen ?? "welcome");
  const [pct, setPct] = useState<number>(setupBridge.initialPct ?? 0);
  const [errorMsg, setErrorMsg] = useState<string>("");
  const [left, setLeft] = useState<number | null>(null);
  const [, setLangTick] = useState(0);
  const reducedMotion = useReducedMotion();

  useEffect(() => {
    let alive = true;
    setupBridge.setupInfo().then((loaded) => {
      if (!alive) return;
      const lang = normalizeLanguage(loaded.lang);
      setLanguage(lang);
      document.documentElement.lang = lang;
      document.documentElement.dir = isRtl(lang) ? "rtl" : "ltr";
      setInfo({ ...loaded, lang });
      setLangTick((n) => n + 1);
    });

    let unProgress: (() => void) | undefined;
    let unDone: (() => void) | undefined;
    setupBridge.onProgress((ev) => {
      if (!alive) return;
      setPct((prev) => Math.max(prev, Math.min(100, ev.pct)));
    }).then((fn) => {
      unProgress = fn;
    });
    setupBridge.onDone((ev) => {
      if (!alive) return;
      if (ev.ok) {
        setPct(100);
        setScreen("done");
      } else {
        setErrorMsg(ev.error?.trim() || "");
        setScreen("error");
      }
    }).then((fn) => {
      unDone = fn;
    });

    return () => {
      alive = false;
      unProgress?.();
      unDone?.();
    };
  }, []);

  // T60.F: the shell counts down and starts Aisana itself (also when this window is hidden); the page only shows it.
  useEffect(() => {
    let alive = true;
    let un: (() => void) | undefined;
    setupBridge.onCountdown((ev) => {
      if (alive) setLeft(ev.left);
    }).then((fn) => {
      un = fn;
    });
    return () => {
      alive = false;
      un?.();
    };
  }, []);

  const handleStart = () => {
    setPct(0);
    setErrorMsg("");
    setScreen("progress");
    setupBridge.setupStart().catch((err) => {
      setErrorMsg(err instanceof Error ? err.message : String(err));
      setScreen("error");
    });
  };

  const ringState: RingState =
    screen === "done" ? "happy" : screen === "error" ? "error" : "work";

  return (
    <main className="setup-window">
      <div className="setup-bleed" />
      <div className="setup-noise" />
      <div className="setup-halo" />
      <div className="setup-drag-layer" data-tauri-drag-region />

      <div className="setup-controls">
        <button
          type="button"
          className="setup-win-btn"
          aria-label={t("setup.minimize")}
          title={t("setup.minimize")}
          onClick={() => setupBridge.setupMinimize()}
        >
          <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
            <line x1="3.5" y1="8.5" x2="12.5" y2="8.5" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
          </svg>
        </button>
        <button
          type="button"
          className="setup-win-btn"
          aria-label={t("setup.close")}
          title={t("setup.close")}
          disabled={screen === "progress"}
          onClick={() => setupBridge.setupClose()}
        >
          <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
            <line x1="4" y1="4" x2="12" y2="12" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
            <line x1="12" y1="4" x2="4" y2="12" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
          </svg>
        </button>
      </div>

      <div className={`setup-moon-anchor${screen !== "welcome" ? " is-center" : ""}`} aria-hidden="true">
        <div className="setup-moon-glow" />
        <img className="setup-moon-img" src="aisana-moon-600.webp" alt="" />
      </div>

      {screen === "welcome" && (
        <section key="welcome" className="setup-screen">
          <div className="setup-brand">
            <img className="setup-brand-icon" src="aisana-logo-96.png" alt="" />
            <span className="setup-brand-name">{t("setup.brand")}</span>
            <span className="setup-brand-version">{info.version}</span>
          </div>

          <div className="setup-welcome-body">
            <h1 className="setup-welcome-title">
              {info.mode === "update" ? (
                <UpdateTitle version={info.version} />
              ) : (
                t("setup.welcome.install_title")
              )}
            </h1>
            <p className="setup-welcome-desc">
              {info.mode === "update"
                ? t("setup.welcome.update_desc")
                : t("setup.welcome.install_desc")}
            </p>
          </div>

          <div className="setup-actions">
            <button type="button" className="setup-primary-btn" onClick={handleStart}>
              {info.mode === "update"
                ? t("setup.welcome.update_btn")
                : t("setup.welcome.install_btn")}
            </button>
            <button type="button" className="setup-text-btn" onClick={() => setupBridge.setupClose()}>
              {t("setup.welcome.cancel")}
            </button>
          </div>
        </section>
      )}

      {screen !== "welcome" && (
        <section key={screen} className="setup-screen setup-center-screen">
          <div className="setup-ring-wrap">
            <RingFace
              variant="widget"
              size={220}
              ringDiameterPx={104}
              theme="dark"
              state={ringState}
              progress={screen === "progress" ? pct / 100 : undefined}
              staticFrame={reducedMotion}
              freezeAtSec={setupBridge.isMock && reducedMotion ? 1.2 : undefined}
            />
          </div>

          {screen === "progress" && (
            <div className="setup-status-text">
              <h1 className="setup-status-title">{t("setup.progress.title")}</h1>
              <p className="setup-status-subtitle">
                {t("setup.progress.subtitle", { version: info.version })}
              </p>
            </div>
          )}

          {screen === "done" && (
            <>
              <div className="setup-status-text">
                <h1 className="setup-status-title">{t("setup.done.title")}</h1>
                <p className="setup-status-subtitle">{t("setup.done.subtitle")}</p>
              </div>
              <div className="setup-actions">
                <button
                  type="button"
                  className="setup-primary-btn"
                  onClick={() => setupBridge.setupLaunch()}
                >
                  {t("setup.done.launch")}
                  {left !== null && left > 0 && <span className="setup-countdown"> · {left}</span>}
                </button>
              </div>
            </>
          )}

          {screen === "error" && (
            <>
              <div className="setup-status-text">
                <h1 className="setup-status-title">{t("setup.error.title")}</h1>
                <p className="setup-status-subtitle">
                  {errorMsg || t("setup.error.fallback")}
                </p>
              </div>
              <div className="setup-actions">
                <button type="button" className="setup-primary-btn" onClick={handleStart}>
                  {t("setup.error.retry")}
                </button>
                <button
                  type="button"
                  className="setup-text-btn"
                  onClick={() => setupBridge.setupOpenLog()}
                >
                  {t("setup.error.open_log")}
                </button>
              </div>
            </>
          )}
        </section>
      )}
    </main>
  );
}
