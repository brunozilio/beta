import { t } from "./words.js";

const MOVED = { account: "profile", apps: "keys", models: "accounts", connectors: "accounts", users: "people", permissions: "people", audit: "activity" };

export function groupsOf(may) {
  const groups = [
    {
      name: t("Personal"),
      pages: [
        { id: "profile", name: t("Profile"), icon: "person" },
        { id: "alerts", name: t("Alerts"), icon: "bell" },
      ],
    },
    {
      name: t("Connections"),
      pages: [may.drive && { id: "accounts", name: t("Accounts"), icon: "link" }, { id: "keys", name: t("API keys"), icon: "code" }, may.drive && { id: "browser", name: t("Browser"), icon: "globe" }],
    },
    {
      name: t("Team"),
      pages: may.manage
        ? [
            { id: "people", name: t("People"), icon: "team" },
            { id: "signin", name: t("Sign-in|page"), icon: "lock" },
            { id: "activity", name: t("Activity"), icon: "history" },
          ]
        : [],
    },
    {
      name: t("Production"),
      pages: [may.manage && { id: "queue", name: t("Queue|page"), icon: "lines" }, { id: "usage", name: t("Usage"), icon: "chart" }, may.manage && { id: "server", name: t("Server"), icon: "monitor" }],
    },
  ];
  return groups.map((group) => ({ ...group, pages: group.pages.filter(Boolean) })).filter((group) => group.pages.length);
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
