import { h, icon, replace } from "./dom.js";
import { mountAccounts } from "./accounts.js";
import { api, attempt, open, state } from "./app.js";
import { detailsOf, whenOf } from "./figures.js";
import { mountPermissions } from "./permissions.js";
import { mountProjects } from "./projects.js";
import { t } from "./words.js";

function tabsOf() {
  const { own, projects } = state.allowed;
  const manages = state.may.manage;
  return [
    own ? { id: "accounts", name: t("Accounts"), icon: "sparkle", mount: (body) => mountAccounts(body, false) } : null,
    projects ? { id: "projects", name: t("Projects"), icon: "repo", view: "projects", mount: mountProjects } : null,
    manages ? { id: "server", name: own ? t("Server") : t("Accounts"), icon: "globe", mount: (body) => mountAccounts(body, true) } : null,
    manages ? { id: "permissions", name: t("Permissions"), icon: "hand", mount: mountPermissions } : null,
    manages ? { id: "audit", name: t("Audit"), icon: "history", mount: mountAudit } : null,
  ].filter(Boolean);
}

function auditRow(line) {
  const bad = / (refused|failed)$/.test(line.did);
  return h(
    "tr",
    {},
    h("td.a-when", { title: line.at }, whenOf(line.at)),
    h("td", { title: line.via }, line.name),
    h(`td.a-did${bad ? ".bad" : ""}`, {}, line.did),
    h("td.a-about", {}, detailsOf(line)),
  );
}

function mountAudit(body) {
  let next = null;
  let asking = 0;
  let typing = null;
  const rows = h("tbody");
  const more = h("button.btn", { hidden: true, onclick: () => load(next) }, t("Load more"));
  const none = h("div.set-empty", { hidden: true }, t("No matches"));
  const field = h("input", {
    placeholder: t("Search"),
    "aria-label": t("Search the audit"),
    oninput: () => {
      clearTimeout(typing);
      typing = setTimeout(() => load(null), 250);
    },
  });

  async function load(before) {
    const ticket = ++asking;
    const query = new URLSearchParams({ q: field.value });
    if (before) query.set("before", before);
    const found = await attempt(() => api("GET", `/api/audit?${query}`));
    if (!found || ticket !== asking) return;
    if (!before) rows.replaceChildren();
    rows.append(...found.lines.map(auditRow));
    next = found.next;
    more.hidden = next === null;
    none.hidden = rows.childElementCount > 0 || next !== null;
  }

  replace(
    body,
    h("label.set-search", {}, icon("search"), field),
    h("table.audit", {}, h("thead", {}, h("tr", {}, [t("When"), t("Who"), t("Action"), t("Details")].map((name) => h("th", { scope: "col" }, name)))), rows),
    none,
    more,
  );
  load(null);
  return {
    keep: () => field.value,
    take: (words) => {
      field.value = words;
      load(null);
    },
  };
}

export function mountSettings(root, view) {
  const all = tabsOf();
  const chosen = view.name === "projects" ? "projects" : view.id;
  const shown = all.find((each) => each.id === chosen) || all[0];
  const body = h(shown?.view ? "div.set-whole" : "div.set-body");
  const visit = (each) => open(each.view ? { name: each.view } : { name: "settings", id: each.id });
  const tabs = all.map((each) =>
    h(`div.tab${each === shown ? ".on" : ""}`, { role: "tab", tabindex: "0", "aria-selected": String(each === shown), onclick: () => visit(each), onkeydown: (event) => event.key === "Enter" && visit(each) }, icon(each.icon), h("span", {}, each.name)),
  );
  root.append(h("section.pane.proj-pane", {}, h("div.tabbar", {}, h("div.tabs", { role: "tablist" }, tabs), h("div.tools")), body));
  return { update: () => {}, ...shown?.mount(body, view.name === "projects" ? view.id : "") };
}
