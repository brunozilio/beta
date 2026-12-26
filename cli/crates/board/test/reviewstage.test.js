import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";

fakeDom();
globalThis.localStorage = { getItem: () => null };
const app = `data:text/javascript,${encodeURIComponent("export const state = { cards: [], may: {}, people: [], docs: {} }; export const mayOn = () => state.may || {}; export const card = (id) => state.cards.find((each) => each.id === id); export const render = () => {}; export const open = () => {}; export const api = () => {}; export const attempt = () => {}; export const toast = () => {};")}`;
registerHooks({ resolve: (name, context, next) => (name === "./app.js" ? { url: app, shortCircuit: true } : next(name, context)) });
const { state } = await import(app);
const { inReview, pullNext } = await import("../page/pulls.js");
const { reachOf, stagesOf, toneOf } = await import("../page/stages.js");
const { viewOf } = await import("../page/cardview.js");
const { groupsOf } = await import("../page/groups.js");
const { inboxOf } = await import("../page/waiting.js");
const { metaOf } = await import("../page/inboxitem.js");
const { taskStep } = await import("../page/nextstep.js");
const { createPullBlock } = await import("../page/pullblock.js");

const may = { approve: true, drive: true };
const who = { me: "ana", may };
const found = (...states) => states.map((each, at) => ({ id: `f${at}`, state: each, title: "x", path: "a.ts", line: 1 }));
const read = (more = {}) => ({ id: "o1", state: "done", model: "b:one", print: "p", skipped: [], left: 0, findings: [], ...more });
const card = (more = {}) => ({ id: "c", title: "Ship", column: "review", state: "idle", planState: "accepted", worktree: "/w", owner: { id: "ana" }, updatedAt: 5, gate: { print: "p" }, items: [{ id: "v", kind: "verdict", approved: true }, { id: "p", kind: "pull", event: "opened", by: { id: "ana" } }], pull: { number: 7, state: "OPEN", mergeable: "MERGEABLE", checks: "passing", additions: 3, deletions: 1 }, ...more });
const stage = (each) => stagesOf(each)[reachOf(each)];
const steps = (each) => stage(each).steps.map((one) => [one.name, one.state]);

test("an opened pull request leaves the task in Review until somebody or a clean reading ends it", () => {
  const open = card();
  assert.equal(stage(open).id, "review");
  assert.deepEqual(steps(open), [["Open pull request", "done"], ["Review clusters", "need"], ["Approve", "todo"]]);
  assert.equal(pullNext(open), "review");
  for (const over of [card({ gate: { print: "p", done: "p" } }), card({ opinion: read() }), card({ opinion: read({ findings: found("ignored") }) }), card({ pull: { ...open.pull, reviews: [{ by: "bia", state: "APPROVED" }] } })]) {
    assert.equal(stage(over).id, "shipped");
    assert.equal(pullNext(over), "merge");
  }
});

test("what was read of other changes, in part or with a finding ends nothing", () => {
  for (const more of [{ opinion: read({ print: "old" }) }, { opinion: read({ skipped: ["b.ts"] }) }, { opinion: read({ left: 1 }) }, { opinion: read({ findings: found("ignored", "open") }) }, { opinion: read({ findings: found("sent") }) }, { opinion: read({ state: "failed" }) }, { gate: { print: "p", done: "old" } }, { gate: { print: "", done: "" }, opinion: read({ print: "" }) }]) assert.equal(inReview(card(more)), true, JSON.stringify(more));
});

test("a task delivered before this stays in Ship", () => {
  const older = card({ gate: undefined });
  assert.equal(stage(older).id, "shipped");
  assert.equal(pullNext(older), "merge");
});

test("a task back in development after its merge shows nothing of the former delivery as done", () => {
  const pulled = (id, event, more = {}) => ({ id, kind: "pull", event, ...more });
  const former = [{ id: "v", kind: "verdict", approved: true }, pulled("o", "opened"), pulled("m", "merged"), pulled("d", "deployed", { environment: "production" }), { id: "u", kind: "user" }, { id: "b", kind: "note" }];
  const back = (more = {}) => card({ column: "working", state: "running", lap: "b", pull: null, gate: { print: "p", done: "p" }, opinion: read(), items: former, ...more });
  assert.equal(stage(back()).id, "build");
  const [review, ship] = stagesOf(back()).slice(-2);
  assert.deepEqual(review.steps.map((one) => [one.name, one.state]), [["Review clusters", "todo"]]);
  assert.deepEqual(ship.steps.map((one) => [one.name, one.state]), [["Merge", "todo"]]);
  const again = back({ column: "done", state: "idle", pull: { number: 8, state: "MERGED" }, items: [...former, pulled("o2", "opened"), pulled("m2", "merged")] });
  assert.deepEqual(stagesOf(again).at(-1).steps.map((one) => [one.name, one.state, one.item]), [["Merge", "done", "m2"]]);
});

