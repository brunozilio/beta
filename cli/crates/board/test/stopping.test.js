import assert from "node:assert/strict";
import { test } from "node:test";
import { agentBusy, moving, removing } from "../page/stopping.js";

function answering(answer) {
  const asked = [];
  globalThis.window = { ...globalThis.window, confirm: (text) => (asked.push(text), answer) };
  return asked;
}

const card = (state) => ({ state, title: "Cart", pull: { state: "OPEN", checks: "passing" } });

test("an agent that works or waits holds the next step back, saying which", () => {
  assert.equal(agentBusy(card("idle")), "");
  assert.equal(agentBusy({ ...card("idle"), fixing: { what: "conflict" } }), "Wait for the agent to finish");
  assert.equal(agentBusy({ ...card("idle"), fixing: { what: "conflict" }, lane: { place: 1 } }), "");
  assert.equal(agentBusy(card("running")), "Wait for the agent to finish");
  assert.equal(agentBusy(card("waiting")), "Answer the agent first");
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
