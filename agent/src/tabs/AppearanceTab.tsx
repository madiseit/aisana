import { useEffect, useRef, useState } from "react";
import { resolveFaceGlow, t, tn, type DisplaySettings, type FaceGlow, type LayoutFile, type ValidationIssue, type WallpaperId, type WindowTheme } from "@aisana/shared";
import { RingFace } from "@aisana/ui";
import { call } from "../ipc";
import { ensureWallpaper, shownWallpaper, storedWallpaper, type ShownWallpaper } from "../wallpapers";
import { saveLayoutKeepingLanguage } from "../language";
import Banner from "../ui/Banner";
import Button from "../ui/Button";
import Field from "../ui/Field";
import Modal from "../ui/Modal";
import { applyScreenPreset, fracToPercent, minToSec, percentToFrac, presetLabel, screenPreset, secToMin, type ScreenPreset } from "../editor/screenPreset";
import OrientationSection from "./OrientationSection";
import ThemeCards from "./ThemeCards";
import { Group, PageHeader, Row, SectionHeader } from "../ui/SettingsGroup";
import Switch from "../ui/Switch";
import Segmented from "../ui/Segmented";
import PhIcon from "../ui/PhIcon";
import ColorPicker from "../ui/ColorPicker";
import RadioGroup from "../ui/RadioGroup";
import TimeField from "../ui/TimeField";
import { useAutosave } from "../ui/useAutosave";
import { applyWindowTheme } from "../windowTheme";

export const ACCENTS = ["#49C9F4", "#7c5cff", "#3b82f6", "#06b6d4", "#16a34a", "#eab308", "#f97316", "#ef4444", "#ec4899"];
const WALLPAPERS = ["interior", "morning", "water", "linen", "album"] as const;

