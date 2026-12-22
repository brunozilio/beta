import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";

fakeDom();
const { reviewStep, taskStep } = await import("../page/nextstep.js");
const { createTaskHead, headGroups } = await import("../page/taskhead.js");
const { stageNow } = await import("../page/stepper.js");
const { createTop, trail } = await import("../page/top.js");

const ALL = { may: { approve: true, drive: true } };

test("a task's next step is what waits on the person, then Retry, Plan or Review, and none while the agent works", () => {
  const step = (card, more = {}) => taskStep({ column: "working", state: "idle", project: "pay", ...card }, { ...ALL, ...more });
  assert.equal(step({ column: "review" }, { reviewable: true }), "review");
  assert.equal(step({ column: "review" }), "");
  assert.equal(step({ column: "review", state: "running" }, { reviewable: true }), "");
  assert.equal(step({ state: "waiting" }, { waiting: true }), "answer");
  assert.equal(step({ state: "failed" }), "retry");
  assert.equal(step({ state: "failed" }, { halted: true }), "");
  const pull = { number: 7, state: "OPEN", mergeable: "CONFLICTING" };
  assert.equal(step({ state: "failed", column: "review", items: [], pull }), "conflict");
  assert.equal(step({ state: "failed", column: "review", items: [], pull: { ...pull, mergeable: "MERGEABLE", checks: "failing" } }), "checks");
  assert.equal(step({ state: "failed", column: "review", items: [], pull: { ...pull, mergeable: "MERGEABLE" } }), "retry");
  assert.equal(step({ column: "backlog" }), "start");
  assert.equal(step({ column: "backlog", project: "" }), "");
  assert.equal(step({ state: "running" }), "");
  assert.equal(step({ column: "done" }, { reviewable: true }), "");
});

test("a role is offered only the steps it may take", () => {
  const may = { approve: false, drive: false };
  assert.equal(taskStep({ column: "working", state: "waiting" }, { may, waiting: true }), "");
  assert.equal(taskStep({ column: "working", state: "failed" }, { may }), "");
  assert.equal(taskStep({ column: "backlog", state: "idle", project: "pay" }, { may }), "");
});

test("the header of a review marks what is left, then sends the notes, then leads to the pull request, and never to what is blocked", () => {
  assert.equal(reviewStep({ kind: "mark", why: "" }, true), "mark");
  assert.equal(reviewStep({ kind: "next", why: "" }, false), "next");
  assert.equal(reviewStep({ kind: "view", why: "" }, false), "view");
  assert.equal(reviewStep({ kind: "pull", why: "" }, true), "send");
  assert.equal(reviewStep({ kind: "open", why: "" }, false), "open");
  assert.equal(reviewStep({ kind: "open", why: "Wait" }, false), "");
  assert.equal(reviewStep({ kind: "pull", why: "" }, false), "");
  assert.equal(reviewStep({ kind: "mark", why: "" }, true, 2), "fix");
  assert.equal(reviewStep({ kind: "mark", why: "" }, false, 1), "mark");
});

function menu() {
  const calls = [];
  const told = (name) => (value) => calls.push([name, value]);
  const groups = headGroups({
    views: [{ id: "review", title: () => "Review", glyph: "diff" }],
    onLook: told("look"),
    sides: [{ edge: "start", show: "Show stages", hide: "Hide stages", count: () => "" }, { edge: "end", show: "Show changes", hide: "Hide changes", count: () => "1/3" }],
    over: "end",
    onSide: told("side"),
    actions: [{ items: [{ label: "Delete task", run: told("delete") }] }],
  });
  return { calls, groups, items: groups.flatMap((group) => group.items) };
}

test("the task's menu holds the other view, its side panels and its own actions", () => {
  const { calls, items } = menu();
  assert.deepEqual(items.map((item) => item.label), ["Review", "Show stages", "Hide changes", "Delete task"]);
  assert.deepEqual(items.map((item) => item.side), [undefined, undefined, "1/3", undefined]);
  for (const item of items) item.run();
  assert.deepEqual(calls.map(([name, value]) => [name, value]), [["look", "review"], ["side", "start"], ["side", "end"], ["delete", undefined]]);
});

