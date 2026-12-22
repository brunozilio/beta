import assert from "node:assert/strict";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";
import { createStep, nextOf, SETTLE, stepsOf } from "../page/reviewstep.js";

const drive = { approve: true, drive: true, manage: false };
const pull = (more = {}) => ({ number: 7, state: "OPEN", checks: "passing", ...more });
const view = (more = {}) => ({ card: { state: "idle", pull: pull() }, may: drive, done: 0, all: 3, clustered: true, here: false, busy: "", ...more });
const all = { done: 3, here: true };

function mounted() {
  const body = fakeDom();
  const heard = [];
  let now = 10_000;
  const note = (name) => () => heard.push(name);
  const step = createStep({ onMark: note("mark"), onNext: note("next"), onView: note("view"), onFinish: note("finish"), onFix: note("fix"), clock: () => now });
  body.append(step.element);
  const main = () => step.element.querySelector(".rv-step-go");
  return { step, heard, main, pass: (time) => (now += time) };
}

test("the next step is reviewing while anything is left, then the pull request, whose block takes over", () => {
  assert.deepEqual(nextOf(view()), { kind: "mark", why: "" });
  assert.equal(nextOf(view({ here: true })).kind, "next");
  assert.equal(nextOf(view({ clustered: false })).kind, "view");
  assert.equal(nextOf(view(all)).kind, "pull");
  assert.equal(nextOf(view({ ...all, card: { state: "idle", pull: null } })).kind, "");
  assert.equal(nextOf(view({ card: { pull: pull({ state: "MERGED" }) } })).kind, "pull");
});

const before = (more = {}) => ({ column: "review", state: "idle", pull: null, gate: { print: "p" }, ...more });

test("before there is a pull request the main button ends the review and says it opens one", () => {
  const { step, heard, main, pass } = mounted();
  const shown = () => step.element.querySelectorAll(".rv-step-go").map((each) => [each.textContent, each.classList.contains("primary")]);
  const kinds = (more) => stepsOf(view(more)).map((each) => each.kind);
  assert.deepEqual(kinds({ card: before() }), ["finish", "mark"]);
  assert.deepEqual(kinds({ card: before(), found: 2 }), ["fix", "finish", "mark"]);
  assert.deepEqual(kinds({ card: before(), may: { ...drive, approve: false } }), ["mark"]);
  assert.deepEqual(kinds({ card: before({ gate: { print: "p", done: "p" } }) }), ["pull"]);
  step.update(view({ card: before() }));
  assert.deepEqual(shown(), [["Approve and open PR", true], ["Mark reviewedR", false]]);
  main().click();
  assert.deepEqual(heard, ["finish"]);
  step.update(view({ card: before({ state: "running" }) }));
  assert.equal(main().getAttribute("data-tip"), "Wait for the agent to finish");
  pass(SETTLE);
  main().click();
  assert.deepEqual(heard, ["finish"]);
});

test("while two findings wait fixing them all is the one main button, and marking stands beside it", () => {
  const { step, heard, main, pass } = mounted();
  const shown = () => step.element.querySelectorAll(".rv-step-go").map((each) => [each.textContent, each.classList.contains("primary")]);
  step.update(view({ found: 1 }));
  assert.deepEqual(shown(), [["Mark reviewedR", true]]);
  step.update(view({ found: 2 }));
  assert.deepEqual(shown(), [["Fix all", true], ["Mark reviewedR", false]]);
  main().click();
  assert.deepEqual(heard, []);
  pass(SETTLE);
  main().click();
  assert.deepEqual(heard, ["fix"]);
  step.update(view({ found: 2, quiet: true }));
  assert.deepEqual(shown().map(([, first]) => first), [false, false]);
  step.update(view({ found: 2, may: { ...drive, drive: false } }));
  assert.deepEqual(shown(), [["Mark reviewedR", true]]);
});

test("a step that has to wait does nothing and says why only in its tooltip and to a screen reader", () => {
  const { step, heard, main } = mounted();
  step.update(view({ ...all, here: false, card: before({ state: "running" }) }));
  assert.equal(main().textContent, "Approve and open PR");
  assert.deepEqual(["aria-disabled", "aria-description", "data-tip"].map((name) => main().getAttribute(name)), ["true", "Wait for the agent to finish", "Wait for the agent to finish"]);
  main().click();
  assert.deepEqual(heard, []);
});

test("the review steps aside, quiet, while the pull request's block holds the main action", () => {
  const { step, main } = mounted();
  step.update(view());
  assert.ok(main().classList.contains("primary"));
  step.update(view({ quiet: true }));
  assert.ok(main().classList.contains("ghost") && !main().classList.contains("primary"));
  assert.equal(step.element.querySelectorAll(".rv-step-go").length, 1);
  assert.equal(step.element.querySelector(".rv-main-step").hidden, true);
});

test("a reviewed cluster can be undone until the pull request is merged", () => {
  const { step, heard, main } = mounted();
  const undo = () => step.element.querySelector(".rv-undo");
  step.update(view({ done: 1 }));
  assert.equal(undo(), null);
  step.update(view({ done: 1, here: true }));
  assert.equal(main().textContent, "Next cluster");
  undo().click();
  main().click();
  step.update(view({ done: 1, all: 4, clustered: false }));
  assert.equal(main().textContent, "Mark as viewed");
  main().click();
  assert.deepEqual(heard, ["mark", "next", "view"]);
  step.update(view({ ...all, card: { pull: pull({ state: "MERGED" }) } }));
  assert.equal(undo(), null);
  assert.equal(step.element.textContent, "");
});
