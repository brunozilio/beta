import { api, open } from "./app.js";
import { auditChart } from "./auditchart.js";
import { auditList } from "./auditlist.js";
import { actName, wayName, whoName } from "./auditacts.js";
import { BY, countsPath, dateOf, edgesOf, filterQuery, KEYS, measured, narrowed, pagePath, periodCounts, periodName, periodOf, PERIODS, rangeOf, readFilter, sliceOf, spanName, USUAL } from "./auditquery.js";
import { OUTCOMES } from "./auditview.js";
import { h, icon, replace } from "./dom.js";
import { countOf } from "./figures.js";
import { openMenu } from "./menu.js";
import { broken, pageHead, waitingLines } from "./setkit.js";
import { many, t } from "./words.js";

const SEARCHED = 8;
const TYPING = 300;
const SIDES = { people: () => t("People"), agents: () => t("Agents"), all: () => t("Everything") };
const NAMES = { who: () => t("Who"), did: () => t("Action"), via: () => t("Way in"), outcome: () => t("Outcome") };

export function mountAudit(box, ctx) {
  let filter = readFilter(location.hash);
  let told = null;
  let edges = [];
  let next = null;
  let asking = 0;
  let loading = false;
  let typing = 0;
  const sum = h("span.au-sum", { role: "status" });
  const chips = h("div.au-chips", { role: "group", "aria-label": t("Filters") });
  const chart = auditChart((at) => choose({ day: at < 0 ? "" : dateOf(edges[at]) }));
  const list = auditList(ctx.body, { known: ctx.known, open, more: () => more() });
  const field = h("input", { type: "search", value: filter.words, placeholder: t("Search"), "aria-label": t("Search the activity"), oninput: typed });

  function typed() {
    clearTimeout(typing);
    typing = setTimeout(() => choose({ words: field.value }), TYPING);
  }

  function choose(fields) {
    clearTimeout(typing);
    if ("when" in fields) fields.day = "";
    filter = { ...filter, words: field.value, ...fields };
    field.value = filter.words;
    const query = filterQuery(filter);
    history.replaceState(history.state, "", `#/settings/activity${query ? `?${query}` : ""}`);
    load();
  }

  const reset = () => choose({ words: "", by: BY[0], when: USUAL, day: "", ...Object.fromEntries(KEYS.map((key) => [key, ""])) });
  const personOf = (id) => whoName(id, told?.who?.find((each) => each.id === id)?.name);
  const nameOf = (key, id) => ({ outcome: () => OUTCOMES()[id] || id, did: () => actName(id), via: () => wayName(id), who: () => personOf(id) })[key]();

  function optionsOf(key) {
    const some = told?.[key] || [];
    const all = filter[key] && !some.some((each) => each.id === filter[key]) ? [{ id: filter[key], count: 0 }, ...some] : some;
    return all.map((each) => ({ label: nameOf(key, each.id), side: countOf(each.count), match: each.id, on: each.id === filter[key], run: () => choose({ [key]: each.id === filter[key] ? "" : each.id }) }));
  }

  function facet(key, anchor) {
    const items = optionsOf(key);
    openMenu({ anchor, label: NAMES[key](), groups: [{ items }], search: items.length > SEARCHED, placeholder: NAMES[key](), empty: t("No matches") });
  }

  function sides(anchor) {
    const items = BY.map((id) => ({ label: SIDES[id](), on: filter.by === id, run: () => choose({ by: id, did: "" }) }));
    openMenu({ anchor, label: t("Done by"), groups: [{ items }] });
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
    const counts = periodCounts(told);
    const items = PERIODS().map((each) => ({ label: each.name, side: counts[each.id] === undefined ? "" : countOf(counts[each.id]), on: filter.when === each.id, run: () => choose({ when: each.id }) }));
    const between = { label: t("Between dates"), on: Boolean(rangeOf(filter.when)), run: () => dates(chips.querySelector('[data-keep="when"]')) };
    openMenu({ anchor, label: t("Period"), groups: [{ items: [...items, between] }], width: 260, side: "bottom-end" });
  }

  function chip(key, name, shown, ask, clear) {
    const pick = h("button.au-pick", { type: "button", "aria-haspopup": ask ? "dialog" : null, "aria-expanded": ask ? "false" : null, "aria-label": shown ? `${name}: ${shown}` : name, "data-keep": key, onclick: (event) => (ask ? ask(event.currentTarget) : clear()) }, h("span", {}, shown || name), clear ? null : icon("down"));
    const drop = clear ? h("button.au-drop", { type: "button", "aria-label": `${t("Clear")}: ${name}`, onclick: clear }, icon("x")) : null;
    return h(`span.au-chip${clear ? ".on" : ""}`, {}, pick, drop);
  }

  function paintChips() {
    const focused = chips.contains(document.activeElement) ? document.activeElement.dataset.keep : "";
    const slice = sliceOf(filter, edges);
    const facets = KEYS.map((key) => chip(key, NAMES[key](), filter[key] ? nameOf(key, filter[key]) : "", (at) => facet(key, at), filter[key] ? () => choose({ [key]: "" }) : null));
    const day = slice ? chip("day", t("Day"), spanName(edges, edges.indexOf(slice.since)), null, () => choose({ day: "" })) : null;
    replace(chips, chip("by", t("Done by"), SIDES[filter.by](), sides, null), facets, day, narrowed(filter) ? h("button.au-reset", { type: "button", onclick: reset }, t("Clear")) : null, h("span.grow"), chip("when", t("Period"), periodName(filter.when), period, null));
    if (focused) chips.querySelector(`[data-keep="${focused}"]`)?.focus({ preventScroll: true });
  }

  const span = () => sliceOf(filter, edges) || periodOf(filter.when);

  async function count(ticket) {
    if (measured(filter.when) && !told?.oldest) told = await api("GET", countsPath(filter, periodOf(filter.when), []));
    if (ticket !== asking) return;
    edges = edgesOf(filter.when, told?.oldest);
    const found = await api("GET", countsPath(filter, span(), edges));
    if (ticket !== asking) return;
    told = found;
    sum.textContent = many("{} action", "{} actions", told.total).replace(String(told.total), countOf(told.total));
    const at = sliceOf(filter, edges);
    chart.show(edges, told.oldest === null ? [] : told.bars, at ? edges.indexOf(at.since) : -1);
    paintChips();
  }

  async function page(ticket, before) {
    const found = await api("GET", pagePath(filter, span(), before));
    if (ticket !== asking) return;
    if (!before) list.clear();
    list.end();
    next = found.next;
    if (found.lines.length) list.add(found.lines);
    if (next === null) list.stop();
    if (!before && !found.lines.length && next === null) list.end(empty());
    else if (!found.lines.length && next !== null) await page(ticket, next);
  }

  function empty() {
    const none = narrowed(filter);
    return h("div.au-none", { role: "status" }, h("p", {}, none ? t("Nothing with these filters") : t("Nothing recorded yet")), none ? h("button.btn", { type: "button", onclick: reset }, t("Clear filters")) : null);
  }

  async function guarded(work, again) {
    const ticket = asking;
    try {
      await work(ticket);
    } catch (error) {
      if (ticket === asking) again(error.message || String(error));
    }
  }

  function again() {
    list.end();
    more();
  }

  async function more() {
    if (loading || next === null) return;
    loading = true;
    const ticket = asking;
    await guarded(
      (at) => page(at, next),
      (why) => (list.stop(), list.end(broken(why, again))),
    );
    if (ticket !== asking) return;
    loading = false;
    if (next !== null) list.watch();
  }

  async function load() {
    asking += 1;
    loading = true;
    next = null;
    paintChips();
    const ticket = asking;
    list.element.setAttribute("aria-busy", "true");
    const failed = (why) => (list.clear(), list.end(broken(why, load)));
    await guarded(async (at) => {
      await count(at);
      if (at !== asking) return;
      ctx.body.scrollTop = 0;
      await page(at, null);
    }, failed);
    if (ticket !== asking) return;
    list.element.removeAttribute("aria-busy");
    loading = false;
    if (next !== null) list.watch();
  }

  replace(box, h("div.au-bar", {}, pageHead(t("Activity"), ctx.back, sum, h("span.grow"), h("label.set-search", {}, icon("search"), field)), chart.element, chips), list.element);
  chart.element.hidden = false;
  list.end(waitingLines(8));
  load();
  return {
    update: () => {
      const wanted = readFilter(location.hash);
      if (filterQuery(wanted) === filterQuery(filter)) return;
      filter = wanted;
      field.value = filter.words;
      load();
    },
    destroy: () => {
      asking += 1;
      clearTimeout(typing);
      list.destroy();
    },
  };
}
