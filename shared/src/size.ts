import { locale, t } from "./i18n";

/** A number of a size as the interface language writes it: "3,6" in Russian, "3.6" in English. */
export function sizeNumber(value: number, digits: number): string {
  return new Intl.NumberFormat(locale(), { minimumFractionDigits: digits, maximumFractionDigits: digits, useGrouping: false }).format(value);
}

/** Bytes as the number of gigabytes: one decimal from 1 GB of `scale`, two under it (0,12 of 0,19 but 3,6 of 3,8). */
export function gbNumber(bytes: number, scale: number = bytes): string {
  return sizeNumber(bytes / 1e9, scale < 1e9 ? 2 : 1);
}

/** Bytes with the unit: "3,6 ГБ", "0.19 GB". */
export function gbText(bytes: number): string {
  return t("size.gb", { n: gbNumber(bytes) });
}
