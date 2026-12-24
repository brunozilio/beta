import { squadBadge } from "./avatar.js";
import { STAGES } from "./cardview.js";
import { GROUPS, priced, topStop, worked } from "./dashview.js";
import { h } from "./dom.js";
import { countOf, figure } from "./figures.js";
import { amountSaid, NEAR, shareUsed } from "./limits.js";
import { meter } from "./setkit.js";
import { COST } from "./spendingchart.js";
import { NONE } from "./spendingquery.js";
import { stayed } from "./stays.js";
import { language, many, money, t } from "./words.js";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
const CENT = 0.005;
const EVEN = [1, 2, 4, 10];
export const SHOWN = 5;
const LOOKS = ["work", "need", "line", "fail", "rest"];

const NAMES = {
  cache: () => t("Cached tokens"),
  input: () => t("Input tokens"),
  reasoning: () => t("Reasoning tokens"),
  output: () => t("Output tokens"),
  steps: () => t("Steps per task"),
  tools: () => t("Tool calls"),
  errors: () => t("Tool errors"),
  blocked: () => t("Violations"),
  human: () => t("Human intervention"),
  compactions: () => t("Context compactions"),
  writes: () => t("Memory writes"),
  reads: () => t("Memory reads"),
  shipped: () => t("Shipped|many"),
  resolved: () => t("Resolution"),
  cost: () => t("Estimated cost"),
  each: () => t("Cost per resolved task"),
  cycle: () => t("Time to resolution"),
  planning: () => t("Planning time"),
  stops: () => t("Stop reason"),
  pulls: () => t("Pull requests"),
  accepted: () => t("Accepted pull requests"),
  regression: () => t("Regression"),
  rework: () => t("Rework"),
  review: () => t("Review time"),
  added: () => t("Lines added"),
  removed: () => t("Lines removed"),
  net: () => t("Net lines"),
};
export const TITLES = { agent: () => t("Agent"), task: () => t("Task"), delivery: () => t("Delivery"), code: () => t("Application") };
const REASONS = { error: () => t("Error"), interrupted: () => t("Interrupted"), question: () => t("Question"), permission: () => t("Permission") };
const percent = (part) => new Intl.NumberFormat(language(), { style: "percent", maximumFractionDigits: part && part < 0.1 ? 1 : 0 }).format(part);
const about = (count) => (count ? `~${figure(count)}` : "0");
const tenth = (count) => new Intl.NumberFormat(language(), { maximumFractionDigits: 1 }).format(count);
const DOING = {
  work: (count) => many("{} working", "{} working|many", count),
  need: (count) => many("{} waiting", "{} waiting|many", count),
  line: (count) => many("{} queued", "{} queued|many", count),
  fail: (count) => many("{} failed|one", "{} failed|many", count),
  rest: (count) => many("{} idle", "{} idle|many", count),
};

export function evenTop(most) {
  if (most <= 2) return 2;
  const size = 10 ** Math.floor(Math.log10(most));
  return EVEN.find((step) => step * size >= most) * size;
}

function timeTop(most) {
  const unit = most >= 2 * DAY ? DAY : most >= HOUR ? HOUR : MINUTE;
  return evenTop(most / unit) * unit;
}

const COUNT = { said: countOf, short: figure, top: evenTop, least: 1 };
const TOKENS = { said: figure, short: figure, top: evenTop, least: 1 };
const RATE = { said: percent, short: percent, top: () => 1, least: 0.005 };
const EACH = { said: tenth, short: tenth, top: evenTop, least: 0.05 };
const TIME = { said: stayed, short: (time) => (time ? stayed(time) : "0"), top: timeTop, least: MINUTE };
const PRICE = { ...COST, least: CENT };
const KINDS = {
  ...{ cache: RATE, input: TOKENS, reasoning: { ...TOKENS, said: about }, output: TOKENS, steps: EACH, tools: COUNT, errors: RATE, blocked: RATE, human: RATE, compactions: EACH, writes: EACH, reads: EACH },
  ...{ shipped: COUNT, resolved: RATE, cost: PRICE, each: PRICE, cycle: TIME, planning: TIME, stops: COUNT },
  ...{ pulls: COUNT, accepted: RATE, regression: RATE, rework: RATE, review: TIME },
  ...{ added: COUNT, removed: COUNT, net: COUNT },
};

export const kindOf = (metric) => ({ ...KINDS[metric], name: NAMES[metric] });

export function changeSaid(metric, change) {
  const { said, least } = KINDS[metric];
  if (!change || Math.abs(change.by) < least) return "";
  const size = Math.abs(change.by);
  const sign = change.by < 0 ? "−" : "+";
  if (KINDS[metric] !== RATE) return `${sign}${metric === "reasoning" ? figure(size) : said(size)}`;
  const points = Math.round(size * 100);
  return many("{1} point", "{1} points", points, `${sign}${countOf(points)}`);
}

function parted(parts) {
  const held = LOOKS.filter((look) => parts[look]);
  return h("div.dash-seg", { "aria-hidden": "true" }, held.map((look) => h(`i.${look}`, { style: { flex: String(parts[look]) } })));
}