/** Look of the deck: theme, accent, wallpaper, context pages and the display (dimming, screen saver). */
export default function AppearanceTab() {
  const [display, setDisplay] = useState<DisplaySettings | null>(null);
  const [saved, setSaved] = useState("");
  const [issues, setIssues] = useState<ValidationIssue[]>([]);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [lowres, setLowres] = useState(0);
  const [custom, setCustom] = useState(false);
  const [removePrompt, setRemovePrompt] = useState<number | null>(null);
  const [wallpaperNote, setWallpaperNote] = useState<string | null>(null);
  const wanted = useRef<ShownWallpaper | null>(null);

  useEffect(() => {
    call("count_lowres_icons").then(setLowres, () => {});
  }, []);

  useEffect(() => {
    call("get_layout").then(
      (l) => {
        setDisplay(l.display);
        setSaved(JSON.stringify(l.display));
      },
      (e) => setError(String(e)),
    );
  }, []);

  useAutosave({
    value: display,
    enabled: display !== null && saved !== "",
    debounceMs: 400,
    onSave: async (currentDisplay) => {
      if (!currentDisplay) return { ok: true };
      const fresh: LayoutFile = await call("get_layout");
      const result = await saveLayoutKeepingLanguage({ ...fresh, display: currentDisplay });
      if (result && result.ok) {
        setSaved(JSON.stringify(currentDisplay));
        setIssues([]);
        return { ok: true };
      }
      setIssues(result?.issues ?? []);
      return { ok: false, error: result?.issues?.[0]?.message };
    },
    onRollback: (savedDisplay) => {
      if (savedDisplay) setDisplay(savedDisplay);
    },
  });

  if (error) return <Banner kind="error">{error}</Banner>;
  if (!display) return <p>{t("common.loading")}</p>;

  // T74.1: chosen only once its picture is on the PC; without a network the current one stays.
  const chooseWallpaper = async (wallpaper: ShownWallpaper) => {
    wanted.current = wallpaper;
    setWallpaperNote(null);
    const ready = await ensureWallpaper(wallpaper, () => setWallpaperNote(t("look.wallpaper_loading")));
    // A later choice wins.
    if (wanted.current !== wallpaper) return;
    setWallpaperNote(ready ? null : t("look.wallpaper_offline"));
    if (ready) set({ wallpaper: storedWallpaper(wallpaper) });
  };

  const set = (patch: Partial<DisplaySettings>) => {
    // From the settings of now: a wallpaper is set after its download.
    setDisplay((now) => now && { ...now, ...patch });
    setMessage(null);
    setIssues([]);
  };
  const preset = screenPreset(display);
  const accent = display.accent ?? "#49C9F4";

  const screenPresets: ScreenPreset[] = ["off", "balanced", "maximum", "custom"];
  const assistantOn = display.assistant !== false;
  const faceGlowValue: FaceGlow = display.faceGlow === "soft" || display.faceGlow === "off" ? display.faceGlow : "bright";

  const onToggleAssistant = async (checked: boolean) => {
    if (checked) {
      set({ assistant: true });
      return;
    }
    try {
      const fresh: LayoutFile = await call("get_layout");
      const count = fresh.pages.reduce((sum, p) => sum + p.items.filter((i) => i.kind === "assistant").length, 0);
      if (count > 0) {
        setRemovePrompt(count);
        return;
      }
    } catch {
      // Fallback: proceed with toggling off if layout inspection fails.
    }
    set({ assistant: false });
  };

  const applyAssistantRemoval = async (removeWidgets: boolean) => {
    setRemovePrompt(null);
    if (!removeWidgets) {
      set({ assistant: false });
      return;
    }
    try {
      const fresh: LayoutFile = await call("get_layout");
      const nextDisplay: DisplaySettings = { ...display, assistant: false };
      const cleaned: LayoutFile = {
        ...fresh,
        display: nextDisplay,
        pages: fresh.pages.map((p) => ({
          ...p,
          items: p.items.filter((i) => i.kind !== "assistant"),
        })),
      };
      const result = await saveLayoutKeepingLanguage(cleaned);
      if (result && result.ok) {
        setDisplay(nextDisplay);
        setSaved(JSON.stringify(nextDisplay));
        setIssues([]);
      } else {
        setIssues(result?.issues ?? []);
      }
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div className="page-container">
      <PageHeader icon="palette" title={t("sidebar.item.look")} />

      <SectionHeader id="section-look-theme" title={t("look.theme")} />
      <Group>
        <div style={{ padding: "12px 0" }}>
          <ThemeCards value={display.theme ?? "amoled"} display={display} onPick={(theme) => set({ theme })} />
        </div>
      </Group>

      <Group>
        <Row id="look-pages" title={t("look.pages")}>
          <Switch checked={display.contextPages !== false} onChange={(checked) => set({ contextPages: checked })} />
        </Row>
      </Group>

      <SectionHeader title={t("orientation.title")} />
      <Group>
        <div className="look-group-rows">
          <OrientationSection
            orientation={display.orientation ?? "landscape"}
            onChanged={(layout) => {
              setDisplay(layout.display);
              setSaved(JSON.stringify(layout.display));
            }}
          />
        </div>
      </Group>

      <SectionHeader id="look-key-style" title={t("look.key_style")} />
      <Group>
        <div className="look-group-rows">
          <div className="look-choice-list" role="radiogroup" aria-label={t("look.key_style")}>
            {(["standard", "full"] as const).map((face) => {
              const isSelected = (display.keyFace ?? "standard") === face;
              const isFull = face === "full";
              return (
                <button
                  key={face}
                  type="button"
                  role="radio"
                  aria-checked={isSelected}
                  className={isSelected ? "look-choice-row selected" : "look-choice-row"}
                  onClick={() => set({ keyFace: face })}
                >
                  <span className={isFull ? "look-key-preview is-full" : "look-key-preview"} aria-hidden="true">
                    <PhIcon name="music-note" size={isFull ? 44 : 20} weight="regular" />
                    {display.keyLabels !== false && (
                      <span className="look-key-label">{t("look.sample_key")}</span>
                    )}
                  </span>
                  <span className="look-choice-copy">
                    <span className="look-choice-title">{face === "standard" ? t("look.standard") : t("menu_item.big_icon")}</span>
                    <span className="look-choice-hint">{face === "standard" ? t("look.standard_hint") : t("look.big_hint")}</span>
                  </span>
                  {isSelected && (
                    <span className="look-row-check" aria-hidden="true">
                      <PhIcon name="check-circle" size={18} weight="fill" color="var(--accent)" />
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        </div>
        <Row title={t("look.show_names")}>
          <Switch checked={display.keyLabels !== false} onChange={(checked) => set({ keyLabels: checked })} />
        </Row>
        {lowres > 0 && (
          <Row title={t("look.lowres")}>
            <Button
              onClick={() =>
                void call("refresh_program_icons").then(async (r) => {
                  setLowres(await call("count_lowres_icons"));
                  setMessage(r.updated > 0 ? tn("look.sharpened", r.updated) : t("look.nothing_to_sharpen"));
                })
              }
            >
              {t("look.sharpen")}
            </Button>
          </Row>
        )}
      </Group>

      {display.theme === "glass" && (
        <>
          <SectionHeader id="section-look-wallpaper" title={t("look.wallpaper")} subtitle={t("look.wallpaper_hint")} />
          <Group>
            <div style={{ padding: "12px 0" }}>
              <RadioGroup
                aria-label={t("look.wallpaper")}
                value={shownWallpaper(display.wallpaper)}
                options={WALLPAPERS.map((w) => ({ value: w, label: t(`wallpaper.${w}`) }))}
                onChange={(w) => void chooseWallpaper(w)}
              />
              {wallpaperNote && <p className="hint" role="status">{wallpaperNote}</p>}
            </div>
          </Group>
        </>
      )}

      <SectionHeader id="section-look-assistant" title={t("look.assistant_section")} />
      <Group>
        <Row title={t("look.assistant_title")} description={t("look.assistant_hint")}>
          <Switch checked={assistantOn} onChange={(checked) => void onToggleAssistant(checked)} />
        </Row>
        <Row
          id="section-look-face-glow"
          title={t("look.face_glow")}
          description={display.night.enabled ? t("look.face_glow_night_hint") : t("look.face_glow_hint")}
        >
          <div className="face-glow-control">
            <div className="face-glow-preview" aria-hidden="true">
              <RingFace
                state="idle"
                variant="mini"
                size={52}
                glow={resolveFaceGlow(faceGlowValue)}
                interactive={false}
              />
            </div>
            <Segmented
              aria-label={t("look.face_glow")}
              options={[
                { value: "bright", label: t("look.face_glow_bright") },
                { value: "soft", label: t("look.face_glow_soft") },
                { value: "off", label: t("look.face_glow_off") },
              ]}
              value={faceGlowValue}
              onChange={(val) => set({ faceGlow: val as FaceGlow })}
            />
          </div>
        </Row>
      </Group>

      <SectionHeader id="section-look-screen-saving" title={t("look.screen_saving")} />
      <Group>
        <div style={{ padding: "14px 0 8px" }}>
          <Segmented
            options={screenPresets.map((p) => ({ value: p, label: presetLabel(p) }))}
            value={custom ? "custom" : preset}
            onChange={(val) => {
              if (val === "custom") {
                setCustom(true);
              } else {
                setCustom(false);
                set(applyScreenPreset(display, val));
              }
            }}
          />
          <p className="muted" style={{ margin: "10px 0 0" }}>
            {preset === "balanced" && !custom && t("look.preset_balanced")}
            {preset === "maximum" && !custom && t("look.preset_maximum")}
            {preset === "off" && !custom && t("look.preset_off")}
            {(custom || preset === "custom") && t("look.preset_custom")}
          </p>
          {(custom || preset === "custom") && (
            <div className="grid-4" style={{ marginTop: 12 }}>
              <Field label={t("look.dim_after")} hint={t("look.zero_never")}>
                <input type="number" min={0} step={0.5} value={secToMin(display.dimAfterSec)} onChange={(e) => set({ dimAfterSec: minToSec(Number(e.target.value)) })} />
              </Field>
              <Field label={t("look.brightness")} hint={t("look.brightness_hint")}>
                <input type="number" min={5} max={100} value={fracToPercent(display.dimLevel)} onChange={(e) => set({ dimLevel: percentToFrac(Number(e.target.value)) })} />
              </Field>
              <Field label={t("look.saver_after")} hint={t("look.zero_never")}>
                <input type="number" min={0} step={0.5} value={secToMin(display.sleepAfterSec)} onChange={(e) => set({ sleepAfterSec: minToSec(Number(e.target.value)) })} />
              </Field>
            </div>
          )}
        </div>
        <Row title={t("look.pixel_shift")}>
          <Switch checked={display.pixelShift} onChange={(checked) => set({ pixelShift: checked })} />
        </Row>
        <Row id="section-look-night" title={t("look.night")}>
          <div className="row">
            <Switch checked={display.night.enabled} onChange={(checked) => set({ night: { ...display.night, enabled: checked } })} />
            <TimeField aria-label={t("look.night_from")} value={display.night.from} onChange={(from) => set({ night: { ...display.night, from } })} />
            <span>{t("look.night_to_word")}</span>
            <TimeField aria-label={t("look.night_to")} value={display.night.to} onChange={(to) => set({ night: { ...display.night, to } })} />
          </div>
        </Row>
      </Group>

      {issues.length > 0 && (
        <Banner kind="error">
          <ul>
            {issues.map((i, n) => (
              <li key={n}>{i.message}</li>
            ))}
          </ul>
        </Banner>
      )}
      {message && <Banner kind="success">{message}</Banner>}
      {removePrompt !== null && (
        <Modal
          title={t("look.assistant_off_modal_title")}
          onClose={() => setRemovePrompt(null)}
          footer={
            <>
              <Button onClick={() => void applyAssistantRemoval(false)}>{t("look.assistant_keep")}</Button>
              <Button variant="primary" onClick={() => void applyAssistantRemoval(true)}>{t("look.assistant_remove")}</Button>
            </>
          }
        >
          <p>{t("look.assistant_off_modal_body", { n: removePrompt })}</p>
        </Modal>
      )}
    </div>
  );
}
