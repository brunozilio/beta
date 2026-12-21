import assert from "node:assert/strict";
import { test } from "node:test";
import { anchorsOf, changed, neighbours, planSteps, reachOf, stagesOf, todosOf } from "../page/stages.js";
import { verdictKey } from "../page/verdict.js";

const card = (more = {}) => ({ id: "c", title: "Refund", column: "working", state: "idle", items: [], pull: null, plan: "", planState: "none", ...more });
const todo = (id, todos) => ({ id, kind: "tool", name: "TodoWrite", status: "done", input: { todos } });

test("the stage in reach follows the column, and a merged pull request reaches the last one", () => {
  assert.equal(reachOf(card({ column: "backlog" })), 0);
  assert.equal(reachOf(card({ column: "planning" })), 1);
  assert.equal(reachOf(card({ column: "review", pull: { state: "MERGED" } })), 4);
});

test("the plan's steps are its numbered and bulleted lines without their emphasis", () => {
  assert.deepEqual(planSteps("# Refund\n\nWhy we do it.\n\n1. Add the **endpoint**\n2) Record `refunds`\n- Tell the customer"), ["Add the endpoint", "Record refunds", "Tell the customer"]);
  assert.deepEqual(planSteps(""), []);
});

test("each todo the agent reported points at the update where it was first taken up", () => {
  const items = [
    todo("t1", [{ content: "Read", status: "in_progress" }, { content: "Fix", status: "pending" }]),
    todo("t2", [{ content: "Read", status: "completed" }, { content: "Fix", status: "in_progress" }]),
  ];
  assert.deepEqual(todosOf(items), [
    { name: "Read", status: "completed", item: "t1" },
    { name: "Fix", status: "in_progress", item: "t2" },
  ]);
});

test("done stages are past, the current one holds the live todos and later ones wait", () => {
  const items = [{ id: "p", kind: "plan", plan: "1. Read\n2. Fix" }, { id: "v", kind: "verdict", approved: true }, todo("t1", [{ content: "Read", status: "completed" }, { content: "Fix", status: "in_progress" }])];
  const stages = stagesOf(card({ state: "running", items, plan: "1. Read\n2. Fix", planState: "accepted" }));
  assert.deepEqual(stages.map((stage) => [stage.id, stage.when]), [["brief", "past"], ["plan", "past"], ["build", "now"], ["review", "next"], ["shipped", "next"]]);
  assert.deepEqual(stages[1].steps.map((each) => [each.name, each.state, each.item]), [["Read", "done", "p"], ["Fix", "done", "p"]]);
  assert.deepEqual(stages[2].steps.map((each) => [each.name, each.state]), [["Read", "done"], ["Fix", "work"]]);
  assert.equal(stages[2].side, "1/2");
  assert.deepEqual(stages[3].steps, []);
});

test("a plan waiting for its verdict marks the plan stage, and a pull request fills review with no timeline link", () => {
  const waiting = stagesOf(card({ column: "planning", state: "waiting", plan: "1. Fix", planState: "pending", items: [{ id: "p", kind: "plan", plan: "1. Fix" }] }));
  assert.equal(waiting[1].when, "now");
  assert.equal(waiting[1].side, "wait");
  const review = stagesOf(card({ column: "review", pull: { number: 12, state: "OPEN", checks: "failing" } }));
  assert.deepEqual(review[3].steps.map((each) => [each.name, each.state, each.item]), [["Pull request #12", "done", null], ["Checks failing", "fail", null]]);
});

test("a stage is reached in the timeline at its first plan or after the plan was approved", () => {
  const items = [{ id: "u", kind: "user" }, { id: "p", kind: "plan" }, { id: "v", kind: "verdict", approved: true }, { id: "e", kind: "tool" }];
  assert.deepEqual(anchorsOf(card({ items })), { brief: "u", plan: "p", build: "e", review: null, shipped: null });
  assert.equal(anchorsOf(card({ items: [{ id: "u", kind: "user" }] })).build, "u");
  assert.equal(anchorsOf(card({ column: "planning", items: [{ id: "u", kind: "user" }] })).build, null);
});

test("the previous and next task follow the board's columns", () => {
  const cards = [card({ id: "b", column: "working" }), card({ id: "a", column: "backlog" }), card({ id: "c", column: "review" })];
  assert.deepEqual(Object.values(neighbours(cards, "b")).map((each) => each?.id), ["a", "c"]);
  assert.deepEqual(Object.values(neighbours(cards, "a")).map((each) => each?.id), [undefined, "b"]);
});

test("Y accepts and N keeps planning only for whoever may, and neither while writing", () => {
  const may = { approve: true, drive: true, keeping: false };
  assert.equal(verdictKey("y", may), "accept");
  assert.equal(verdictKey("N", may), "keep");
  assert.equal(verdictKey("n", { ...may, drive: false }), null);
  assert.equal(verdictKey("y", { ...may, approve: false }), null);
  assert.equal(verdictKey("y", { ...may, keeping: true }), null);
});

test("a task has changes to review only once its worktree holds a diff that is not empty", () => {
  assert.equal(changed(card({ worktree: "/w/t" }), { diff: "diff --git a/x b/x" }), true);
  assert.equal(changed(card({ worktree: "/w/t" }), { diff: "" }), false);
  assert.equal(changed(card({ worktree: "/w/t" }), { diff: null }), false);
  assert.equal(changed(card({ worktree: "" }), { diff: "diff --git a/x b/x" }), false);
  assert.equal(changed(card({ worktree: "/w/t" }), undefined), false);
});
