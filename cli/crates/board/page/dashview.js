import { midnight } from "./auditquery.js";
import { STAGES, viewOf } from "./cardview.js";
import { NONE } from "./spendingquery.js";
import { KEPT, lateOf, middle, staysOf } from "./stays.js";
import { waitsOf } from "./waiting.js";
import { t } from "./words.js";

const BRIEF = 60_000;
const DRAFT = "backlog";
const LAST = "done";
const LISTED = 200;
const BETTER = { shipped: 1, cycle: -1, back: -1, cost: 0, each: -1 };
const EVERYTHING = { approve: true, drive: true, manage: true };
const PARTS = { work: "work", need: "need", line: "line", fail: "fail" };
const ORDER = ["fail", "late", "need"];

export const METRICS = Object.keys(BETTER);

const seen = (card) => viewOf(card, { me: card.owner?.id || NONE, may: EVERYTHING });
const squadId = (card) => card.project || NONE;
const busy = (card) => card.column !== DRAFT && card.column !== LAST;

export const busyIn = (cards) => cards.filter(busy).length;

export function inSquad(cards, squad) {
  return squad ? cards.filter((card) => squadId(card) === squad) : cards;
}

function whole(card, stays) {
  const [first] = stays;
  const born = Math.abs(first.at - (Number(card.createdAt) || 0)) < BRIEF;
  if (stays.length >= KEPT) return born && first.column !== LAST;
  return born || (card.source === "jira" && first.column === DRAFT);
}

function deliveryOf(card) {
  const stays = staysOf(card);
  const last = stays.find((stay) => stay.column === LAST);
  if (card.column !== LAST || !last) return null;
  const known = whole(card, stays);
  const began = known ? stays.find((stay) => stay.column !== DRAFT) : last;
  const back = stays.some((stay, at) => stay.column === "working" && ["review", LAST].includes(stays[at - 1]?.column));
  return { squad: squadId(card), at: last.at, cycle: began === last ? null : last.at - began.at, back: known ? back : null };
}

export function deliveriesOf(cards) {
  return cards.map(deliveryOf).filter(Boolean);
}

const within = (all, { since = -Infinity, until = Infinity }) => all.filter((each) => each.at >= since && each.at < until);

export function costIn(sum) {
  if (!sum) return null;
  if (typeof sum.cost === "number") return sum.cost;
  return sum.calls ? null : 0;
}

export function valuesOf(deliveries, span, told) {
  const all = within(deliveries, span);
  const times = all.map((each) => each.cycle).filter((time) => time !== null);
  const known = all.filter((each) => each.back !== null);
  const cost = costIn(told);
  return {
    shipped: all.length,
    cycle: times.length ? middle(times.sort((one, two) => one - two)) : null,
    back: known.length ? known.filter((each) => each.back).length / known.length : null,
    cost,
    each: cost !== null && all.length ? cost / all.length : null,
  };
}

function barSum(bar) {
  const costs = Object.values(bar).map(([cost]) => cost);
  const known = costs.filter((cost) => cost !== null);
  return { calls: costs.length, cost: known.length ? known.reduce((sum, cost) => sum + cost, 0) : null };
}

export const priced = (metric) => metric === "cost" || metric === "each";

export function seriesOf(metric, edges, deliveries, bars) {
  const count = Math.max(0, edges.length - 1);
  if (priced(metric) && bars?.length !== count) return null;
  return Array.from({ length: count }, (_, at) => valuesOf(deliveries, { since: edges[at], until: edges[at + 1] }, bars?.[at] ? barSum(bars[at]) : null)[metric]);
}

export function changeOf(metric, now, before) {
  if (typeof now !== "number" || typeof before !== "number") return null;
  const by = now - before;
  const way = Math.sign(by) * BETTER[metric];
  return { by, tone: way > 0 ? "good" : way < 0 ? "bad" : "" };
}

function partsOf(cards) {
  const parts = { work: 0, need: 0, line: 0, fail: 0, rest: 0 };
  for (const card of cards) parts[PARTS[seen(card).kind] || "rest"] += 1;
  return parts;
}

export function flowOf(cards, { usual, deliveries, now }) {
  const timed = STAGES.map((spec) => spec.id).filter((id) => id !== DRAFT && usual.has(id));
  const slowest = timed.length > 1 ? Math.max(...timed.map((id) => usual.get(id))) : null;
  const stages = STAGES.filter((spec) => spec.id !== LAST).map((spec) => {
    const held = cards.filter((card) => card.column === spec.id);
    const time = timed.includes(spec.id) ? usual.get(spec.id) : null;
    return { id: spec.id, name: spec.name(), count: held.length, parts: partsOf(held), usual: time, slow: time !== null && time === slowest };
  });
  const [before, today] = [midnight(now, -1), midnight(now)];
  return { stages, today: within(deliveries, { since: today }).length, yesterday: within(deliveries, { since: before, until: today }).length };
}

export function attentionOf(cards, { usual, now }) {
  const found = [];
  for (const card of cards.filter(busy)) {
    const view = seen(card);
    const late = view.kind === "fail" ? null : lateOf(card, view, usual, now);
    const kind = view.kind === "fail" ? "fail" : late !== null ? "late" : view.needs ? "need" : "";
    if (kind) found.push({ card, view, kind, spent: late ?? Math.max(0, now - (waitsOf(card)[0]?.at || card.updatedAt || now)) });
  }
  return found.sort((one, two) => ORDER.indexOf(one.kind) - ORDER.indexOf(two.kind) || two.spent - one.spent);
}

export function squadName(id, projects) {
  return id === NONE ? t("No squad") : projects.find((each) => each.id === id)?.name || t("Deleted squad");
}

function rowIn(from, id) {
  const row = from?.squad.find((each) => each.id === id);
  return row || (from?.whole && from.squad.length < LISTED ? { calls: 0, cost: null } : null);
}

export function squadsOf(cards, projects, { deliveries, span, told, month }) {
  const known = projects.map((each) => each.id);
  const others = [...new Set([...cards.filter(busy).map(squadId), ...within(deliveries, span).map((each) => each.squad), ...(told?.squad || []).filter((each) => each.calls).map((each) => each.id)])].filter((id) => !known.includes(id)).sort();
  return [...known, ...others].map((id) => {
    const limit = projects.find((each) => each.id === id)?.limit;
    const { shipped, cycle, cost } = valuesOf(deliveries.filter((each) => each.squad === id), span, rowIn(told, id));
    const spent = limit > 0 ? costIn(rowIn(month, id)) : null;
    return { id, name: squadName(id, projects), busy: busyIn(inSquad(cards, id)), shipped, cycle, cost, month: spent === null ? null : { limit, spent } };
  });
}