test("while a model reads the task is at work everywhere and waits on nobody", () => {
  const each = card({ opinion: { id: "o2", state: "running", model: "b:one" } });
  assert.deepEqual([viewOf(each, who).kind, viewOf(each, who).lead], ["work", "Reading the changes…"]);
  const parted = { ...each, opinion: { ...each.opinion, part: 2, parts: 3 } };
  assert.equal(viewOf(parted, who).lead, "Reading part 2 of 3…");
  assert.deepEqual(groupsOf([each], who).map((group) => group.id), ["work"]);
  assert.equal(toneOf(each, stage(each)), "work");
  assert.deepEqual(steps(each)[1], ["Second opinion", "work"]);
  assert.deepEqual(inboxOf([each], { ...who, marks: null, now: 9 }).open, []);
  assert.equal(taskStep(each, { may }), "");
});

test("findings and a failed reading wait for the person in Review, each new reading as a new item", () => {
  const doubted = card({ opinion: read({ findings: found("open", "open", "ignored") }) });
  assert.deepEqual([viewOf(doubted, who).needs, viewOf(doubted, who).lead], [true, "2 findings"]);
  assert.deepEqual(steps(doubted)[1], ["Second opinion", "need"]);
  assert.equal(taskStep(doubted, { may }), "review");
  assert.deepEqual(inboxOf([doubted], { ...who, marks: null, now: 9 }).open.map((item) => item.key), ["c:review:7:o1"]);
  assert.equal(metaOf({ kind: "review", card: doubted }), "2 findings");
  assert.equal(metaOf({ kind: "review", card: card() }), "Changes ready");
  const failed = card({ opinion: read({ state: "failed", error: "no key" }) });
  assert.equal(viewOf(failed, who).lead, "Reading failed");
  assert.deepEqual(steps(failed)[1], ["Second opinion", "fail"]);
});

test("Merge stays at hand in Review, never as its main action", () => {
  state.may = may;
  for (const [more, main] of [[{}, ["Review"]], [{ opinion: { id: "o", state: "running" } }, []], [{ gate: { print: "p", done: "p" } }, ["Merge"]]]) {
    state.cards = [card(more)];
    const block = createPullBlock({ id: "c", onReview: () => {} });
    block.update();
    assert.deepEqual(block.element.querySelectorAll(".primary").map((each) => each.textContent), main);
    assert.equal(block.element.querySelectorAll(".pl-merge").length, 1);
  }
  state.cards = [card({ gate: undefined, items: [] })];
  const older = createPullBlock({ id: "c", onReview: () => {} });
  older.update();
  assert.equal(older.element.querySelectorAll(".pl-merge").length, 0);
});

test("the task tells the reading and what it found in its stages and its timeline, beside the files", async () => {
  const { navOf } = await import("../page/stagenav.js");
  const { stepRow } = await import("../page/stepper.js");
  const { readyRow } = await import("../page/prrows.js");
  const diff = "diff --git a/a.ts b/a.ts\n--- a/a.ts\n+++ b/a.ts\n@@ -1 +1 @@\n-a\n+b\n";
  const { parse } = await import("../page/patch.js");
  const files = parse(diff);
  const reading = { files, clusters: [], picked: -1, current: "", viewed: () => false, counted: () => ({ done: 0, all: 1 }) };
  const listed = (each) => navOf({ card: each, doc: { diff, stage: -1, picked: "" }, look: "activity", reading }).find((one) => one.id === "review").steps.map((one) => [one.name, one.state]);
  const running = card({ opinion: { id: "o", state: "running" } });
  assert.deepEqual(listed(running), [["Second opinion", "work"], ["a.ts", "todo"]]);
  assert.deepEqual(listed(card()), [["a.ts", "todo"]]);
  const alone = navOf({ card: card({ opinion: { id: "o", state: "running", model: "openai:gpt-5.4", by: { id: "server" } } }), doc: { diff, stage: -1, picked: "" }, look: "activity", reading }).find((one) => one.id === "review").steps[0];
  assert.deepEqual([alone.name, alone.brand], ["gpt-5.4", "openai"]);
  assert.equal(stepRow(alone).children[0].children.length, 3);
  assert.equal(readyRow(running).textContent, "Reading the changes…");
  assert.equal(readyRow(card({ opinion: read({ findings: found("open") }) })), null);
  assert.equal(readyRow(card()).textContent, "Changes ready");
});

