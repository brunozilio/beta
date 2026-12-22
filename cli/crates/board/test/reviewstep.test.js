import assert from "node:assert/strict";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";
import { createStep, nextOf, SETTLE } from "../page/reviewstep.js";

const drive = { approve: true, drive: true, manage: false };
const look = { approve: true, drive: false, manage: false };
const pull = (more = {}) => ({ number: 7, state: "OPEN", checks: "passing", ...more });
const view = (more = {}) => ({ card: { state: "idle", pull: pull() }, may: drive, done: 0, all: 3, clustered: true, here: false, busy: "", method: { short: "Merge", long: "Merge commit" }, ...more });
const all = { done: 3, here: true };

function mounted() {
  const body = fakeDom();
  const heard = [];
  let now = 10_000;
  const note = (name) => () => heard.push(name);
  const step = createStep({ id: "t", onMark: note("mark"), onNext: note("next"), onView: note("view"), onOpen: note("open"), onMerge: note("merge"), onMethod: note("method"), clock: () => now });
  body.append(step.element);
  const main = () => step.element.querySelector(".rv-wide");
  return { step, heard, main, pass: (time) => (now += time), text: (name) => step.element.querySelector(name)?.textContent ?? null };
}

test("the next step is reviewing while anything is left, then the pull request, whatever would block it", () => {
  const failing = { state: "idle", pull: pull({ checks: "failing" }) };
  assert.deepEqual(nextOf(view({ card: failing })), { kind: "mark", why: "", tone: "" });
  assert.equal(nextOf(view({ here: true })).kind, "next");
  assert.equal(nextOf(view({ clustered: false })).kind, "view");
  assert.deepEqual(nextOf(view(all)), { kind: "merge", why: "", tone: "" });
  assert.deepEqual(nextOf(view({ ...all, card: failing })), { kind: "merge", why: "Checks are failing", tone: "failing" });
  assert.deepEqual(nextOf(view({ ...all, card: { pull: pull({ state: "CLOSED", checks: "failing" }) } })), { kind: "merge", why: "The pull request is closed", tone: "" });
  assert.deepEqual(nextOf(view({ ...all, may: look, card: failing })), { kind: "merge", why: "Your role may not merge", tone: "" });
  assert.deepEqual(nextOf(view({ ...all, card: { state: "running", pull: null } })), { kind: "open", why: "Wait for the agent to finish", tone: "" });
  assert.equal(nextOf(view({ card: { pull: pull({ state: "MERGED" }) } })).kind, "merged");
});

test("the progress sits above one main button, which goes from marking to merging", () => {
  const { step, heard, main, text, pass } = mounted();
  step.update(view(), null);
  assert.equal(text(".rv-said"), "0 of 3 reviewed");
  assert.equal(main().textContent, "Mark reviewedR");
  assert.equal(step.element.querySelectorAll(".rv-wide").length, 1);
  main().click();
  step.update(view(all), null);
  assert.equal(text(".rv-said"), "3 of 3 reviewed");
  assert.equal(main().textContent, "MergeM");
  assert.ok(step.element.querySelector(".rv-method"));
  pass(SETTLE);
  main().click();
  assert.deepEqual(heard, ["mark", "merge"]);
});

test("a second click meant for the last mark never merges, and the focus leaves the button that became Merge", () => {
  const { step, heard, main } = mounted();
  step.update(view({ done: 2 }), null);
  main().focus();
  step.update(view({ done: 2, here: false }), null);
  assert.equal(document.activeElement, main());
  step.update(view(all), null);
  assert.equal(document.activeElement, step.element);
  main().click();
  assert.deepEqual(heard, []);
});

test("a blocked step says why in the open and does nothing", () => {
  const { step, heard, main, text } = mounted();
  step.update(view({ ...all, card: { pull: pull({ checks: "pending" }) } }), null);
  assert.equal(text(".rv-why"), "Checks are still running");
  assert.equal(main().getAttribute("aria-disabled"), "true");
  assert.equal(main().getAttribute("aria-describedby"), "rv-why-t");
  main().click();
  assert.deepEqual(heard, []);
  step.update(view({ ...all, may: look }), null);
  assert.equal(text(".rv-why"), "Your role may not merge");
  assert.equal(step.element.querySelector(".rv-method"), null);
});

test("a reviewed cluster can be undone, and without a map the files are counted", () => {
  const { step, heard, main, text } = mounted();
  const undo = () => step.element.querySelector(".rv-undo");
  step.update(view({ done: 1 }), null);
  assert.equal(undo().hidden, true);
  step.update(view({ done: 1, here: true }), null);
  assert.equal(undo().hidden, false);
  assert.equal(main().textContent, "Next cluster");
  undo().click();
  main().click();
  step.update(view({ done: 1, all: 4, clustered: false }), null);
  assert.equal(text(".rv-said"), "1 of 4 viewed");
  assert.equal(main().textContent, "Mark as viewed");
  main().click();
  assert.deepEqual(heard, ["mark", "next", "view"]);
});

test("each piece fills as it is reviewed, many files share one bar, and a merged pull request shows only that", () => {
  const { step, main, text } = mounted();
  const pieces = () => step.element.querySelector(".rv-pieces").children.map((piece) => piece.style["--full"]);
  step.update(view({ done: 1 }), null);
  assert.deepEqual(pieces(), ["1", "0", "0"]);
  step.update(view({ done: 10, all: 40, clustered: false }), null);
  assert.deepEqual(pieces(), ["0.25"]);
  step.update(view({ card: { pull: pull({ state: "MERGED" }) } }), null);
  assert.equal(step.element.querySelector(".rv-reviewed").hidden, true);
  assert.equal(main(), null);
  assert.equal(text(".rv-merged"), "Merged#7");
});

test("the open merge method menu keeps its button over a repaint and closes when the button goes", () => {
  const body = fakeDom();
  const closed = [];
  const step = createStep({ id: "m", onMethod: () => (back) => closed.push(back), clock: () => 0 });
  body.append(step.element);
  step.update(view(all), null);
  const method = step.element.querySelector(".rv-method");
  method.click();
  method.setAttribute("aria-expanded", "true");
  step.update(view({ ...all, card: { state: "idle", pull: pull({ checks: "failing" }) } }), null);
  assert.equal(step.element.querySelector(".rv-method"), method);
  assert.equal(method.getAttribute("aria-expanded"), "true");
  assert.deepEqual(closed, []);
  step.update(view({ ...all, card: { state: "idle", pull: pull({ state: "MERGED" }) } }), null);
  assert.deepEqual(closed, [false]);
});
