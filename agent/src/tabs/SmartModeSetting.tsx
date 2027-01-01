import { useEffect, useRef, useState } from "react";
import { type SmartMode } from "@aisana/shared";
import { SmartConsentModal, SmartModeRow } from "@aisana/ui";
import { call, listen } from "../ipc";
import { WINDOW_THEME_EVENT } from "../windowTheme";

/** The colour scheme of the window, which the settings of the theme decide. */
const scheme = (): "light" | "dark" => (document.documentElement.style.colorScheme === "light" ? "light" : "dark");

/**
 * T80.5: "Assistant" → the row "Smart mode" and the consent asked before it is first switched on. What is sent and to whom
 * is decided by the PC; the window only says yes or no.
 */
export default function SmartModeSetting() {
  const [mode, setMode] = useState<SmartMode | null>(null);
  // The provider to switch on after the consent; `null`: nothing is asked.
  const [asking, setAsking] = useState<SmartMode["use"] | null>(null);
  const [theme, setTheme] = useState(scheme);
  const dialog = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let live = true;
    let off: (() => void) | undefined;
    call("smart_get").then((m) => live && setMode(m), () => {});
    void listen<SmartMode>("aisana://smart", (e) => live && setMode(e.payload)).then((fn) => {
      if (live) off = fn;
      else fn();
    }, () => {});
    const themed = () => setTheme(scheme());
    window.addEventListener(WINDOW_THEME_EVENT, themed);
    return () => {
      live = false;
      off?.();
      window.removeEventListener(WINDOW_THEME_EVENT, themed);
    };
  }, []);

  useEffect(() => {
    if (asking) dialog.current?.querySelector<HTMLElement>("button")?.focus();
  }, [asking]);

  if (!mode) return null;

  const take = (next: Promise<SmartMode>) => next.then(setMode, () => {});
  const ready = (m: SmartMode): SmartMode["use"] => (m.chatgpt === "ready" ? "chatgpt" : m.claude === "ready" ? "claude" : "off");
  const switchOn = (use: SmartMode["use"]) => {
    if (!mode.consent) setAsking(use);
    else if (use !== "off") void take(call("smart_set", { use }));
  };

  return (
    <>
      <SmartModeRow
        use={mode.use}
        chatgpt={mode.chatgpt}
        claude={mode.claude}
        modelName={mode.use === "off" ? undefined : mode.model}
        theme={theme}
        onToggle={(on) => (on ? switchOn(ready(mode)) : void take(call("smart_set", { use: "off" })))}
        onSelectProvider={switchOn}
        onSignIn={() => void take(call("smart_sign_in"))}
        onSignInCancel={() => void take(call("smart_sign_in_cancel"))}
        onSignOut={() => void take(call("smart_sign_out"))}
      />
      {asking && (
        <div ref={dialog} style={{ position: "fixed", inset: 0, zIndex: 50, display: "flex", alignItems: "center", justifyContent: "center", padding: 24, background: "rgba(0, 0, 0, 0.45)" }}>
          <SmartConsentModal
            theme={theme}
            onCancel={() => setAsking(null)}
            onEnable={() => {
              setAsking(null);
              void call("smart_consent", { yes: true }).then((m) => {
                setMode(m);
                const use = asking === "off" ? ready(m) : asking;
                if (use !== "off") void take(call("smart_set", { use }));
              }, () => {});
            }}
          />
        </div>
      )}
    </>
  );
}
