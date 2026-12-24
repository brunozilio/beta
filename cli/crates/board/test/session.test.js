import assert from "node:assert/strict";
import { test } from "node:test";
import { anchorsOf, changed, countOf, momentOf, neighbours, plannedSteps, planSteps, progressOf, reachOf, reviewState, stagesOf, stepTitle, todosOf } from "../page/stages.js";
import { planKey } from "../page/dock.js";

const card = (more = {}) => ({ id: "c", title: "Refund", column: "working", state: "idle", items: [], pull: null, plan: "", planState: "none", ...more });
const todo = (id, todos) => ({ id, kind: "tool", name: "TodoWrite", status: "done", input: { todos } });

test("a stage that passed is ticked, the one under way keeps its own mark and those ahead are empty", () => {
  const marks = (more) => stagesOf({ id: "c", state: "idle", items: [], pull: null, ...more }).map((stage) => stage.mark);
  assert.deepEqual(marks({ column: "backlog" }), ["brief", "plan", "plan", "plan", "plan"]);
  assert.deepEqual(marks({ column: "working" }), ["shipped", "shipped", "build", "plan", "plan"]);
  assert.deepEqual(marks({ column: "done" }), ["shipped", "shipped", "shipped", "shipped", "shipped"]);
});

test("the stage in reach follows the column, and a merged pull request reaches the last one", () => {
  assert.equal(reachOf(card({ column: "backlog" })), 0);
  assert.equal(reachOf(card({ column: "planning" })), 1);
  assert.equal(reachOf(card({ column: "review", pull: { state: "MERGED" } })), 4);
  assert.equal(reachOf(card({ column: "working", pull: { state: "MERGED" } })), 2);
});

test("the plan's steps are its numbered and bulleted lines without their emphasis", () => {
  assert.deepEqual(planSteps("# Refund\n\nWhy we do it.\n\n1. Add the **endpoint**\n2) Record `refunds`\n- Tell the customer"), ["Add the endpoint", "Record refunds", "Tell the customer"]);
  assert.deepEqual(planSteps(""), []);
});

