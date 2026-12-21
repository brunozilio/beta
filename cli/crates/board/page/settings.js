import { h } from "./dom.js";
import { mountAccounts } from "./accounts.js";
import { api, attempt, open, state, toast } from "./app.js";
import { mountAudit } from "./audit.js";
import { mountPermissions } from "./permissions.js";
import { mountProjects } from "./projects.js";
import { mountAccount } from "./myaccount.js";
import { mountUsers } from "./users.js";
import { t } from "./words.js";

const ask = (method, path, body) => attempt(() => api(method, path, body));
let stepped = false;

function tabsOf({ own, projects }, manages) {
  return [
    { id: "account", name: t("My account") },
    manages ? { id: "users", name: t("Users") } : null,
    own ? { id: "accounts", name: t("Accounts") } : null,
    projects ? { id: "projects", name: t("Projects"), view: "projects" } : null,
    manages ? { id: "server", name: own ? t("Server") : t("Accounts") } : null,
    manages ? { id: "permissions", name: t("Permissions") } : null,
    manages ? { id: "audit", name: t("Audit") } : null,
  ].filter(Boolean);
}

const MOUNTS = {
  account: (body) => mountAccount(body, ask),
  users: (body) => mountUsers(body, { ask, toast }),
  accounts: (body) => mountAccounts(body, false),
  projects: (body, wanted) => mountProjects(body, wanted),
  server: (body) => mountAccounts(body, true),
  permissions: (body) => mountPermissions(body, ask),
  audit: (body) => mountAudit(body, ask),
};

function chosenTab(all, view) {
  const wanted = view.name === "projects" ? "projects" : view.id;
  return all.find((each) => each.id === wanted) || all[0] || null;
}

export function mountSettings(root, view) {
  const all = tabsOf(state.allowed, state.may.manage);
  const shown = chosenTab(all, view);
  const visit = (each) => open(each.view ? { name: each.view } : { name: "settings", id: each.id });
  const tabs = h(
    "nav.set-tabs",
    { role: "tablist", "aria-label": t("Settings") },
    all.map((each) =>
      h(
        `button.set-tab${each === shown ? ".on" : ""}`,
        { role: "tab", "aria-selected": String(each === shown), tabindex: each === shown ? "0" : "-1", onclick: () => visit(each), onkeydown: (event) => step(event, each) },
        each.name,
      ),
    ),
  );

  function step(event, each) {
    const at = all.indexOf(each);
    const next = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: all.length - 1 }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    stepped = true;
    visit(all[(next + all.length) % all.length]);
  }

  if (stepped) requestAnimationFrame(() => tabs.querySelector(".set-tab.on")?.focus());
  stepped = false;
  if (shown?.view) {
    const body = h("div.set-whole");
    root.append(h("section.pane.proj-pane.set-page.whole", {}, h("div.set-bar-top", {}, tabs), body));
    return { update: () => {}, ...MOUNTS.projects(body, view.id) };
  }
  const body = h("div.set-pane", { role: "tabpanel", "aria-label": shown?.name || t("Settings") });
  root.append(h("section.pane.set-page", {}, h("div.set-scroll", {}, h("div.set-in", {}, all.length > 1 ? tabs : null, body))));
  return { update: () => {}, ...(shown ? MOUNTS[shown.id](body, "") : {}) };
}
