import assert from "node:assert/strict";
import { test } from "node:test";
import { attentionOf, busyIn, changeOf, deliveriesOf, failuresOf, flowOf, inSquad, seriesOf, squadsOf, valuesOf } from "../page/dashview.js";
import { beforeOf, costPath, dashHash, readDash, spanOf } from "../page/dashquery.js";
import { usualOf } from "../page/stays.js";
import { fakeDom } from "./fakedom.js";

fakeDom();
const at = (cards) => ({ usual: usualOf(cards, NOW), deliveries: deliveriesOf(cards), now: NOW });

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const day = (date, hour = 0) => new Date(2026, 11, date, hour).getTime();
const NOW = day(23, 15);

const card = (id, more = {}) => ({ id, title: id, column: "working", state: "idle", items: [], project: "pay", owner: { id: "ana", name: "Ana Souza" }, createdAt: day(1), updatedAt: day(22), ...more });

function passed(...steps) {
  return steps.map(([column, at], index) => ({ column, at, ...(steps[index + 1] ? { left: steps[index + 1][1] } : {}) }));
}

const shipped = (id, steps, more = {}) => card(id, { column: "done", createdAt: steps[0][1], stays: passed(...steps), ...more });
const plain = shipped("plain", [["backlog", day(20, 8)], ["planning", day(20, 9)], ["working", day(20, 10)], ["review", day(20, 12)], ["done", day(20, 13)]]);
const back = shipped("back", [["planning", day(21, 8)], ["working", day(21, 9)], ["review", day(21, 10)], ["working", day(21, 11)], ["review", day(21, 15)], ["done", day(21, 16)]], { project: "shop" });

test("a delivery is dated and timed from the first time it left the brief", () => {
  const [one] = deliveriesOf([plain]);
  assert.deepEqual([one.at, one.cycle, one.rework, one.planning], [day(20, 13), 4 * HOUR, false, HOUR]);
});

test("a task that went back from the review to the build is a delivery that came back", () => {
  const [one] = deliveriesOf([back]);
  assert.deepEqual([one.cycle, one.rework, one.regression], [8 * HOUR, true, false]);
});

test("a task reopened after it shipped counts once, on its first date, and not while it is open", () => {
  const steps = [["planning", day(18, 8)], ["done", day(18, 10)], ["working", day(20, 9)], ["done", day(20, 11)]];
  const [one, ...rest] = deliveriesOf([shipped("again", steps)]);
  assert.deepEqual([one.at, one.cycle, one.regression, rest.length], [day(18, 10), 2 * HOUR, true, 0]);
  assert.deepEqual(deliveriesOf([card("open", { createdAt: day(18, 8), stays: passed(...steps.slice(0, 3)) })]), []);
});

test("an old task with half a record is a delivery with no time and no answer on coming back, and one with no date is none", () => {
  const half = card("half", { column: "done", stays: passed(["done", day(20, 9)]) });
  const cut = shipped("cut", Array.from({ length: 20 }, (_, at) => [at % 2 ? "done" : "working", day(1, 0) + at * HOUR]), { createdAt: day(1, 0) - 2 * HOUR });
  assert.deepEqual(deliveriesOf([half]).map((each) => [each.at, each.cycle, each.rework]), [[day(20, 9), null, null]]);
  assert.deepEqual(deliveriesOf([cut]).map((each) => [each.cycle, each.regression]), [[null, null]]);
  assert.deepEqual(deliveriesOf([card("none", { column: "done" })]), []);
  assert.equal(deliveriesOf([shipped("direct", [["backlog", day(20, 8)], ["done", day(20, 9)]])])[0].cycle, null);
});

