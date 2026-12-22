import assert from "node:assert/strict";
import { test } from "node:test";
import { mergeBlocked } from "../page/reviewfiles.js";
import { agentBusy, moving, removing } from "../page/stopping.js";

function answering(answer) {
  const asked = [];
  globalThis.window = { ...globalThis.window, confirm: (text) => (asked.push(text), answer) };
  return asked;
}

const card = (state) => ({ state, title: "Cart", pull: { state: "OPEN", checks: "passing" } });

test("an agent that works or waits holds the merge back, saying which", () => {
  const drive = { drive: true };
  assert.equal(agentBusy(card("idle")), "");
  assert.equal(mergeBlocked(card("idle"), drive), "");
  assert.equal(agentBusy({ ...card("idle"), fixing: { what: "conflict" } }), "Wait for the agent to finish");
  assert.equal(mergeBlocked(card("running"), drive), "Wait for the agent to finish");
  assert.equal(mergeBlocked(card("waiting"), drive), "Answer the agent first");
});

test("closing a task under its agent takes one confirmation, which stops the agent", () => {
  const asked = answering(true);
  assert.deepEqual(moving(card("idle"), "done"), { column: "done" });
  assert.deepEqual(moving(card("running"), "review"), { column: "review" });
  assert.deepEqual(asked, []);
  assert.deepEqual(moving(card("waiting"), "done"), { column: "done", stop: true });
  assert.deepEqual(removing(card("running")), { stop: true });
  assert.deepEqual(removing(card("idle")), {});
  assert.equal(asked.length, 3);
  answering(false);
  assert.equal(moving(card("running"), "done"), null);
  assert.equal(removing(card("running")), null);
});
