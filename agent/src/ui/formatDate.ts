import { t } from "@aisana/shared";

function pad2(n: number): string {
  return String(n).padStart(2, "0");
}

function toDate(value: Date | number | string): Date | null {
  if (value instanceof Date) return Number.isNaN(value.getTime()) ? null : value;
  if (typeof value === "number") {
    const d = new Date(value);
    return Number.isNaN(d.getTime()) ? null : d;
  }
  const s = value.trim();
  const isoLocal = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})/.exec(s);
  if (isoLocal) {
    return new Date(Number(isoLocal[1]), Number(isoLocal[2]) - 1, Number(isoLocal[3]), Number(isoLocal[4]), Number(isoLocal[5]));
  }
  const isoDate = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s);
  if (isoDate) {
    return new Date(Number(isoDate[1]), Number(isoDate[2]) - 1, Number(isoDate[3]));
  }
  const dotDate = /^(\d{2})\.(\d{2})\.(\d{4})(?:[ ,]+(\d{2}):(\d{2}))?/.exec(s);
  if (dotDate) {
    return new Date(Number(dotDate[3]), Number(dotDate[2]) - 1, Number(dotDate[1]), Number(dotDate[4] ?? 0), Number(dotDate[5] ?? 0));
  }
  const parsed = new Date(s);
  return Number.isNaN(parsed.getTime()) ? null : parsed;
}

function sameDay(a: Date, b: Date): boolean {
  return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
}

const MONTH_SHORT_KEYS = [
  "date.month_short.1",
  "date.month_short.2",
  "date.month_short.3",
  "date.month_short.4",
  "date.month_short.5",
  "date.month_short.6",
  "date.month_short.7",
  "date.month_short.8",
  "date.month_short.9",
  "date.month_short.10",
  "date.month_short.11",
  "date.month_short.12",
] as const;

/** Short date in one consistent format across the app, e.g. `21 дек.`. */
export function formatShortDate(value: Date | number | string): string {
  const d = toDate(value);
  if (!d) return typeof value === "string" ? value : "";
  const key = MONTH_SHORT_KEYS[d.getMonth()] ?? MONTH_SHORT_KEYS[0];
  return `${d.getDate()} ${t(key)}`;
}

/**
 * Unified date + time label with no seconds and no numeric `YYYY-MM-DD` / `DD.MM.YYYY`:
 * `Сегодня в 01:16`, `Вчера в 18:40`, `Завтра в 09:00`, or `21 дек., 14:05`.
 */
export function formatDateTime(value: Date | number | string, now = new Date()): string {
  const d = toDate(value);
  if (!d) return typeof value === "string" ? value : "";
  const time = `${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
  if (sameDay(d, now)) return t("date.today_at", { time });
  const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
  if (sameDay(d, yesterday)) return t("date.yesterday_at", { time });
  const tomorrow = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
  if (sameDay(d, tomorrow)) return t("date.tomorrow_at", { time });
  return `${formatShortDate(d)}, ${time}`;
}
