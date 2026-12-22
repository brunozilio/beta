import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";

fakeDom();
globalThis.localStorage = { getItem: () => null };
const app = `data:text/javascript,${encodeURIComponent("export const calls = []; export const state = { cards: [], may: {}, people: [], docs: {} }; export const card = (id) => state.cards.find((each) => each.id === id); export const render = () => {}; export const open = () => {}; export const api = (...asked) => { calls.push(asked); return new Promise(() => {}); }; export const attempt = (work) => work(); export const toast = () => {};")}`;
registerHooks({ resolve: (name, context, next) => (name === "./app.js" ? { url: app, shortCircuit: true } : next(name, context)) });
const { calls, state } = await import(app);
const { pullDue } = await import("../page/pulls.js");
const { taskStep } = await import("../page/nextstep.js");
const { viewOf } = await import("../page/cardview.js");
const { groupsOf } = await import("../page/groups.js");
const { inboxOf } = await import("../page/waiting.js");
const { agentBusy } = await import("../page/stopping.js");
const { detailOf } = await import("../page/inboxitem.js");
const { createPullBlock } = await import("../page/pullblock.js");

const may = { approve: true, drive: true };
const who = { me: "ana", may };
const result = { id: "r", kind: "result", text: "Done", at: 5 };
const built = (more = {}) => ({ id: "c", title: "Ship", column: "working", state: "idle", planState: "accepted", worktree: "/w", trees: [{ name: "api", pull: null }], added: 3, removed: 1, pull: null, owner: { id: "ana" }, items: [{ id: "v", kind: "verdict", approved: true }, result, { id: "n", kind: "note", text: "x" }], ...more });

test("work done in Build with no pull request is due one, and nothing else is", () => {
  assert.equal(pullDue(built()), true);
  for (const other of [
    { state: "running" },
    { state: "failed" },
    { column: "review" },
    { planState: "none" },
    { due: { id: "d" } },
    { starting: { text: "go" } },
    { trees: [] },
    { trees: [{ name: "api", pull: { number: 1, state: "OPEN" } }] },
    { added: 0, removed: 0 },
    { jobs: [{ state: "running" }] },
    { items: [result, { id: "u", kind: "user", text: "more" }] },
    { items: [result, { id: "e", kind: "error", text: "no" }] },
  ])
    assert.equal(pullDue(built(other)), false, JSON.stringify(other));
});

test("it needs the person everywhere: the next step, the card, the list and the inbox", () => {
  const card = built();
  assert.equal(taskStep(card, { may }), "pull");
  assert.equal(taskStep(card, { may: { approve: true, drive: false } }), "");
  const view = viewOf(card, who);
  assert.deepEqual([view.needs, view.lead], [true, "Open pull request"]);
  assert.deepEqual(groupsOf([card], who).map((group) => group.id), ["need"]);
  assert.equal(viewOf(card, { ...who, me: "bia" }).needs, false);
  const [item] = inboxOf([card], { ...who, marks: null, now: 9 }).open;
  assert.deepEqual([item.key, item.at], ["c:pull:r", 5]);
  state.may = may;
  const shown = detailOf(item, { settle: (run) => run(), snooze: () => {} }).filter(Boolean);
  const main = shown.flatMap((each) => each.querySelectorAll?.(".primary") || []);
  assert.deepEqual(main.map((each) => each.textContent), ["Open pull request"]);
});

test("while the board finishes a turn or starts one the task is at work", () => {
  for (const more of [{ due: { id: "d" } }, { starting: { text: "go" } }]) {
    const card = built(more);
    assert.equal(viewOf(card, who).kind, "work");
    assert.equal(agentBusy(card), "Wait for the agent to finish");
    assert.deepEqual(groupsOf([card], who).map((group) => group.id), ["work"]);
  }
});

test("the block of the pull request offers to open it on the task, once, and not in the review, which has its own", () => {
  state.cards = [built()];
  state.may = may;
  const block = createPullBlock({ id: "c", opens: true });
  block.update();
  assert.equal(block.element.hidden, false);
  assert.equal(block.element.textContent, "Open pull request");
  const button = block.element.querySelector(".primary");
  button.click();
  assert.deepEqual(calls.at(-1), ["POST", "/api/cards/c/deliver"]);
  assert.equal(block.element.textContent, "Opening…");
  const review = createPullBlock({ id: "c" });
  review.update();
  assert.equal(review.element.hidden, true);
});