function stage({ id, name, count, parts, usual, slow }) {
  const doing = id === STAGES[0].id ? (count ? t("Drafts") : "") : LOOKS.filter((look) => parts[look]).map((look) => DOING[look](parts[look])).join(" · ");
  return h("div.dash-stage", {}, h("span", {}, name), h("strong.dash-count", {}, countOf(count)), parted(parts), doing ? h("small", {}, doing) : null, usual === null ? null : h(`small${slow ? ".wait" : ""}`, {}, t("Median {}", stayed(usual))));
}

export function flow({ stages, today, yesterday }) {
  const shipped = h("div.dash-stage", {}, h("span", {}, t("Shipped today")), h("strong.dash-count", {}, countOf(today)), h("div.dash-seg", { "aria-hidden": "true" }, today ? h("i.done", { style: { flex: "1" } }) : null), h("small", {}, t("{} yesterday", countOf(yesterday))));
  return h("div.dash-cols", {}, stages.map(stage), shipped);
}

export function rowOf({ card, view, kind, spent }, name) {
  const at = STAGES.find((spec) => spec.id === card.column)?.name() || "";
  return { id: card.id, title: card.title || t("Untitled"), about: card.state === "failed" ? t("Failed in {}", at) : view.lead, kind, time: stayed(spent), squad: card.project || NONE, name };
}

function squadMark(id, name) {
  return [id === NONE ? null : squadBadge(id, name), h("span", {}, name)];
}

export function attention({ rows, whole }, { go, more }) {
  if (!rows.length) return null;
  const row = ({ id, title, about, kind, time, squad, name }) => h("li.set-item", {}, h("button.dash-row", { type: "button", "data-keep": `task:${id}`, onclick: () => go(id) }, h(`i.dash-dot${kind === "fail" ? ".fail" : ""}`, { "aria-hidden": "true" }), h("span.dash-two", {}, h("strong", {}, title), h("small", {}, about)), h("span.dash-of", {}, squadMark(squad, name)), h(`time${kind === "late" ? ".wait" : ""}`, {}, time)));
  const shown = whole ? rows : rows.slice(0, SHOWN);
  return [h("ul.set-list.dash-list", { "aria-label": t("Needs attention") }, shown.map(row)), shown.length < rows.length ? h("button.btn.ghost.ug-more", { type: "button", "data-keep": "more", onclick: more }, t("Show more")) : null];
}

function noteOf(metric, { values, changes, cost, work }) {
  if (metric === "cost" && cost.unpriced) return h("small", {}, many("{} call with no known price", "{} calls with no known price", cost.unpriced));
  if (metric === "cost" && cost.partial) return h("small", {}, t("The oldest usage was not read"));
  if (metric === "stops") return values.stops ? h("small", {}, percent(work.stops[topStop(work)] / values.stops)) : null;
  const change = priced(metric) && !cost.alike ? null : changes[metric];
  const said = changeSaid(metric, change);
  return said ? h(`small${change.tone ? `.${change.tone}` : ""}`, {}, said) : null;
}

function valueOf(metric, { values, cost, work }) {
  if (values[metric] === null) return (priced(metric) || worked(metric)) && cost.loading ? "…" : "–";
  if (metric !== "stops") return KINDS[metric].said(values[metric]);
  return REASONS[topStop(work)]?.() || "–";
}

export function tiles(group, told, { pick, again }) {
  const { show, charted, cost } = told;
  return h("div.dash-grid", {}, GROUPS[group].map((metric) => {
    const inner = [h("span", {}, NAMES[metric]()), h("strong.dash-value", {}, valueOf(metric, told))];
    if (metric === "cost" && cost.failed) return h("div.dash-tile", { role: "alert" }, inner, h("small", {}, cost.failed), h("button.btn", { type: "button", "data-keep": "again", onclick: again }, t("Try again")));
    const note = noteOf(metric, told);
    if (!charted) return h("div.dash-tile", {}, inner, note);
    return h("button.dash-tile", { type: "button", "aria-pressed": String(metric === show), "data-keep": `show:${metric}`, onclick: () => pick(metric) }, inner, note);
  }));
}

function limit(month) {
  const share = shareUsed(month);
  return [meter(share, "i.set-meter", share >= NEAR), h("p.sq-used", {}, amountSaid(month))];
}

export function squads({ all, chosen, cost }, pick) {
  const line = (name, value) => h("div", {}, h("dt", {}, name), h("dd", {}, value));
  const known = (metric, value) => (value === null ? "–" : KINDS[metric].said(value));
  return h("ul.dash-squads", {}, all.map((each) =>
    h("li.dash-squad", {},
      h("button.dash-name", { type: "button", "aria-pressed": String(each.id === chosen), "data-keep": `squad:${each.id}`, onclick: () => pick(each.id === chosen ? "" : each.id) }, squadMark(each.id, each.name)),
      h("dl", {}, line(t("In progress"), countOf(each.busy)), line(NAMES.shipped(), countOf(each.shipped)), line(NAMES.cycle(), known("cycle", each.cycle)), line(NAMES.cost(), cost.loading ? "…" : known("cost", each.cost))),
      each.month ? limit(each.month) : null,
    ),
  ));
}