test("in the review itself Merge is handed over to stand after the review's own step", () => {
  state.may = may;
  state.cards = [card()];
  const block = createPullBlock({ id: "c" });
  block.update();
  assert.equal(block.element.querySelectorAll(".pl-merge").length, 0);
  assert.equal(block.skip().querySelectorAll(".ghost").length, 2);
  state.cards = [card({ gate: { print: "p", done: "p" } })];
  block.update();
  assert.equal(block.skip(), null);
  assert.equal(block.element.querySelectorAll(".primary").length, 1);
});

test("a pull request left with no changes asks to be closed instead of reviewed", async () => {
  const { navOf } = await import("../page/stagenav.js");
  const { readyRow } = await import("../page/prrows.js");
  const pull = { ...card().pull, additions: 0, deletions: 0, files: 0 };
  const reading = { files: [], clusters: [], picked: -1, current: "", viewed: () => false, counted: () => ({ done: 0, all: 0 }) };
  for (const more of [{}, { gate: { print: "p", done: "p" } }, { gate: undefined }, { pull: { ...pull, checks: "pending" } }, { pull: { ...pull, checks: "failing" } }]) {
    const empty = card({ pull, ...more });
    assert.equal(stage(empty).id, "review");
    assert.deepEqual(steps(empty), [["Open pull request", "done"], ["No changes to deliver", "need"]]);
    assert.deepEqual(stagesOf(empty).at(-1).steps, []);
    assert.equal(pullNext(empty), "close");
    assert.equal(taskStep(empty, { may }), "close");
    assert.deepEqual([viewOf(empty, who).needs, viewOf(empty, who).lead], [true, "No changes to deliver"]);
    const [item] = inboxOf([empty], { ...who, marks: null, now: 9 }).open;
    assert.deepEqual([item.key, metaOf(item)], ["c:close:7", "No changes to deliver"]);
    state.may = may;
    state.cards = [empty];
    const block = createPullBlock({ id: "c", onReview: () => {} });
    block.update();
    assert.deepEqual(block.element.querySelectorAll(".primary").map((each) => each.textContent), ["Close pull request"]);
    assert.equal(block.element.querySelectorAll(".pl-merge").length, 0);
  }
  const listed = navOf({ card: card({ pull }), doc: { diff: "", stage: -1, picked: "" }, look: "activity", reading }).find((one) => one.id === "review").steps;
  assert.deepEqual(listed.map((one) => one.name), ["Open pull request", "No changes to deliver"]);
  let closed = 0;
  readyRow(card({ pull }), { close: () => (closed += 1) }).querySelectorAll(".primary")[0].click();
  assert.equal(closed, 1);
  assert.equal(pullNext(card({ pull, state: "running" })), "busy");
});

test("only a pull request GitHub says changes no file is taken as empty, and every one still open", () => {
  const pull = { ...card().pull, additions: 0, deletions: 0 };
  for (const files of [undefined, null, 2]) assert.equal(pullNext(card({ pull: { ...pull, files } })), "review");
  const trees = (...files) => files.map((each, at) => ({ name: `r${at}`, pull: { ...pull, number: at + 1, files: each } }));
  assert.equal(pullNext(card({ trees: trees(0, 3) })), "review");
  assert.equal(pullNext(card({ trees: trees(0, 0) })), "close");
});

test("a task whose empty pull request was closed shows neither a review nor a merge", () => {
  const over = card({ column: "done", pull: { ...card().pull, state: "CLOSED", files: 0 } });
  const [review, ship] = stagesOf(over).slice(-2);
  assert.deepEqual(review.steps.map((one) => [one.name, one.state]), [["Open pull request", "done"], ["No changes to deliver", "done"]]);
  assert.deepEqual(ship.steps, []);
});
