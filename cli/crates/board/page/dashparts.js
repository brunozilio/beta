import { squadBadge } from "./avatar.js";
import { STAGES } from "./cardview.js";
import { priced } from "./dashview.js";
import { h } from "./dom.js";
import { countOf } from "./figures.js";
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

const NAMES = { shipped: () => t("Shipped|many"), cycle: () => t("Cycle time"), back: () => t("Back to Build"), cost: () => t("Estimated cost"), each: () => t("Cost per delivery") };
const percent = (part) => new Intl.NumberFormat(language(), { style: "percent", maximumFractionDigits: 0 }).format(part);
const SAID = { shipped: countOf, cycle: stayed, back: percent, cost: money, each: money };
const LEAST = { shipped: 1, cycle: MINUTE, back: 0.005, cost: CENT, each: CENT };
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

const SCALES = { shipped: { short: countOf, top: evenTop }, cycle: { short: (time) => (time ? stayed(time) : "0"), top: timeTop }, back: { short: percent, top: () => 1 }, cost: COST, each: COST };

export const kindOf = (metric) => ({ ...SCALES[metric], name: NAMES[metric], said: SAID[metric] });

export function changeSaid(metric, change, days) {
  if (!change) return "";
  const size = Math.abs(change.by);
  if (size < LEAST[metric]) return t("Same as before");
  const points = Math.round(size * 100);
  const sign = change.by < 0 ? "−" : "+";
  if (metric === "back") return many("{1} point", "{1} points", points, `${sign}${countOf(points)}`);
  const said = `${sign}${SAID[metric](size)}`;
  return metric === "shipped" ? many("{1} than the day before", "{1} than the {0} days before", days, said) : said;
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

function noteOf(metric, { changes, days, cost }) {
  if (metric === "cost" && cost.unpriced) return h("small", {}, many("{} call with no known price", "{} calls with no known price", cost.unpriced));
  if (metric === "cost" && cost.partial) return h("small", {}, t("The oldest usage was not read"));
  const change = priced(metric) && !cost.alike ? null : changes[metric];
  const said = changeSaid(metric, change, days);
  return said ? h(`small${change.tone && Math.abs(change.by) >= LEAST[metric] ? `.${change.tone}` : ""}`, {}, said) : null;
}

export function tiles(told, { pick, again }) {
  const { values, show, charted, cost } = told;
  return h("div.dash-cols", {}, Object.keys(NAMES).map((metric) => {
    const known = values[metric] !== null;
    const value = known ? SAID[metric](values[metric]) : priced(metric) && cost.loading ? "…" : "–";
    const inner = [h("span", {}, NAMES[metric]()), h("strong.dash-value", {}, value)];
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
  const known = (metric, value) => (value === null ? "–" : SAID[metric](value));
  return h("ul.dash-squads", {}, all.map((each) =>
    h("li.dash-squad", {},
      h("button.dash-name", { type: "button", "aria-pressed": String(each.id === chosen), "data-keep": `squad:${each.id}`, onclick: () => pick(each.id === chosen ? "" : each.id) }, squadMark(each.id, each.name)),
      h("dl", {}, line(t("In progress"), countOf(each.busy)), line(NAMES.shipped(), countOf(each.shipped)), line(NAMES.cycle(), known("cycle", each.cycle)), line(NAMES.cost(), cost.loading ? "…" : known("cost", each.cost))),
      each.month ? limit(each.month) : null,
    ),
  ));
}
