import { t, type LayoutFile, type ValidationIssue } from "@aisana/shared";

/** What to fix, in the language of the window where the issue has a code; else the message of the PC, in English. */
function what(issue: ValidationIssue): string {
  switch (issue.code) {
    case "action_gone":
      return t("issue.action_gone");
    case "page_gone":
      return t("issue.page_gone");
    case "popup_gone":
      return t("issue.popup_gone");
    case "gesture_gone":
      return t("issue.gesture_gone");
    default:
      return issue.message;
  }
}

/** A readable form of a validation issue: which page and element, then what to fix. */
export function describeIssue(issue: ValidationIssue, layout: LayoutFile): string {
  const message = what(issue);
  const item = /^\/pages\/(\d+)\/items\/(\d+)/.exec(issue.path);
  if (item) {
    const page = layout.pages[Number(item[1])];
    const it = page?.items[Number(item[2])];
    if (page && it) return t("issue.item", { page: page.name, kind: t(`kind.${it.kind}`), col: it.x + 1, row: it.y + 1, message });
  }
  const apps = /^\/pages\/(\d+)\/apps/.exec(issue.path);
  if (apps) {
    const page = layout.pages[Number(apps[1])];
    if (page) return t("issue.page", { page: page.name, message });
  }
  if (issue.path === "/grid" || issue.path.startsWith("/grid/")) return t("issue.grid", { message });
  return `${issue.path || "/"}: ${message}`;
}

/** "/pages/1/items/3" -> [1, 3]; anything else -> null. */
export function itemPath(path: string): [number, number] | null {
  const m = /^\/pages\/(\d+)\/items\/(\d+)/.exec(path);
  return m ? [Number(m[1]), Number(m[2])] : null;
}
