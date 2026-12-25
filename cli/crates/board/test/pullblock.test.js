import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";

fakeDom();
globalThis.localStorage = { getItem: () => null };
const app = `data:text/javascript,${encodeURIComponent("export const state = { cards: [], may: {}, people: [], docs: {} }; export const mayOn = () => state.may || {}; export const card = (id) => state.cards.find((each) => each.id === id); export const render = () => {}; export const api = () => {}; export const attempt = () => state.answer; export const toast = () => {};")}`;
registerHooks({ resolve: (name, context, next) => (name === "./app.js" ? { url: app, shortCircuit: true } : next(name, context)) });
const { state } = await import(app);
const { createPullBlock } = await import("../page/pullblock.js");

const opened = { id: "o", kind: "pull", event: "opened", by: { id: "ana", name: "Ana" } };

function shown(pull, more = {}, onReview = null) {
  const card = { id: "c", column: "review", state: "idle", base: "origin/main", items: [opened], pull: { number: 7, state: "OPEN", mergeable: "MERGEABLE", checks: "", additions: 3, deletions: 1, ...pull }, ...more };
  state.cards = [card];
  state.may = { approve: true, drive: true };
  const block = createPullBlock({ id: "c", onReview });
  block.update();
  const buttons = block.element.querySelectorAll(".btn");
  return { block, said: block.element.textContent, lines: block.element.querySelectorAll(".pl-line").map((line) => line.textContent), buttons, one: (name) => block.element.querySelector(name) };
}

test("a repository with no checks says nothing about them, and passed ones are only a mark", () => {
  const none = shown({});
  assert.equal(none.said, "#7open+3−1Merge");
  assert.deepEqual(none.lines, []);
  const passed = shown({ checks: "passing", checksTotal: 9 });
  assert.equal(passed.said, none.said);
  assert.equal(passed.one(".pl-passed").getAttribute("aria-label"), "9 checks passed");
});

test("checks are a line only while they run or once they fail, and a conflict only when there is one", () => {
  assert.deepEqual(shown({ checks: "pending", checksPassed: 4, checksTotal: 9 }).lines, ["Checks running4/9"]);
  assert.deepEqual(shown({ checks: "failing", checkList: [{ name: "lint", state: "failed" }] }).lines, ["lint"]);
  assert.deepEqual(shown({ mergeable: "UNKNOWN" }).lines, []);
  const clash = shown({ mergeable: "CONFLICTING" });
  assert.deepEqual(clash.lines, ["Conflict with main"]);
  assert.equal(clash.buttons[0].textContent, "Resolve conflict");
  assert.ok(clash.buttons[0].classList.contains("primary"));
});

test("a fix under way takes the place of the trouble it fixes", () => {
  const fixing = shown({ mergeable: "CONFLICTING" }, { state: "running", fixing: { what: "conflict" } });
  assert.deepEqual(fixing.lines, []);
  assert.equal(fixing.one(".pl-now").textContent, "Resolving the conflict…");
});

test("a risk that calls a person is a tag over the review and the merge, with why in its tooltip, until they read it", () => {
  const judged = (risk, gate = { print: "p" }) => shown({ checks: "passing", checksTotal: 2 }, { gate, opinion: { state: "done", print: "p", left: 0, findings: [], risk } }, () => {});
  const high = { needs: true, why: "Refunds a payment", line: "C2 I2 R3 K3 = 10, supervised", judge: "" };
  const called = judged(high);
  assert.equal(called.one(".pl-call").textContent, "Needs you");
  assert.equal(called.one(".pl-call").getAttribute("data-tip"), "Refunds a payment · CIRK C2 I2 R3 K3 = 10");
  assert.deepEqual(called.buttons.map((button) => button.textContent).filter(Boolean), ["Review", "Merge"]);
  assert.equal(judged({ needs: true, judge: "outcome" }).one(".pl-call").getAttribute("data-tip"), "Only a person can judge the result · The risk was not scored");
  assert.equal(judged({ ...high, needs: false }).one(".pl-call"), null);
  assert.equal(judged(high, { print: "p", done: "p" }).one(".pl-call"), null);
  assert.equal(judged(high, { print: "moved" }).one(".pl-call"), null);
});

