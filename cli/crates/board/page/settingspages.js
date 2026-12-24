import { t } from "./words.js";

export const HOME = "home";
const MOVED = { account: "profile", models: "accounts", connectors: "accounts", users: "people", permissions: "people", audit: "activity" };

export function groupsOf(may) {
  const own = [
    { id: "profile", name: t("Profile"), icon: "person" },
    { id: "alerts", name: t("Alerts"), icon: "bell" },
    may.drive && { id: "accounts", name: t("Accounts"), icon: "link" },
    { id: "usage", name: t("Usage"), icon: "chart" },
    { id: "apps", name: t("Connected apps"), icon: "sparkle" },
    { id: "keys", name: t("API keys"), icon: "code" },
    may.drive && { id: "browser", name: t("Browser"), icon: "globe" },
  ].filter(Boolean);
  const all = [
    { id: "people", name: t("People"), icon: "team" },
    { id: "signin", name: t("Sign-in|page"), icon: "lock" },
    { id: "queue", name: t("Queue|page"), icon: "lines" },
    { id: "server", name: t("Server"), icon: "monitor" },
    { id: "activity", name: t("Activity"), icon: "history" },
  ];
  return [{ pages: [{ id: HOME, name: t("Overview"), icon: "home" }] }, { name: t("For you"), pages: own }, ...(may.manage ? [{ name: t("For everyone"), pages: all }] : [])];
}

export function pagesOf(may) {
  return groupsOf(may).flatMap((group) => group.pages);
}

export function pageAt(may, id) {
  const all = pagesOf(may);
  return all.find((each) => each.id === (MOVED[id] || id)) || all[0];
}

export function readSettings(hash) {
  return String(hash).match(/^#\/settings(?:\/([a-z]*))?(?:\?|\/|$)/)?.slice(1, 2) || null;
}

export function settingsHash(view) {
  return `#/settings${view.id ? `/${view.id}` : ""}${view.query ? `?${view.query}` : ""}`;
}
