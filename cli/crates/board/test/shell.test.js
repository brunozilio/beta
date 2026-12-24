import assert from "node:assert/strict";
import { test } from "node:test";
import { stageOf } from "../page/cardglyph.js";
import { ofSquad, squadOf } from "../page/squad.js";
import { trail } from "../page/top.js";

test("the top bar names the workspace and the place, on a task the board and the task with its key, and on Squads the squad", () => {
  const names = (view, key = "CHK-208") => trail(view, { workspace: "checkout", key, title: "Refund flow" }).map((step) => (step.key ? `${step.key} ${step.label}` : step.label));
  assert.deepEqual(names({ name: "board" }), ["checkout", "Board"]);
  assert.deepEqual(names({ name: "card", id: "x" }), ["Board", "CHK-208 Refund flow"]);
  assert.deepEqual(names({ name: "card", id: "x" }, ""), ["Board", "Refund flow"]);
  assert.deepEqual(names({ name: "projects" }), ["Squads"]);
  assert.deepEqual(names({ name: "dashboard" }), ["Dashboard"]);
  assert.deepEqual(trail({ name: "projects", id: "s" }, { workspace: "checkout", squad: "Payments" }).map((step) => [step.label, Boolean(step.still)]), [["Squads", false], ["Payments", true]]);
  assert.deepEqual(names({ name: "card", id: "x", look: "review" }), ["Board", "CHK-208 Refund flow"]);
  assert.deepEqual(names({ name: "settings", id: "audit" }), ["Settings"]);
});

test("the inbox is one crumb with how many items wait", () => {
  const steps = trail({ name: "inbox" }, { workspace: "checkout", title: "", waiting: 3 });
  assert.deepEqual(steps.map((step) => [step.label, step.count]), [["Inbox", 3]]);
});

test("every step but the last leads back to the board", () => {
  const steps = trail({ name: "card", id: "x" }, { workspace: "checkout", title: "Refund flow" });
  assert.deepEqual(steps.map((step) => step.view?.name ?? null), ["board", null]);
});

test("the board shows the current squad's tasks and every task with no squad or a squad that is gone", () => {
  const squads = [{ id: "shop", name: "Shop" }, { id: "pay", name: "Payments" }];
  const cards = [{ id: 1, project: "shop" }, { id: 2, project: "pay" }, { id: 3, project: "" }, { id: 4 }, { id: 5, project: "gone" }];
  const ids = (squad) => ofSquad(cards, { squad, squads }).map((card) => card.id);
  assert.deepEqual(ids("shop"), [1, 3, 4, 5]);
  assert.deepEqual(ids("pay"), [2, 3, 4, 5]);
  assert.deepEqual(ids(""), [1, 2, 3, 4, 5]);
  assert.equal(squadOf({ squad: "pay", squads }).name, "Payments");
  assert.equal(squadOf({ squad: "gone", squads }), null);
});

test("a task row shows the stage of its column, and a merged pull request counts as shipped", () => {
  assert.equal(stageOf({ column: "backlog" }), "brief");
  assert.equal(stageOf({ column: "working" }), "build");
  assert.equal(stageOf({ column: "review", pull: { state: "MERGED" } }), "shipped");
  assert.equal(stageOf({ column: "unknown" }), "brief");
});