test("while the agent works or waits nothing is said about it, and a fix that must wait tells why in its tooltip", () => {
  for (const at of ["running", "waiting"]) assert.equal(shown({}, { state: at }).said, "#7open+3−1");
  const ask = { id: "a", kind: "ask", status: "pending" };
  const held = shown({ mergeable: "CONFLICTING" }, { column: "planning", state: "waiting", items: [opened, { id: "v", kind: "verdict", approved: true }, ask] });
  assert.ok(!held.said.includes("Answer the agent first"));
  assert.deepEqual(["aria-disabled", "aria-description", "data-tip"].map((name) => held.buttons[0].getAttribute(name)), ["true", "Answer the agent first", "Answer the agent first"]);
  assert.ok(!held.buttons[0].classList.contains("primary"));
});

test("the block says when it offers the review itself, so nothing else offers it again", () => {
  const alone = { items: [{ ...opened, by: undefined }] };
  assert.equal(shown({}, alone, () => {}).block.reviews(), true);
  assert.equal(shown({}, alone).block.reviews(), false);
  assert.equal(shown({}, {}, () => {}).block.reviews(), false);
});

test("another person's task says whose it is where its button was, and an administrator may take it over", () => {
  state.me = { id: "bia" };
  state.people = [{ id: "ana", name: "Ana" }];
  const look = (manage) => {
    state.cards = [{ id: "c", column: "review", state: "idle", base: "origin/main", items: [opened], owner: { id: "ana" }, pull: { number: 7, state: "OPEN", mergeable: "CONFLICTING", checks: "" } }];
    state.may = { approve: true, drive: true, manage };
    const block = createPullBlock({ id: "c" });
    block.update();
    return block.element;
  };
  const operator = look(false);
  assert.equal(operator.querySelector(".pl-now").textContent, "Only Ana may change this task");
  assert.ok(!operator.textContent.includes("Take over task"));
  assert.ok(look(true).textContent.includes("Take over task"));
  state.me = undefined;
  state.people = [];
});

const steps = (view) => (view.one(".pl-steps")?.querySelectorAll(".pl-line") || []).map((each) => [each.textContent, each.className.replace(/^pl-line ?/, "")]);

test("opening a pull request lists its three steps, the one under way as the server says", () => {
  const gate = { print: "p", done: "p" };
  const first = shown(null, { pull: null, items: [], gate });
  assert.deepEqual(steps(first), [["Commit", "now"], ["Push", ""], ["Create PR", ""]]);
  const next = shown(null, { pull: null, items: [], gate: { ...gate, step: "push" } });
  assert.deepEqual(steps(next), [["Commit", "ok"], ["Push", "now"], ["Create PR", ""]]);
  assert.equal(next.one("[aria-current]").textContent, "Push");
  assert.equal(next.buttons.length, 0);
});

test("a step that failed says why under the list and offers to go on from it", () => {
  const gate = { print: "p", done: "p", failed: "git push failed", broke: "push" };
  const broken = shown(null, { pull: null, items: [], gate });
  assert.deepEqual(steps(broken), [["Commit", "ok"], ["Push", "stop"], ["Create PR", ""]]);
  assert.equal(broken.one(".pl-why").textContent, "git push failed");
  assert.deepEqual(broken.buttons.map((each) => each.textContent), ["Try again"]);
  const again = shown(null, { pull: null, items: [], gate: { ...gate, step: "push" } });
  assert.deepEqual([steps(again)[1], again.one(".pl-why"), again.buttons.length], [["Push", "now"], null, 0]);
  const other = shown(null, { pull: null, items: [], gate: { ...gate, broke: "" } });
  assert.deepEqual([steps(other), other.lines], [[], ["git push failed"]]);
});

test("a merge the stream told first is not undone by the answer that was slower to arrive", async () => {
  const { block, one } = shown({ checks: "passing", checksTotal: 1 }, { updatedAt: 1 });
  const [card] = state.cards;
  state.answer = Promise.resolve({ ...card, updatedAt: 2 });
  block.merge();
  state.cards = [{ ...card, column: "done", updatedAt: 3, pull: { ...card.pull, state: "MERGED" } }];
  await new Promise((done) => setImmediate(done));
  state.answer = undefined;
  assert.equal(state.cards[0].pull.state, "MERGED");
  assert.equal(one(".pl-merge"), null);
});
