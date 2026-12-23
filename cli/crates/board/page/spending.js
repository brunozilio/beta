import { state } from "./app.js";
import { dateOf, measured, periodName, PERIODS, rangeOf, sliceOf, spanName, USUAL } from "./auditquery.js";
import { avatar, personOf } from "./avatar.js";
import { h, icon, replace } from "./dom.js";
import { logo } from "./logos.js";
import { openMenu } from "./menu.js";
import { MODELS_WIDTH } from "./modelmenu.js";
import { modelLabel } from "./models.js";
import { broken, pageHead, repaint, waitingLines } from "./setkit.js";
import { usageChart } from "./spendingchart.js";
import { accounts, notes, stats, tasks } from "./spendingparts.js";
import { chosenIn, KEYS, NONE, readUsage, usageEdges, usagePath, usageQuery } from "./spendingquery.js";
import { accountName, accountOf, chartOf, modelMenu, shownCost } from "./spendingview.js";
import { t } from "./words.js";

const NAMES = { who: () => t("Person"), squad: () => t("Squad|one"), account: () => t("Account"), model: () => t("Model") };
const ROUNDS = 20;
const DAY = 86400000;

export function mountUsage(box, ctx) {
  const manages = Boolean(state.may.manage);
  const keys = manages ? KEYS : KEYS.filter((key) => key !== "who");
  const me = state.me.id;
  const chips = h("div.au-chips.ug-chips", { role: "group", "aria-label": t("Filters") });
  const body = h("div.ug-body", {}, waitingLines(6));
  const chart = usageChart((at) => choose({ day: at < 0 ? "" : dateOf(edges[at]) }));
  const plans = { own: null, server: null, me };
  let filter = readUsage(location.hash);
  let told = null;
  let edges = [];
  let asking = 0;
  let whole = false;

  const nameOfPerson = (id) => (id === NONE ? t("Not recorded") : personOf({ id, name: told?.who.find((each) => each.id === id)?.name }, state.people).name);
  const who = { me, nameOf: nameOfPerson };
  const accountSaid = (id) => accountName(id, told?.series || [], who);
  const rowOf = (key, id) => told?.[key].find((each) => each.id === id);

  function nameOf(key, id) {
    if (key === "who") return nameOfPerson(id);
    if (key === "account") return accountSaid(id);
    if (key === "model") return id === NONE ? t("Model not recorded") : modelLabel(rowOf(key, id)?.name || id);
    return id === NONE ? t("No squad") : rowOf(key, id)?.name || state.projects.find((each) => each.id === id)?.name || t("Deleted squad");
  }

  function choose(fields) {
    if ("when" in fields) fields.day = "";
    filter = { ...filter, ...fields };
    const query = usageQuery(filter);
    history.replaceState(history.state, "", `#/settings/usage${query ? `?${query}` : ""}`);
    load();
  }

  const reset = () => choose({ day: "", ...Object.fromEntries(KEYS.map((key) => [key, ""])) });

  function iconOf(key, id) {
    if (key === "who") return id === NONE ? "person" : avatar(personOf({ id }, state.people), { tag: "span.ug-face" });
    if (key !== "account") return undefined;
    const { provider } = accountOf(id);
    return provider === NONE ? "code" : logo(provider);
  }

  function groupsOf(key) {
    const pick = (id) => choose({ [key]: id === filter[key] ? "" : id });
    const rows = told?.[key] || [];
    if (key === "model") return modelMenu(rows, filter.model, pick);
    return [{ items: rows.map((each) => ({ label: nameOf(key, each.id), icon: iconOf(key, each.id), side: shownCost(each), match: each.id, on: each.id === filter[key], run: () => pick(each.id) })) }];
  }

  const searched = { search: true, placeholder: t("Search…"), empty: t("No matches") };

  function facet(key, anchor) {
    openMenu({ ...searched, anchor, label: NAMES[key](), groups: groupsOf(key), width: key === "model" ? MODELS_WIDTH : 0 });
  }

  function dates(anchor) {
    const range = rangeOf(filter.when) || { from: "", to: "" };
    const change = () => (from.value || to.value) && choose({ when: `${from.value}_${to.value}` });
    const input = (name, value) => h("input.au-date", { type: "date", value, "aria-label": name, onchange: change });
    const [from, to] = [input(t("From"), range.from), input(t("To"), range.to)];
    const kept = (event) => event.key !== "Escape" && event.stopPropagation();
    const head = h("div.au-range", { onkeydown: kept }, h("label", {}, t("From"), from), h("label", {}, t("To"), to));
    openMenu({ anchor, label: t("Between dates"), groups: [], head, width: 300, side: "bottom-end", className: "pick" });
    from.focus();
  }

  function period(anchor) {
    const items = PERIODS().map((each) => ({ label: each.name, on: filter.when === each.id, run: () => choose({ when: each.id }) }));
    const between = { label: t("Between dates"), on: Boolean(rangeOf(filter.when)), run: () => dates(chips.querySelector('[data-keep="when"]')) };
    openMenu({ ...searched, anchor, label: t("Period"), groups: [{ items: [...items, between] }], side: "bottom-end" });
  }

  function chip(key, name, shown, ask, clear) {
    const pick = h("button.au-pick", { type: "button", "aria-haspopup": ask ? "dialog" : null, "aria-expanded": ask ? "false" : null, "aria-label": shown ? `${name}: ${shown}` : name, "data-keep": key, onclick: (event) => (ask ? ask(event.currentTarget) : clear()) }, h("span", {}, shown || name), clear ? null : icon("down"));
    const drop = clear ? h("button.au-drop", { type: "button", "aria-label": `${t("Clear")}: ${name}`, onclick: clear }, icon("x")) : null;
    return h(`span.au-chip${clear ? ".on" : ""}`, {}, pick, drop);
  }

  function paintChips() {
    const slice = sliceOf(filter, edges);
    const facets = keys.map((key) => chip(key, NAMES[key](), filter[key] ? nameOf(key, filter[key]) : "", (at) => facet(key, at), filter[key] ? () => choose({ [key]: "" }) : null));
    const day = slice ? chip("day", t("Day"), spanName(edges, edges.indexOf(slice.since)), null, () => choose({ day: "" })) : null;
    repaint(chips, () => replace(chips, facets, day, chosenIn(filter) ? h("button.au-reset", { type: "button", onclick: reset }, t("Clear")) : null, h("span.grow"), chip("when", t("Period"), periodName(filter.when), period, null)));
  }

  function part(name, ...inside) {
    return h("section", { "aria-label": name }, h("h2.ug-name", {}, name), inside);
  }

  function none() {
    const narrowed = chosenIn(filter) || filter.when !== USUAL;
    const clear = () => choose({ when: USUAL, ...Object.fromEntries(KEYS.map((key) => [key, ""])) });
    return h("div.au-none", { role: "status" }, h("p", {}, narrowed ? t("Nothing with these filters") : t("Nothing used yet")), narrowed ? h("button.btn", { type: "button", onclick: clear }, t("Clear filters")) : null);
  }

  function paint() {
    if (!told) return;
    paintChips();
    if (!told.calls) return replace(body, none());
    const drawn = chartOf(told);
    const slice = sliceOf(filter, edges);
    const daily = edges.length > 1 && edges[1] - edges[0] < DAY * 2;
    const over = drawn.priced ? (daily ? t("Cost per day") : t("Estimated cost over time")) : t("Tokens over time");
    if (edges.length) chart.show(edges, drawn, { chosen: slice ? edges.indexOf(slice.since) : -1, nameOf: accountSaid });
    repaint(body, () => {
      replace(body, stats(told), edges.length && drawn.parts.length ? part(over, chart.element) : null, part(t("Accounts"), accounts(told, plans, who)), part(t("Tasks that used most"), tasks(told, whole, () => ((whole = true), paint()))), h("div.ug-notes", {}, notes(told)));
    });
  }

  async function read(ticket) {
    const last = () => ticket === asking;
    if (measured(filter.when) && !told?.oldest) {
      const first = await ctx.api("GET", usagePath(filter, []));
      if (!last()) return;
      told = first;
    }
    edges = usageEdges(filter, told?.oldest);
    for (let round = 0; round < ROUNDS; round++) {
      const found = await ctx.api("GET", usagePath(filter, edges));
      if (!last()) return;
      told = found;
      paint();
      if (found.whole) return;
    }
  }

  async function load() {
    asking += 1;
    const ticket = asking;
    paintChips();
    body.setAttribute("aria-busy", "true");
    try {
      await read(ticket);
    } catch (error) {
      if (ticket === asking) replace(body, broken(error.message || String(error), load));
    }
    if (ticket === asking) body.removeAttribute("aria-busy");
  }

  async function loadPlans() {
    if (!manages || !state.allowed.own) return;
    const found = await ctx.api("GET", "/api/accounts?of=server").catch(() => null);
    if (asking < 0 || !found) return;
    plans.server = found.accounts;
    paint();
  }

  function learned() {
    plans.own = ctx.pulse.of("accounts").value?.accounts || null;
    paint();
  }

  replace(box, h("div.ug", {}, pageHead(t("Usage"), ctx.back), chips, body));
  plans.own = ctx.pulse.of("accounts").value?.accounts || null;
  const quiet = ctx.pulse.hear((name) => name === "accounts" && learned());
  load();
  loadPlans();
  return {
    update: () => {
      const wanted = readUsage(location.hash);
      if (usageQuery(wanted) === usageQuery(filter)) return;
      filter = wanted;
      load();
    },
    destroy: () => {
      asking = -1;
      quiet();
    },
  };
}