test("a record that is full is whole when it still begins with the task, and not when what followed may be gone", () => {
  const turns = (first, rest) => [[first, day(1, 0)], ...Array.from({ length: 19 }, (_, at) => [rest[at % rest.length], day(1, 1) + at * HOUR])];
  const told = (steps, more) => deliveriesOf([shipped("full", steps, more)]).map((each) => [each.cycle, each.regression])[0];
  const full = turns("planning", ["done", "working"]);
  assert.deepEqual([full.length, full.at(-1)[0]], [20, "done"]);
  assert.deepEqual(told(full), [HOUR, true]);
  assert.deepEqual(told(full, { createdAt: day(1, 0) - HOUR }), [null, null]);
  assert.deepEqual(told(turns("backlog", ["done", "working"]), { createdAt: day(1, 0) - HOUR, source: "jira" }), [null, null]);
  assert.deepEqual(told(turns("done", ["working", "review", "working", "done", "planning"])), [null, null]);
});

test("an old task sent back to the brief has half a record, and one brought from the tracker a whole one", () => {
  const steps = [["backlog", day(20, 8)], ["working", day(20, 9)], ["done", day(20, 11)]];
  const known = (more) => deliveriesOf([shipped("a", steps, { createdAt: day(1), ...more })])[0].cycle;
  assert.deepEqual([known({ source: "local" }), known({ source: "jira" })], [null, 2 * HOUR]);
});

test("the figures of a period are its own deliveries, and an unknown price is never a zero", () => {
  const all = { deliveries: deliveriesOf([plain, back]), failures: failuresOf([card("f", { state: "failed", items: [{ kind: "error", at: day(21, 9) }] })]) };
  const named = ({ shipped, cycle, rework, cost, each }) => ({ shipped, cycle, rework, cost, each });
  const told = { calls: 3, cost: 9 };
  assert.deepEqual(named(valuesOf(all, {}, told)), { shipped: 2, cycle: 6 * HOUR, rework: 0.5, cost: 9, each: 4.5 });
  assert.deepEqual(named(valuesOf(all, { since: day(21), until: day(22) }, told)), { shipped: 1, cycle: 8 * HOUR, rework: 1, cost: 9, each: 9 });
  assert.deepEqual(named(valuesOf(all, { since: day(22) }, told)), { shipped: 0, cycle: null, rework: null, cost: 9, each: null });
  assert.deepEqual(named(valuesOf(all, {}, { calls: 2, cost: null })), { shipped: 2, cycle: 6 * HOUR, rework: 0.5, cost: null, each: null });
  assert.equal(valuesOf(all, {}, { calls: 0, cost: null }).cost, 0);
  assert.equal(valuesOf(all, {}, null).cost, null);
  assert.equal(valuesOf(all, {}, null).resolved, 2 / 3);
  assert.equal(valuesOf(all, { since: day(22) }, null).resolved, null);
});

test("each day has its own bar, a day with no delivery has no time, and a day with no known price has none", () => {
  const edges = [day(20), day(21), day(22), day(23)];
  const bars = [{ a: [2, 1], b: [null, 1] }, { a: [null, 5] }, {}];
  const series = (id) => seriesOf(id, edges, { deliveries: deliveriesOf([plain, back]) }, { bars });
  assert.deepEqual(series("shipped"), [1, 1, 0]);
  assert.deepEqual(series("cycle"), [4 * HOUR, 8 * HOUR, null]);
  assert.deepEqual(series("rework"), [0, 1, null]);
  assert.deepEqual(series("cost"), [2, null, 0]);
  assert.deepEqual(series("each"), [2, null, null]);
  assert.equal(seriesOf("cost", edges, { deliveries: [] }, { bars: [{}] }), null);
  assert.equal(seriesOf("each", edges, { deliveries: [] }, null), null);
  assert.equal(seriesOf("cache", edges, { deliveries: [] }, { bars }), null);
  assert.deepEqual(seriesOf("shipped", edges, { deliveries: [] }, null), [0, 0, 0]);
});

