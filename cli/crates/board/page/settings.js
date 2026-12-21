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

function tabsOf(manages) {
  return [
    { id: "account", name: t("My account") },
    manages ? { id: "users", name: t("Users") } : null,
    manages ? { id: "server", name: t("Server") } : null,
    manages ? { id: "audit", name: t("Audit") } : null,
  ].filter(Boolean);
}

const MOVED = { accounts: "account", models: "account", connectors: "account", permissions: "users" };

function stacked(body, ...mounts) {
  const made = mounts.map((mount) => {
    const node = h("div.set-part");
    body.append(node);
    return mount(node) || {};
  });
  return {
    update: () => made.forEach((each) => each.update?.()),
    destroy: () => made.forEach((each) => each.destroy?.()),
  };
}

function companySignIn(node) {
  let made = null;
  let gone = false;
  import("./idp.js")
    .then((module) => {
      if (!gone) made = module.mountIdp(node) || null;
    })
    .catch(() => node.remove());
  return {
    destroy: () => {
      gone = true;
      made?.destroy?.();
    },
  };
}

const MOUNTS = {
  account: (body) => stacked(body, (node) => mountAccount(node, ask), (node) => mountAccounts(node, { server: false })),
  users: (body) => stacked(body, (node) => mountUsers(node, { ask, toast }), (node) => mountPermissions(node, ask), companySignIn),
  server: (body) => mountAccounts(body, { server: true }),
  audit: (body) => mountAudit(body, ask),
};

function chosenTab(all, id) {
  const wanted = MOVED[id] || id;
  return all.find((each) => each.id === wanted) || all[0] || null;
}

export function mountSettings(root, view) {
  let drawn = state.may.manage;
  let pane = mountPane(root, view);
  return {
    update: () => {
      if (drawn === state.may.manage) return pane.update?.();
      drawn = state.may.manage;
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
  const all = tabsOf(state.may.manage);
  const shown = chosenTab(all, view.id);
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
