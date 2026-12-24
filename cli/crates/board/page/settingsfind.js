import { pagesOf } from "./settingspages.js";
import { t } from "./words.js";

const OPTIONS = {
  profile: () => [t("Photo"), t("Name"), t("Email"), t("Language"), t("Theme"), t("Passkeys"), t("Devices")],
  alerts: () => [t("Browser notification"), t("Sound"), t("Count on the tab")],
  accounts: () => [t("Connect account"), t("MCP server"), "Claude", "ChatGPT", "GitHub"],
  apps: () => ["Claude Code", "ChatGPT", "MCP"],
  keys: () => ["API"],
  browser: () => [t("Install extension"), "Chrome"],
  people: () => [t("Invite"), t("Everyone may"), t("Remove access")],
  signin: () => [t("Company account"), "SSO", "SAML", t("Directory (SCIM)")],
  queue: () => [t("Pause the queue"), t("At the same time")],
  server: () => [t("Update now"), t("Update by itself"), t("Resume tasks by itself"), t("Memory|server"), t("Disk")],
};

export function optionsOf(may) {
  return pagesOf(may).map((page) => ({ ...page, options: OPTIONS[page.id]?.() || [] }));
}

const has = (text, words) => String(text).toLowerCase().includes(words);

export function foundIn(may, query) {
  const words = String(query || "").trim().toLowerCase();
  if (!words) return optionsOf(may).map((page) => ({ ...page, options: [] }));
  return optionsOf(may)
    .map((page) => ({ ...page, options: page.options.filter((name) => has(name, words)) }))
    .filter((page) => page.options.length || has(page.name, words) || has(page.id, words));
}