test("the header keeps its buttons across repaints, shows the whole title on a tap and hides an empty step", () => {
  let went = 0;
  const head = createTaskHead({ onBack: () => went++, groups: () => [] });
  const title = head.element.querySelector(".task-name");
  const step = head.element.querySelector(".task-next");
  head.update({ key: "PAY-1", title: "Refund part of an order" }, { id: "review", name: "Review" });
  assert.equal(title.textContent, "Refund part of an order");
  title.click();
  assert.equal(title.getAttribute("aria-expanded"), "true");
  head.update({ key: "PAY-1", title: "Refund part of an order" }, { id: "review", name: "Review" });
  assert.equal(title.getAttribute("aria-expanded"), "true");
  assert.equal(head.element.querySelector(".task-name"), title);
  head.update({ key: "PAY-2", title: "Another" }, { id: "plan", name: "Plan" });
  assert.equal(title.getAttribute("aria-expanded"), "false");
  let ran = 0;
  head.next({ label: "Review", run: () => ran++ });
  assert.equal(step.hidden, false);
  step.click();
  head.next(null);
  assert.equal(step.hidden, true);
  head.element.querySelector(".task-back").click();
  assert.deepEqual([ran, went], [1, 1]);
});

test("the focus on a step that goes away moves to the task's menu", () => {
  const head = createTaskHead({ onBack: () => {}, groups: () => [] });
  const step = head.element.querySelector(".task-next");
  head.next({ label: "Retry", run: () => {} });
  step.focus();
  head.next(null);
  assert.equal(document.activeElement, head.element.querySelector(".task-more"));
});

test("the squad's name in the top bar opens the squads only where it is asked to", () => {
  const picked = [];
  const top = createTop(() => {});
  top.update(trail({ name: "board" }, { workspace: "Payments", title: "", pick: (button) => picked.push(button) }));
  const button = top.element.querySelector(".crumb-pick");
  button.click();
  assert.deepEqual(picked, [button]);
  top.update(trail({ name: "board" }, { workspace: "Payments", title: "" }));
  assert.equal(top.element.querySelector(".crumb-pick"), null);
});

test("a narrow timeline keeps the room of the dock under its last answer", () => {
  const sheet = readFileSync(new URL("../page/timeline.css", import.meta.url), "utf8");
  const paddings = [...sheet.matchAll(/^\s*\.timeline \{([^}]*)\}/gm)].map((found) => found[1]).filter((rule) => rule.includes("padding"));
  assert.equal(paddings.length, 2);
  for (const rule of paddings) assert.match(rule, /var\(--dock-room\)/);
});

test("the stage in the header is its icon alone, named with its state where only the colour would tell it", () => {
  const seen = (tone) => {
    const mark = stageNow({ id: "review", name: "Review" }, tone);
    assert.equal(mark.textContent, "");
    assert.equal(mark.getAttribute("role"), "img");
    assert.equal(mark.getAttribute("data-tip"), mark.getAttribute("aria-label"));
    return [mark.getAttribute("aria-label"), mark.className];
  };
  assert.deepEqual(seen(""), ["Review", "stage-at"]);
  assert.deepEqual(seen("work"), ["Review", "stage-at"]);
  assert.deepEqual(seen("need"), ["Review · Waiting", "stage-at need"]);
  assert.deepEqual(seen("fail"), ["Review · Failed", "stage-at fail"]);
});

test("the end of a task clears the message box on a phone, so its last buttons can be reached", () => {
  const paddings = [...readFileSync(new URL("../page/timeline.css", import.meta.url), "utf8").matchAll(/^\s*\.timeline \{[^}]*padding: ([^;]+);/gm)].map(([, padding]) => padding);
  assert.equal(paddings.length, 2);
  for (const padding of paddings) assert.match(padding, /var\(--dock-room\)/);
});
