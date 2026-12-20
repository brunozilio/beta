import { h, icon, replace } from "./dom.js";
import { api, attempt, open } from "./app.js";
import { detailsOf, figure, whenOf } from "./figures.js";
import { money, t } from "./words.js";

const TABS = [
  { id: "usage", name: () => t("Usage"), icon: "sparkle" },
  { id: "audit", name: () => t("Audit"), icon: "history" },
];

function windowRow(each) {
  const used = Math.round(Math.max(0, Math.min(100, each.used)));
  return h(
    "div.use-window",
    {},
    h("span.use-label", {}, each.label),
    h("div.use-bar", { role: "meter", "aria-label": each.label, "aria-valuemin": 0, "aria-valuemax": 100, "aria-valuenow": used }, h(`span${used >= 90 ? ".high" : ""}`, { style: { width: `${used}%` } })),
    h("span.use-figure", {}, `${used}%`),
    h("span.use-reset", {}, each.resets ? t("Resets {}", whenOf(each.resets)) : ""),
  );
}

function accountCard(account) {
  const spent = [
    account.cost === null ? "" : money(account.cost),
    account.credits === null ? "" : t("{} credits", figure(account.credits)),
    t("{} tokens", figure(account.input + account.output)),
  ].filter(Boolean);
  return h(
    "section.use-card",
    { "aria-label": account.label },
    h("div.use-head", {}, h("h2", {}, account.label), account.plan ? h("span.status-pill", {}, account.plan) : null, h("span.grow"), h("span.use-spent", { title: t("Last 30 days") }, account.calls ? t("30 days: {}", spent.join(" · ")) : t("Not used in 30 days"))),
    (account.windows || []).map(windowRow),
    account.error ? h("p.use-note", {}, account.error) : null,
  );
}

function mountUsage(body) {
  replace(body, h("div.set-empty", {}, t("Loading…")));
  attempt(() => api("GET", "/api/accounts")).then((found) => {
    const accounts = found?.accounts || [];
    replace(body, accounts.length ? h("div.use-list", {}, accounts.map(accountCard)) : h("div.set-empty", {}, found ? t("No accounts connected") : ""));
  });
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

export function mountSettings(root, chosen) {
  const shown = TABS.find((each) => each.id === chosen) || TABS[0];
  const body = h("div.set-body");
  const tabs = TABS.map((each) =>
    h(`div.tab${each === shown ? ".on" : ""}`, { role: "tab", tabindex: "0", "aria-selected": String(each === shown), onclick: () => open({ name: "settings", id: each.id }), onkeydown: (event) => event.key === "Enter" && open({ name: "settings", id: each.id }) }, icon(each.icon), h("span", {}, each.name())),
  );
  root.append(h("section.pane.proj-pane", {}, h("div.tabbar", {}, h("div.tabs", { role: "tablist" }, tabs), h("div.tools")), body));
  const kept = (shown.id === "audit" ? mountAudit : mountUsage)(body);
  return { update: () => {}, ...kept };
}
