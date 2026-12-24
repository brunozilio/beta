import { midnight } from "./auditquery.js";
import { STAGES, viewOf } from "./cardview.js";
import { NONE } from "./spendingquery.js";
import { KEPT, lateOf, middle, staysOf } from "./stays.js";
import { handStopped, waitsOf } from "./waiting.js";
import { t } from "./words.js";

const BRIEF = 60_000;
const DRAFT = "backlog";
const LAST = "done";
const LISTED = 200;
const BETTER = {
  ...{ cache: 1, input: 0, reasoning: 0, output: 0, steps: -1, tools: 0, errors: -1, blocked: -1, human: -1, compactions: -1, writes: 0, reads: 0 },
  ...{ shipped: 1, resolved: 1, cost: 0, each: -1, cycle: -1, planning: -1, stops: -1 },
  ...{ pulls: 0, accepted: 1, regression: -1, rework: -1, review: -1 },
  ...{ added: 0, removed: 0, net: 0 },
};
export const GROUPS = {
  agent: ["cache", "input", "reasoning", "output", "steps", "tools", "errors", "blocked", "human", "compactions", "writes", "reads"],
  task: ["shipped", "resolved", "cost", "each", "cycle", "planning", "stops"],
  delivery: ["pulls", "accepted", "regression", "rework", "review"],
  code: ["added", "removed", "net"],
};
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
  const from = (column) => (known ? stays.some((stay, at) => stay.column === "working" && stays[at - 1]?.column === column) : null);
  const planned = stays.filter((stay) => stay.column === "planning" && stay.left);
  const lines = (name, own) => Number(card.pull?.[name] ?? card[own]) || 0;
  return {
    squad: squadId(card),
    at: last.at,
    cycle: began === last ? null : last.at - began.at,
    rework: from("review"),
    regression: from(LAST),
    planning: known && planned.length ? planned.reduce((sum, stay) => sum + stay.left - stay.at, 0) : null,
    added: lines("additions", "added"),
    removed: lines("deletions", "removed"),
  };
}

export function failuresOf(cards) {
  const failed = cards.filter((card) => card.state === "failed" && !handStopped(card));
  return failed.map((card) => ({ squad: squadId(card), at: card.items.findLast((item) => item.kind === "error")?.at || card.updatedAt || 0 }));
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

const share = (part, all) => (all ? part / all : null);

function median(all) {
  const known = all.filter((each) => each !== null);
  return known.length ? middle(known.sort((one, two) => one - two)) : null;
}

function shareIn(all, name) {
  const known = all.filter((each) => each[name] !== null);
  return share(known.filter((each) => each[name]).length, known.length);
}

const NOTHING = Object.fromEntries([...GROUPS.agent, "stops", "pulls", "accepted", "review"].map((name) => [name, null]));

export function workOf(work) {
  if (!work) return NOTHING;
  return {
    cache: share(work.cached, work.cacheable),
    input: work.prompt,
    reasoning: work.reasoning,
    output: work.output,
    steps: share(work.steps, work.tasks),
    tools: work.calls,
    errors: share(work.errors, work.calls),
    blocked: share(work.blocked, work.calls),
    human: share(work.touched, work.turns),
    compactions: share(work.compactions, work.tasks),
    writes: share(work.writes, work.tasks),
    reads: share(work.reads, work.tasks),
    stops: Object.values(work.stops).reduce((sum, count) => sum + count, 0),
    pulls: work.opened,
    accepted: share(work.merged, work.merged + work.closed),
    review: median(work.reviews),
  };
}

export function topStop(work) {
  const [first] = Object.entries(work?.stops || {}).sort((one, two) => two[1] - one[1]);
  return first?.[1] ? first[0] : "";
}

export function valuesOf({ deliveries, failures = [] }, span, told, work = null) {
  const all = within(deliveries, span);
  const cost = costIn(told);
  const sum = (name) => all.reduce((total, each) => total + each[name], 0);
  return {
    ...workOf(work),
    shipped: all.length,
    resolved: share(all.length, all.length + within(failures, span).length),
    cost,
    each: cost !== null && all.length ? cost / all.length : null,
    cycle: median(all.map((each) => each.cycle)),
    planning: median(all.map((each) => each.planning)),
    regression: shareIn(all, "regression"),
    rework: shareIn(all, "rework"),
    added: sum("added"),
    removed: sum("removed"),
    net: sum("added") - sum("removed"),
  };
}

function barSum(bar) {
  const costs = Object.values(bar).map(([cost]) => cost);
  const known = costs.filter((cost) => cost !== null);
  return { calls: costs.length, cost: known.length ? known.reduce((sum, cost) => sum + cost, 0) : null };
}

export const priced = (metric) => metric === "cost" || metric === "each";

export const worked = (metric) => metric in NOTHING;

export function seriesOf(metric, edges, tasks, told) {
  const count = Math.max(0, edges.length - 1);
  if (priced(metric) && told?.bars?.length !== count) return null;
  if (worked(metric) && told?.work?.bars?.length !== count) return null;
  return Array.from({ length: count }, (_, at) => valuesOf(tasks, { since: edges[at], until: edges[at + 1] }, told?.bars?.[at] ? barSum(told.bars[at]) : null, told?.work?.bars?.[at])[metric]);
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
    const { shipped, cycle, cost } = valuesOf({ deliveries: deliveries.filter((each) => each.squad === id) }, span, rowIn(told, id));
    const spent = limit > 0 ? costIn(rowIn(month, id)) : null;
    return { id, name: squadName(id, projects), busy: busyIn(inSquad(cards, id)), shipped, cycle, cost, month: spent === null ? null : { limit, spent } };
  });
}
