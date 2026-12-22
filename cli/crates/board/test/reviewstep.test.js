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
  const step = createStep({ id: "t", onMark: note("mark"), onNext: note("next"), onView: note("view"), onOpen: note("open"), clock: () => now });
  body.append(step.element);
  const main = () => step.element.querySelector(".rv-wide");
  return { step, heard, main, pass: (time) => (now += time), text: (name) => step.element.querySelector(name)?.textContent ?? null };
}

test("the next step is reviewing while anything is left, then the pull request, whose block takes over", () => {
  assert.deepEqual(nextOf(view()), { kind: "mark", why: "" });
  assert.equal(nextOf(view({ here: true })).kind, "next");
  assert.equal(nextOf(view({ clustered: false })).kind, "view");
  assert.equal(nextOf(view(all)).kind, "pull");
  assert.deepEqual(nextOf(view({ ...all, card: { state: "running", pull: null } })), { kind: "open", why: "Wait for the agent to finish" });
  assert.equal(nextOf(view({ card: { pull: pull({ state: "MERGED" }) } })).kind, "pull");
});

test("the progress sits above one main button, which goes from marking to opening the pull request", () => {
  const { step, heard, main, text, pass } = mounted();
  const fresh = { state: "idle", pull: null };
  step.update(view({ card: fresh, done: 2 }), null);
  assert.equal(text(".rv-said"), "2 of 3 reviewed");
  assert.equal(main().textContent, "Mark reviewedR");
  main().focus();
  main().click();
  step.update(view({ ...all, card: fresh }), null);
  assert.equal(main().textContent, "Open pull request");
  assert.equal(document.activeElement, step.element);
  main().click();
  assert.deepEqual(heard, ["mark"]);
  pass(SETTLE);
  main().click();
  assert.deepEqual(heard, ["mark", "open"]);
  step.update(view(all), null);
  assert.equal(main(), null);
});

test("a blocked step says why in the open and does nothing", () => {
  const { step, heard, main, text } = mounted();
  step.update(view({ ...all, card: { state: "running", pull: null } }), null);
  assert.equal(text(".rv-why"), "Wait for the agent to finish");
  assert.equal(main().getAttribute("aria-disabled"), "true");
  assert.equal(main().getAttribute("aria-describedby"), "rv-why-t");
  main().click();
  assert.deepEqual(heard, []);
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
});