test("a change is good or bad by what the figure means, and none when a side is unknown", () => {
  assert.deepEqual(changeOf("shipped", 34, 28), { by: 6, tone: "good" });
  assert.deepEqual(changeOf("cycle", 5, 6), { by: -1, tone: "good" });
  assert.deepEqual(changeOf("rework", 0.5, 0.25), { by: 0.25, tone: "bad" });
  assert.deepEqual(changeOf("cost", 9, 5), { by: 4, tone: "" });
  assert.deepEqual(changeOf("each", 5, 5), { by: 0, tone: "" });
  assert.equal(changeOf("cycle", null, 5), null);
  assert.equal(changeOf("cost", 5, null), null);
});

const asks = { state: "waiting", planState: "pending", column: "planning", items: [{ kind: "plan", id: "p", at: NOW - 48 * MINUTE }] };
const failed = { state: "failed", items: [{ kind: "error", id: "e", text: "boom", at: NOW - 2 * HOUR }] };

test("each stage counts what runs, waits, queues and failed, seen by the owner of the task", () => {
  const cards = [card("draft", { column: "backlog" }), card("asks", asks), card("theirs", { ...asks, owner: { id: "bia" } }), card("nobody", { ...asks, owner: null }), card("runs", { state: "running" }), card("line", { lane: { place: 1 } }), card("failed", failed), card("rests")];
  cards.push(shipped("now", [["planning", day(23, 9)], ["done", day(23, 10)]]), shipped("before", [["planning", day(22, 9)], ["done", day(22, 10)]]));
  const { stages, today, yesterday } = flowOf(cards, at(cards));
  assert.deepEqual(stages.map((each) => [each.id, each.count]), [["backlog", 1], ["planning", 3], ["working", 4], ["review", 0]]);
  assert.deepEqual(stages[1].parts, { work: 0, need: 3, line: 0, fail: 0, rest: 0 });
  assert.deepEqual(stages[2].parts, { work: 1, need: 0, line: 1, fail: 1, rest: 1 });
  assert.deepEqual([today, yesterday], [1, 1]);
});

test("the slowest stage stands out once two have a usual time", () => {
  const pass = (column, minutes) => Array.from({ length: 5 }, (_, at) => card(`${column}${at}`, { stays: [{ column, at: NOW - (minutes + 10) * MINUTE, left: NOW - 10 * MINUTE }] }));
  const slow = (cards) => flowOf(cards, at(cards)).stages.map((each) => [each.usual, each.slow]);
  assert.deepEqual(slow(pass("review", 60)), [[null, false], [null, false], [null, false], [60 * MINUTE, false]]);
  assert.deepEqual(slow([...pass("review", 60), ...pass("working", 30), ...pass("backlog", 900)]), [[null, false], [null, false], [30 * MINUTE, false], [60 * MINUTE, true]]);
});

test("what needs attention lists the failures, then what is late, then what waits the longest, and never a draft", () => {
  const passes = Array.from({ length: 5 }, (_, at) => card(`p${at}`, { state: "running", stays: [{ column: "review", at: NOW - 40 * MINUTE, left: NOW - 10 * MINUTE }] }));
  const late = card("late", { column: "review", stays: [{ column: "review", at: NOW - 7 * HOUR }] });
  const newer = card("newer", { ...asks, items: [{ ...asks.items[0], at: NOW - 5 * MINUTE }] });
  const old = card("old", { column: "backlog", stays: [{ column: "backlog", at: NOW - 900 * HOUR }] });
  const cards = [...passes, newer, card("asks", asks), late, card("failed", failed), old, plain];
  const found = attentionOf(cards, at(cards));
  assert.deepEqual(found.map((each) => [each.card.id, each.kind, each.spent]), [["failed", "fail", 2 * HOUR], ["late", "late", 7 * HOUR], ["asks", "need", 48 * MINUTE], ["newer", "need", 5 * MINUTE]]);
});

