import assert from "node:assert/strict";
import { test } from "node:test";
import { trail } from "../page/top.js";

test("the top bar names the workspace and the place, and on a task the board and the task with its key", () => {
  const names = (view, key = "CHK-208") => trail(view, { workspace: "checkout", key, title: "Refund flow" }).map((step) => step.label);
  assert.deepEqual(names({ name: "board" }), ["checkout", "Board"]);
  assert.deepEqual(names({ name: "card", id: "x" }), ["Board", "CHK-208 Refund flow"]);
  assert.deepEqual(names({ name: "card", id: "x" }, ""), ["Board", "Refund flow"]);
  assert.deepEqual(names({ name: "projects" }), ["checkout", "Squads"]);
  assert.deepEqual(names({ name: "settings", id: "audit" }), ["checkout", "Settings"]);
});

test("every step but the last leads back to the board", () => {
  const steps = trail({ name: "card", id: "x" }, { workspace: "checkout", title: "Refund flow" });
  assert.deepEqual(steps.map((step) => step.view?.name ?? null), ["board", null]);
});
