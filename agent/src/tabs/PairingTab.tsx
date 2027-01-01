import { useCallback, useEffect, useRef, useState } from "react";
import { locale, PHONE_MIN, phoneTooOld, t, type DeviceInfo, type PairingInfo } from "@aisana/shared";
import { call, onStatus } from "../ipc";
import { RELEASES_URL } from "../updates";
import Banner from "../ui/Banner";
import Button from "../ui/Button";
import { Group, Row, SectionHeader } from "../ui/SettingsGroup";
import Switch from "../ui/Switch";

const fmtCode = (code: string): string => `${code.slice(0, 4)}-${code.slice(4)}`;
const fmtTime = (ms: number): string => new Date(ms).toLocaleString(locale());

// Keep the active pairing code alive across tab switches (e.g. when opening help).
let cachedPairing: PairingInfo | null = null;

export default function PairingTab({
  embedded = false,
  statusDot,
  statusText,
}: {
  embedded?: boolean;
  statusDot?: "on" | "wait" | "off";
  statusText?: string;
} = {}) {
  const [info, setInfo] = useState<PairingInfo | null>(() =>
    cachedPairing && cachedPairing.expiresAt > Date.now() ? cachedPairing : null,
  );
  const [remainingMs, setRemainingMs] = useState(0);
  const [showUrl, setShowUrl] = useState(false);
  const [copiedUrl, setCopiedUrl] = useState(false);
  const [expired, setExpired] = useState(false);
  const [pairedName, setPairedName] = useState<string | null>(null);
  const [devices, setDevices] = useState<DeviceInfo[]>([]);
  const [confirmId, setConfirmId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  // T70.6a: the phone app as a QR code, asked for only while there is no phone yet.
  const [apk, setApk] = useState<{ svg: string; url: string } | null>(null);
  const newcomer = devices.length === 0;
  useEffect(() => {
    if (newcomer) call("apk_qr").then((r) => setApk(r ?? null)).catch(() => {});
  }, [newcomer]);
  // Devices known when the code was issued; a new id means the pairing succeeded.
  const knownIds = useRef<Set<string>>(new Set());
  const active = useRef(Boolean(info));

  const refreshDevices = useCallback(async () => {
    const list = await call("list_devices");
    setDevices(list);
    if (active.current) {
      const fresh = list.find((d) => !knownIds.current.has(d.id));
      if (fresh) {
        active.current = false;
        cachedPairing = null;
        setInfo(null);
        setExpired(false);
        setPairedName(fresh.name);
      }
    }
  }, []);

  useEffect(() => {
    refreshDevices().catch((e) => setError(e instanceof Error ? e.message : String(e)));
    let off: (() => void) | null = null;
    let disposed = false;
    onStatus(() => void refreshDevices().catch(() => {})).then((unlisten) => {
      if (disposed) unlisten();
      else off = unlisten;
    });
    return () => {
      disposed = true;
      off?.();
    };
  }, [refreshDevices]);

  // Countdown.
  useEffect(() => {
    if (!info) return;
    const tick = () => {
      const left = info.expiresAt - Date.now();
      setRemainingMs(Math.max(0, left));
      if (left <= 0) {
        active.current = false;
        cachedPairing = null;
        setInfo(null);
        setExpired(true);
      }
    };
    tick();
    const timer = window.setInterval(tick, 500);
    return () => window.clearInterval(timer);
  }, [info]);

  async function start() {
    setError(null);
    setPairedName(null);
    setExpired(false);
    try {
      knownIds.current = new Set((await call("list_devices")).map((d) => d.id));
      active.current = true;
      const next = await call("start_pairing");
      cachedPairing = next;
      setInfo(next);
    } catch (e) {
      active.current = false;
      setError(e instanceof Error ? e.message : String(e));
    }
  }

  async function cancel() {
    active.current = false;
    cachedPairing = null;
    setInfo(null);
    await call("cancel_pairing");
  }

  async function revoke(id: string) {
    setConfirmId(null);
    await call("revoke_device", { deviceId: id });
    await refreshDevices();
  }

  return (
    <div className="stack">
      {!embedded && <h2>{t("pairing.title")}</h2>}
      {error && <Banner kind="error">{error}</Banner>}

      {newcomer && !info && apk?.svg && (
        <div className="pair-apk">
          <div className="qr qr-apk" dangerouslySetInnerHTML={{ __html: apk.svg }} />
          <div style={{ display: "flex", flexDirection: "column", gap: 4, minWidth: 0 }}>
            <div className="muted">{t("m37.get_app")}</div>
            <div className="pair-url">{apk.url}</div>
          </div>
        </div>
      )}

      <section className="card">
        {info ? (
          <div className="pair-box">
            <div className="qr" dangerouslySetInnerHTML={{ __html: info.qrSvg }} />
            <div className="pair-info">
              <div className="pair-code">{fmtCode(info.code)}</div>
              <div className="muted">{t("pairing.expires", { s: Math.ceil(remainingMs / 1000) })}</div>
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }}>
                <button type="button" className="link" onClick={() => setShowUrl((v) => !v)}>
                  {showUrl ? t("m38.hide_link") : t("m38.show_link")}
                </button>
                <Button
                  onClick={() => {
                    void navigator.clipboard?.writeText(info.url).then(() => {
                      setCopiedUrl(true);
                      window.setTimeout(() => setCopiedUrl(false), 1800);
                    });
                  }}
                >
                  {copiedUrl ? t("m38.copied") : t("m38.copy_link")}
                </Button>
              </div>
              {showUrl && <code className="pair-url">{info.url}</code>}
              <p className="muted">
                {t("pairing.scan_hint")} {t("pairing.help_kept_hint")}
              </p>
              <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
                <Button variant="primary" onClick={() => void start()}>{t("pairing.new_code")}</Button>
                <Button onClick={() => void cancel()}>{t("common.cancel")}</Button>
              </div>
            </div>
          </div>
        ) : (
          <div className="stack">
            {statusText && (
              <div className="phone-card" style={{ display: "flex", gap: 10, alignItems: "center" }}>
                <span className={`status-dot ${statusDot ?? "wait"}`} aria-hidden="true" />
                <strong>{statusText}</strong>
              </div>
            )}
            {pairedName && <Banner kind="success">{t("pairing.paired", { name: pairedName })}</Banner>}
            {expired && <p className="muted">{t("pairing.expired")}</p>}
            <p className="muted" style={{ margin: 0 }}>{t("pairing.network_check")}</p>
            <div>
              <Button variant="primary" onClick={() => void start()}>
                {t("pairing.pair_new")}
              </Button>
            </div>
          </div>
        )}
      </section>

      <SectionHeader title={t("pairing.your_phones")} />
      <Group>
        {devices.length === 0 ? (
          <div style={{ padding: "14px 0" }}>
            <p className="muted" style={{ margin: 0 }}>
              {t("pairing.none")}{" "}
              <button type="button" className="link" onClick={() => void call("open_release", { url: RELEASES_URL })}>
                {t("pairing.app_on_download")}
              </button>
            </p>
          </div>
        ) : (
          devices.map((d) => (
            <Row
              key={d.id}
              title={
                <span className="row" style={{ gap: 8 }}>
                  <span
                    className={d.connected ? "dot online" : "dot"}
                    title={d.connected ? t("pairing.online") : t("pairing.offline")}
                  />
                  <span>{d.name}</span>
                </span>
              }
              description={
                <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                  <span>
                    {t("pairing.col_paired")}: {fmtTime(d.createdAt)} · {t("pairing.col_last_seen")}: {fmtTime(d.lastSeenAt)} ·{" "}
                    {t("pairing.col_version")}: {d.appVersion ?? t("pairing.version_unknown")}
                  </span>
                  {d.appVersion !== undefined && phoneTooOld(d.appVersion, PHONE_MIN) && (
                    <span className="version-warn">
                      {t("pairing.update_recommended", { version: d.appVersion })}{" "}
                      <button type="button" className="link" onClick={() => void call("open_release", { url: RELEASES_URL })}>
                        {t("pairing.releases")}
                      </button>
                    </span>
                  )}
                </div>
              }
            >
              <div className="row" style={{ gap: 12, flexWrap: "wrap", justifyContent: "flex-end" }}>
                <label className="switch-row">
                  <Switch
                    checked={d.canApprove}
                    onChange={(allowed) => void call("set_can_approve", { deviceId: d.id, allowed }).then(refreshDevices)}
                    label={t("pairing.can_approve")}
                  />
                  <span>{t("pairing.can_approve")}</span>
                </label>
                {confirmId === d.id ? (
                  <span className="row">
                    <span>{t("pairing.forget_confirm", { name: d.name })}</span>
                    <Button variant="danger" onClick={() => void revoke(d.id)}>
                      {t("pairing.forget")}
                    </Button>
                    <Button onClick={() => setConfirmId(null)}>{t("common.cancel")}</Button>
                  </span>
                ) : (
                  <Button onClick={() => setConfirmId(d.id)}>{t("pairing.forget")}</Button>
                )}
              </div>
            </Row>
          ))
        )}
      </Group>
    </div>
  );
}
