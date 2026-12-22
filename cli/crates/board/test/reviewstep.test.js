import assert from "node:assert/strict";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";
import { createStep, nextOf, SETTLE } from "../page/reviewstep.js";

const drive = { approve: true, drive: true, manage: false };
const pull = (more = {}) => ({ number: 7, state: "OPEN", checks: "passing", ...more });
const view = (more = {}) => ({ card: { state: "idle", pull: pull() }, may: drive, done: 0, all: 3, clustered: true, here: false, busy: "", ...more });
const all = { done: 3, here: true };

function mounted() {
  const body = fakeDom();
  const heard = [];
  let now = 10_000;
  const note = (name) => () => heard.push(name);
  const step = createStep({ onMark: note("mark"), onNext: note("next"), onView: note("view"), onOpen: note("open"), onFix: note("fix"), clock: () => now });
  body.append(step.element);
  const main = () => step.element.querySelector(".rv-step-go");
  return { step, heard, main, pass: (time) => (now += time) };
}

test("the next step is reviewing while anything is left, then the pull request, whose block takes over", () => {
  assert.deepEqual(nextOf(view()), { kind: "mark", why: "" });
  assert.equal(nextOf(view({ here: true })).kind, "next");
  assert.equal(nextOf(view({ clustered: false })).kind, "view");
  assert.equal(nextOf(view(all)).kind, "pull");
  const fresh = (state) => ({ ...all, card: { state, pull: null } });
  assert.deepEqual(nextOf(view(fresh("running"))), { kind: "open", why: "Wait for the agent to finish" });
  assert.deepEqual(nextOf(view(fresh("waiting"))), { kind: "open", why: "Answer the agent first" });
  assert.equal(nextOf(view({ ...fresh("idle"), may: { ...drive, drive: false } })).kind, "");
  assert.equal(nextOf(view({ card: { pull: pull({ state: "MERGED" }) } })).kind, "pull");
});

test("one main button goes from marking to opening the pull request, never on the click that ended the review", () => {
  const { step, heard, main, pass } = mounted();
  const fresh = { state: "idle", pull: null };
  step.update(view({ card: fresh, done: 2 }));
  assert.equal(step.element.textContent, "Mark reviewedR");
  main().focus();
  main().click();
  step.update(view({ ...all, here: false, card: fresh }));
  assert.equal(main().textContent, "Open pull request");
  assert.equal(document.activeElement, step.element);
  main().click();
  step.settled(() => heard.push("approve"))();
  assert.deepEqual(heard, ["mark"]);
  pass(SETTLE);
  main().click();
  assert.deepEqual(heard, ["mark", "open"]);
  step.update(view(all));
  assert.equal(main(), null);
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
  step.update(view({ ...all, here: false, card: { state: "running", pull: null } }));
  assert.equal(step.element.textContent, "Open pull request");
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