test("a squad keeps its tasks, and a task with no squad or a deleted one has a place of its own", () => {
  const cards = [card("a"), card("b", { project: "" }), card("c", { project: "gone" }), card("d", { column: "backlog" })];
  const ids = (squad) => inSquad(cards, squad).map((each) => each.id);
  assert.deepEqual([ids(""), ids("pay"), ids("-"), ids("gone")], [["a", "b", "c", "d"], ["a", "d"], ["b"], ["c"]]);
  assert.equal(busyIn(cards), 3);
});

test("each squad has its figures and its limit, and those with no name show only when they hold something", () => {
  const projects = [{ id: "pay", name: "Payments", limit: 500 }, { id: "shop", name: "Shop" }];
  const cards = [card("a"), plain, back, card("c", { project: "gone" })];
  const told = { whole: true, squad: [{ id: "pay", calls: 2, cost: 12 }, { id: "shop", calls: 1, cost: null }, { id: "-", calls: 1, cost: 3 }] };
  const month = { whole: true, squad: [{ id: "pay", calls: 9, cost: 420 }] };
  const { deliveries } = at(cards);
  const all = squadsOf(cards, projects, { deliveries, span: {}, told, month });
  assert.deepEqual(all.map((each) => [each.id, each.name, each.busy, each.shipped, each.cycle, each.cost]), [["pay", "Payments", 1, 1, 4 * HOUR, 12], ["shop", "Shop", 0, 1, 8 * HOUR, null], ["-", "No squad", 0, 0, null, 3], ["gone", "Deleted squad", 1, 0, null, 0]]);
  assert.deepEqual(all.map((each) => each.month), [{ limit: 500, spent: 420 }, null, null, null]);
  for (const partial of [null, { whole: false, squad: [] }]) {
    const waiting = squadsOf([plain], projects, { deliveries, span: { until: 0 }, told: partial, month: partial });
    assert.deepEqual(waiting.map((each) => [each.id, each.cost, each.month]), [["pay", null, null], ["shop", null, null]]);
  }
});

test("the filters live in the address and come back from it, a wrong one left out", () => {
  const filter = readDash("#/dashboard?squad=pay&when=30&day=2026-12-20&show=cost");
  assert.deepEqual(filter, { squad: "pay", when: "30", day: "2026-12-20", show: "cost" });
  assert.deepEqual(readDash(dashHash(filter)), filter);
  assert.deepEqual(readDash("#/dashboard?when=soon&day=x&show=people"), { squad: "", when: "7", day: "", show: "cache" });
  assert.equal(dashHash(readDash("#/dashboard")), "#/dashboard");
});

test("a period is compared with as long a time just before it, up to the same hour", () => {
  const at = (hash, edges = []) => beforeOf(spanOf(readDash(hash), edges, NOW), NOW);
  assert.deepEqual(at("#/dashboard"), { since: day(10), until: day(16, 15), days: 7 });
  assert.deepEqual(at("#/dashboard?when=today"), { since: day(22), until: day(22, 15), days: 1 });
  assert.deepEqual(at("#/dashboard?when=2026-12-10_2026-12-12"), { since: day(7), until: day(10), days: 3 });
  assert.deepEqual(at("#/dashboard?day=2026-12-20", [day(19), day(20), day(21)]), { since: day(19), until: day(20), days: 1 });
  assert.equal(at("#/dashboard?when=all"), null);
  assert.equal(at("#/dashboard?when=_2026-12-12"), null);
  assert.equal(at("#/dashboard?when=2027-01-05_"), null);
});

test("the cost is asked for tasks only, for a squad and a time", () => {
  assert.equal(costPath("", {}), "/api/usage?tasks=1");
  assert.equal(costPath("pay", { since: 5, until: 9 }, [1, 2]), "/api/usage?tasks=1&squad=pay&since=5&until=9&edges=1%2C2");
  assert.equal(costPath("", {}, [], true), "/api/usage?tasks=1&work=1");
});
