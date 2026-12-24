import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";

fakeDom();
globalThis.localStorage = { getItem: () => null };
const app = `data:text/javascript,${encodeURIComponent("export const calls = []; export const state = { cards: [], may: {}, people: [], docs: {} }; export const mayOn = () => state.may || {}; export const card = (id) => state.cards.find((each) => each.id === id); export const render = () => {}; export const open = () => {}; export const api = (...asked) => { calls.push(asked); return new Promise(() => {}); }; export const attempt = (work) => work(); export const toast = () => {};")}`;
registerHooks({ resolve: (name, context, next) => (name === "./app.js" ? { url: app, shortCircuit: true } : next(name, context)) });
const { calls, state } = await import(app);
const { goes, pullNext } = await import("../page/pulls.js");
const { readyRow } = await import("../page/prrows.js");
const { reachOf, stagesOf } = await import("../page/stages.js");
const { taskActions } = await import("../page/taskmenu.js");
const { taskStep } = await import("../page/nextstep.js");
const { viewOf } = await import("../page/cardview.js");
const { groupsOf } = await import("../page/groups.js");
const { inboxOf } = await import("../page/waiting.js");
const { agentBusy } = await import("../page/stopping.js");
const { detailOf } = await import("../page/inboxitem.js");
const { createPullBlock } = await import("../page/pullblock.js");

state.me = { id: "ana" };
const may = { approve: true, drive: true };
const who = { me: "ana", may };
const PRINT = { print: "p" };
const DONE = { print: "p", done: "p" };
const built = (more = {}) => ({ id: "c", title: "Ship", column: "review", state: "idle", planState: "accepted", worktree: "/w", trees: [{ name: "api", pull: null }], added: 3, removed: 1, pull: null, gate: PRINT, owner: { id: "ana" }, updatedAt: 5, items: [{ id: "v", kind: "verdict", approved: true }, { id: "r", kind: "result", text: "Done", at: 5 }], ...more });
const failed = (more = {}) => built({ gate: { ...DONE, failed: "git push failed" }, ...more });
const stage = (card) => stagesOf(card)[reachOf(card)];
const steps = (card) => stage(card).steps.map((each) => [each.name, each.state]);

test("the task says its pull request is opening from the press on, and what it was again if that is refused", () => {
  goes("c", true);
  assert.equal(pullNext(built()), "opening");
  assert.equal(pullNext(built({ id: "other" })), "review");
  goes("c", false);
  assert.equal(pullNext(built()), "review");
});

test("work that is built waits in Review with no pull request, and only the end of the review opens one", () => {
  assert.equal(pullNext(built()), "review");
  assert.equal(pullNext(built(), { done: 2, all: 2 }), "review");
  assert.equal(pullNext(built({ opinion: { state: "running" } })), "reading");
  assert.equal(pullNext(built({ gate: { print: "" } })), "busy");
  assert.equal(pullNext(built({ state: "running" })), "busy");
  assert.equal(pullNext(built({ gate: DONE })), "opening");
  assert.equal(pullNext(built({ opinion: { state: "done", print: "p", findings: [] } })), "opening");
  assert.equal(pullNext(failed()), "reopen");
  assert.equal(pullNext(built({ gate: { print: "new", done: "p", failed: "x" } })), "review");
  assert.equal(pullNext(failed({ pull: { number: 1, state: "OPEN", checks: "passing" }, trees: [{ name: "api", pull: { number: 1, state: "OPEN", checks: "passing" } }, { name: "web", pull: null }] })), "reopen");
  for (const other of [{ gate: null }, { column: "working" }]) assert.equal(pullNext(built(other)), "");
});

test("the stages go from the review to the pull request", () => {
  assert.deepEqual([stage(built()).id, steps(built())], ["review", [["Review clusters", "need"]]]);
  const opening = built({ gate: DONE });
  assert.deepEqual([stage(opening).id, steps(opening)], ["shipped", [["Pull request", "work"], ["Merge", "todo"]]]);
  assert.deepEqual([stage(failed()).id, steps(failed())], ["shipped", [["Pull request", "fail"], ["Merge", "todo"]]]);
});

test("the review needs the person everywhere before there is a pull request", () => {
  const card = built();
  assert.equal(taskStep(card, { may }), "review");
  const view = viewOf(card, who);
  assert.deepEqual([view.needs, view.lead, view.why], [true, "Review the changes", "Review +3 −1"]);
  assert.deepEqual(groupsOf([card], who).map((group) => group.id), ["need"]);
  assert.equal(viewOf(card, { ...who, me: "bia" }).needs, false);
  assert.deepEqual(inboxOf([card], { ...who, marks: null, now: 9 }).open.map((item) => item.key), ["c:review:p"]);
  assert.equal(readyRow(card).textContent, "Changes ready");
  const opening = built({ gate: DONE });
  assert.deepEqual([viewOf(opening, who).kind, viewOf(opening, who).lead], ["work", "Opening…"]);
  assert.deepEqual(inboxOf([opening], { ...who, marks: null, now: 9 }).open, []);
  assert.equal(readyRow(opening).textContent, "Opening…");
});

test("a pull request that could not be opened says so in Ship and is tried again", () => {
  const card = failed();
  assert.equal(taskStep(card, { may }), "reopen");
  assert.equal(taskStep(card, { may: { approve: true, drive: false } }), "");
  assert.deepEqual([viewOf(card, who).needs, viewOf(card, who).lead], [true, "Pull request not opened"]);
  assert.equal(readyRow(card).textContent, "Pull request not opened");
  const [item] = inboxOf([card], { ...who, marks: null, now: 9 }).open;
  assert.equal(item.key, "c:pull:p");
  state.may = may;
  const shown = detailOf(item, { settle: (run) => run(), snooze: () => {} }).filter(Boolean);
  const main = shown.flatMap((each) => each.querySelectorAll?.(".primary") || []);
  assert.deepEqual(main.map((each) => each.textContent), ["Try again"]);
});

test("opening it without a review stays in the menu, and never as a button of the review", () => {
  state.may = may;
  state.cards = [built()];
  assert.ok(taskActions("c").flatMap((group) => group.items).some((item) => item.label === "Open pull request"));
  const block = createPullBlock({ id: "c", onReview: () => {} });
  block.update();
  assert.deepEqual(block.element.querySelectorAll(".btn").map((each) => each.textContent), ["Review"]);
  assert.equal(block.skip(), null);
  const review = createPullBlock({ id: "c" });
  review.update();
  assert.equal(review.element.hidden, true);
});

test("while the board finishes a turn or starts one the task is at work", () => {
  for (const more of [{ due: { id: "d" } }, { starting: { text: "go" } }]) {
    const card = built({ column: "working", gate: null, ...more });
    assert.equal(viewOf(card, who).kind, "work");
    assert.equal(agentBusy(card), "Wait for the agent to finish");
    assert.deepEqual(groupsOf([card], who).map((group) => group.id), ["work"]);
  }
});

test("the block says it is opening, or why it could not with one button to try again", () => {
  state.may = may;
  state.cards = [built({ gate: DONE })];
  const block = createPullBlock({ id: "c" });
  block.update();
  assert.deepEqual([block.element.hidden, block.element.textContent], [false, "CommitPushCreate PR"]);
  state.cards = [failed()];
  block.update();
  assert.equal(block.element.textContent, "git push failedTry again");
  const held = createPullBlock({ id: "c" });
  held.update();
  held.element.querySelector(".primary").click();
  assert.deepEqual(calls.at(-1), ["POST", "/api/cards/c/deliver"]);
  assert.match(held.element.textContent, /CommitPushCreate PR$/);
});
