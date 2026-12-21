import assert from "node:assert/strict";
import { test } from "node:test";
import { trail } from "../page/top.js";

test("the top bar names the workspace, then the place, then the task", () => {
  const names = (view) => trail(view, { workspace: "checkout", title: "Refund flow" }).map((step) => step.label);
  assert.deepEqual(names({ name: "board" }), ["checkout", "Board"]);
  assert.deepEqual(names({ name: "card", id: "x" }), ["checkout", "Board", "Refund flow"]);
  assert.deepEqual(names({ name: "projects" }), ["checkout", "Squads"]);
  assert.deepEqual(names({ name: "settings", id: "audit" }), ["checkout", "Settings"]);
});

test("every step but the last leads back to the board", () => {
  const steps = trail({ name: "card", id: "x" }, { workspace: "checkout", title: "Refund flow" });
  assert.deepEqual(steps.map((step) => step.view?.name ?? null), ["board", "board", null]);
});