test("the steps to build come from the last plan's stored outline, else from its text", () => {
  const plan = (id, outline) => ({ id, kind: "plan", plan: "# Refund\n\n1. From the text", outline });
  const outlined = card({ plan: "1. From the text", items: [plan("p1", { steps: ["Old"] }), plan("p2", { steps: ["Add the **endpoint**", "", 3, "Record `refunds`"] })] });
  assert.deepEqual(plannedSteps(outlined), ["Add the endpoint", "Record refunds"]);
  assert.deepEqual(plannedSteps(card({ plan: "1. From the text", items: [plan("p1", null)] })), ["From the text"]);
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

test("each stage has the mockup's steps: the brief, drafting and approving the plan, the build's todos, review and ship", () => {
  const items = [{ id: "p", kind: "plan", plan: "1. Read\n2. Fix" }, { id: "v", kind: "verdict", approved: true }, todo("t1", [{ content: "Read", status: "completed" }, { content: "Fix", status: "in_progress" }])];
  const stages = stagesOf(card({ state: "running", items, plan: "1. Read\n2. Fix", planState: "accepted" }));
  assert.deepEqual(stages.map((stage) => [stage.id, stage.when]), [["brief", "past"], ["plan", "past"], ["build", "now"], ["review", "next"], ["shipped", "next"]]);
  assert.deepEqual(stages.map((stage) => stage.name), ["Brief", "Plan", "Build", "Review", "Ship"]);
  assert.deepEqual(stages[0].steps.map((each) => [each.name, each.state, each.item]), [["Write brief", "done", "brief"]]);
  assert.deepEqual(stages[1].steps.map((each) => [each.name, each.state, each.item]), [["Draft plan", "done", "p"], ["Approve plan", "done", "v"]]);
  assert.deepEqual(stages[2].steps.map((each) => [each.name, each.state]), [["Read", "done"], ["Fix", "work"]]);
  assert.equal(stages[2].side, "2/2");
  assert.deepEqual(stages[3].steps.map((each) => [each.name, each.state]), [["Review clusters", "todo"]]);
  assert.deepEqual(stages[4].steps.map((each) => [each.name, each.state]), [["Merge", "todo"]]);
  assert.equal(stages[3].side, "");
});

test("the build takes the plan's lines as its steps until the agent reports todos", () => {
  const stages = stagesOf(card({ plan: "1. Read\n2. Fix\n3. Test", planState: "accepted" }));
  assert.deepEqual(stages[2].steps.map((each) => [each.name, each.state, each.item]), [["Read", "listed", null], ["Fix", "listed", null], ["Test", "listed", null]]);
  assert.equal(stages[2].side, "");
  assert.equal(countOf([{ state: "done" }, { state: "done" }]), "2/2");
  assert.equal(countOf([{ state: "need" }]), "");
});

test("a plan waiting for its verdict waits on its approval, and a pull request moves review along", () => {
  const waiting = stagesOf(card({ column: "planning", state: "waiting", plan: "1. Fix", planState: "pending", items: [{ id: "p", kind: "plan", plan: "1. Fix" }] }));
  assert.equal(waiting[1].when, "now");
  assert.deepEqual(waiting[1].steps.map((each) => [each.state, each.item]), [["done", "p"], ["need", "p"]]);
  assert.equal(waiting[1].side, "2/2");
  const drafting = stagesOf(card({ column: "planning", state: "running" }));
  assert.deepEqual(drafting[1].steps.map((each) => each.state), ["work", "todo"]);
  const brief = stagesOf(card({ column: "backlog" }));
  assert.deepEqual(brief[0].steps.map((each) => each.state), ["need"]);
  const failing = stagesOf(card({ column: "review", pull: { number: 12, state: "OPEN", checks: "failing" } }));
  assert.deepEqual([failing[3].when, failing[4].when], ["past", "now"]);
  assert.deepEqual(failing[4].steps.map((each) => [each.name, each.state]), [["Pull request", "done"], ["Checks", "fail"], ["Merge", "todo"]]);
  assert.equal(failing[4].side, "2/3");
  const clash = stagesOf(card({ column: "review", pull: { number: 12, state: "OPEN", mergeable: "CONFLICTING" }, items: [{ id: "k", kind: "pull", event: "conflict" }] }));
  assert.deepEqual(clash[4].steps.map((each) => [each.name, each.state, each.item]), [["Pull request", "done", null], ["Conflict", "fail", "k"], ["Merge", "todo", null]]);
  const merged = stagesOf(card({ column: "done", pull: { number: 12, state: "MERGED" } }));
  assert.deepEqual(merged.map((stage) => stage.when), ["past", "past", "past", "past", "past"]);
  assert.deepEqual(merged[4].steps.map((each) => [each.name, each.state]), [["Merge", "done"]]);
  const moved = stagesOf(card({ column: "done", pull: null }));
  assert.deepEqual([moved[4].steps, moved[3].steps.map((each) => each.name)], [[], ["Review clusters"]]);
  assert.deepEqual(stagesOf(card({ column: "done", pull: { number: 12, state: "OPEN" } }))[4].steps.map((each) => [each.name, each.state]), [["Merge", "todo"]]);
});

test("a stage is reached in the timeline at its first plan or after the plan was approved", () => {
  const items = [{ id: "u", kind: "user" }, { id: "p", kind: "plan" }, { id: "v", kind: "verdict", approved: true }, { id: "e", kind: "tool" }];
  assert.deepEqual(anchorsOf(card({ items })), { brief: "brief", plan: "p", build: "e", review: null, shipped: null });
  assert.equal(anchorsOf(card({ items: [{ id: "u", kind: "user" }] })).build, "u");
  assert.equal(anchorsOf(card({ column: "planning", items: [{ id: "u", kind: "user" }] })).build, null);
});

test("the previous and next task follow the board's columns", () => {
  const cards = [card({ id: "b", column: "working" }), card({ id: "a", column: "backlog" }), card({ id: "c", column: "review" })];
  const state = { cards, me: { id: "ana" }, may: {}, squad: "", squads: [] };
  assert.deepEqual(Object.values(neighbours(state, "b")).map((each) => each?.id), ["a", "c"]);
  assert.deepEqual(Object.values(neighbours(state, "a")).map((each) => each?.id), [undefined, "b"]);
});

test("the next task is the one the board shows next: what waits on the viewer first, and only the current squad's", () => {
  const failed = (id, owner, project = "pay") => card({ id, column: "working", state: "failed", project, owner: { id: owner } });
  const cards = [failed("other", "bia"), failed("web", "ana", "web"), failed("mine", "ana")];
  const state = { cards, me: { id: "ana" }, may: { approve: true, drive: true }, squad: "pay", squads: [{ id: "pay" }, { id: "web" }] };
  assert.equal(neighbours(state, "mine").next.id, "other");
  assert.equal(neighbours(state, "mine").prev, null);
  assert.equal(neighbours(state, "other").next, null);
});

test("Y accepts and N asks for a change only for whoever may", () => {
  const may = { approve: true, drive: true };
  assert.equal(planKey("y", may), "accept");
  assert.equal(planKey("N", may), "keep");
  assert.equal(planKey("n", { ...may, drive: false }), "");
  assert.equal(planKey("y", { ...may, approve: false }), "");
});

test("a task has changes to review only once its worktree holds a diff that is not empty", () => {
  assert.equal(changed(card({ worktree: "/w/t" }), { diff: "diff --git a/x b/x" }), true);
  assert.equal(changed(card({ worktree: "/w/t" }), { diff: "" }), false);
  assert.equal(changed(card({ worktree: "/w/t" }), { diff: null }), false);
  assert.equal(changed(card({ worktree: "" }), { diff: "diff --git a/x b/x" }), false);
  assert.equal(changed(card({ worktree: "/w/t" }), undefined), false);
  assert.equal(changed(card({ worktree: "/w/t", pull: { state: "MERGED" } }), { diff: "diff --git a/x b/x" }), false);
});

test("a stage leads to its own moment, or to the next one the conversation has when it left none", () => {
  const items = [{ id: "u", kind: "user" }, { id: "e", kind: "tool" }, { id: "o", kind: "pull", event: "opened" }, { id: "m", kind: "pull", event: "merged" }];
  const shipped = card({ column: "done", items, pull: { number: 12, state: "MERGED" } });
  assert.deepEqual(["brief", "plan", "build", "review", "shipped"].map((stage) => momentOf(shipped, stage)), ["brief", "u", "u", "o", "m"]);
  assert.equal(momentOf(card({ items: items.slice(0, 2) }), "shipped"), null);
});

test("the review says whether it has changes, is still being read, could not be, or is over", () => {
  const held = card({ worktree: "/w/t" });
  assert.equal(reviewState(held, { diff: "diff --git a/x b/x" }), "ready");
  assert.equal(reviewState(held, { diff: "" }), "none");
  assert.equal(reviewState(held, { diff: null }), "loading");
  assert.equal(reviewState(held, { diff: null, diffError: "gone" }), "failed");
  assert.equal(reviewState(card(), { diff: null }), "none");
  assert.equal(reviewState(card({ column: "done", worktree: "/w/t", pull: { state: "MERGED" } }), { diff: "diff --git a/x b/x" }), "over");
});

test("a step is named by its bold lead or by what comes before its colon, else by its own words", () => {
  assert.equal(stepTitle("**Read the stock once (core).** `Stock::read` asks the shelf directly."), "Read the stock once");
  assert.equal(stepTitle("Read the stock once: ask the shelf directly"), "Read the stock once");
  assert.equal(stepTitle("Record `refunds` in the ledger."), "Record refunds in the ledger.");
  assert.equal(stepTitle("Run `a: b` and see"), "Run a: b and see");
  assert.equal(stepTitle("When the shelf is empty and nobody has answered for a whole minute or more: say so"), "When the shelf is empty and nobody has answered for a whole minute or more: say so");
});

test("the step under way is live only while the agent works, and a good turn's end does not leave the last one hanging", () => {
  const list = (id, ...states) => todo(id, states.map((status, at) => ({ content: `S${at}`, status })));
  const states = (more) => stagesOf(card({ planState: "accepted", ...more }))[2].steps.map((each) => each.state);
  const half = [list("t", "completed", "in_progress", "pending")];
  assert.deepEqual(states({ state: "running", items: half }), ["done", "work", "todo"]);
  assert.deepEqual(states({ state: "idle", items: half }), ["done", "todo", "todo"]);
  const last = list("t", "completed", "in_progress");
  const answer = { id: "r", kind: "result", text: "Ready." };
  assert.deepEqual(states({ state: "running", items: [last, answer] }), ["done", "work"]);
  assert.deepEqual(states({ state: "idle", items: [last, answer] }), ["done", "done"]);
  assert.deepEqual(states({ state: "idle", items: [last] }), ["done", "todo"]);
  assert.deepEqual(states({ state: "idle", items: [answer, last] }), ["done", "todo"]);
  assert.deepEqual(states({ state: "failed", items: [last, answer] }), ["done", "fail"]);
  assert.deepEqual(states({ state: "idle", items: [last, answer, { id: "e", kind: "error", text: "x" }] }), ["done", "todo"]);
  assert.deepEqual(progressOf(card({ state: "idle", items: [last, answer] })).map((each) => each.state), ["done", "done"]);
});
