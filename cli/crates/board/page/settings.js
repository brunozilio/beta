import { h, replace } from "./dom.js";
import { mountAccounts } from "./accounts.js";
import { api, attempt, open, state, toast } from "./app.js";
import { mountAudit } from "./audit.js";
import { mountPermissions } from "./permissions.js";
import { mountAccount } from "./myaccount.js";
import { mountUsers } from "./users.js";
import { t } from "./words.js";

const ask = (method, path, body) => attempt(() => api(method, path, body));
let stepped = false;

function tabsOf({ own }, manages) {
  const accounts = own || manages;
  return [
    { id: "account", name: t("My account") },
    manages ? { id: "users", name: t("Users") } : null,
    accounts ? { id: "accounts", name: t("AI providers") } : null,
    accounts ? { id: "models", name: t("Models") } : null,
    accounts ? { id: "connectors", name: t("Connectors") } : null,
    own && manages ? { id: "server", name: t("Server") } : null,
    manages ? { id: "permissions", name: t("Permissions") } : null,
    manages ? { id: "audit", name: t("Audit") } : null,
  ].filter(Boolean);
}

const MOUNTS = {
  account: (body) => mountAccount(body, ask),
  users: (body) => mountUsers(body, { ask, toast }),
  accounts: (body) => mountAccounts(body, { server: !state.allowed.own, part: "providers" }),
  models: (body) => mountAccounts(body, { server: !state.allowed.own, part: "models" }),
  connectors: (body) => mountAccounts(body, { server: !state.allowed.own, part: "connectors" }),
  server: (body) => mountAccounts(body, { server: true }),
  permissions: (body) => mountPermissions(body, ask),
  audit: (body) => mountAudit(body, ask),
};

function chosenTab(all, view) {
  const wanted = view.id === "server" && !all.some((each) => each.id === "server") ? "accounts" : view.id;
  return all.find((each) => each.id === wanted) || all[0] || null;
}

export function mountSettings(root, view) {
  const said = () => `${state.allowed.own} ${state.may.manage}`;
  let drawn = said();
  let pane = mountPane(root, view);
  return {
    update: () => {
      if (drawn === said()) return pane.update?.();
      drawn = said();
      pane.destroy?.();
      replace(root);
      pane = mountPane(root, view);
    },
    keep: () => pane.keep?.(),
    take: (held) => pane.take?.(held),
    destroy: () => pane.destroy?.(),
  };
}

function mountPane(root, view) {
  const all = tabsOf(state.allowed, state.may.manage);
  const shown = chosenTab(all, view);
  const visit = (each) => open({ name: "settings", id: each.id });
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
  const body = h("div.set-pane", { role: "tabpanel", "aria-label": shown?.name || t("Settings") });
  root.append(h("section.pane.set-page", {}, h("div.set-scroll", {}, h("div.set-in", {}, all.length > 1 ? tabs : null, body))));
  return (shown && MOUNTS[shown.id](body)) || {};
}
