import assert from "node:assert/strict";
import { test } from "node:test";
import { agentBusy, moving, removeSure, removing, stops } from "../page/stopping.js";

const card = (state) => ({ state, title: "Cart", pull: { state: "OPEN", checks: "passing" } });

test("an agent that works or waits holds the next step back, saying which", () => {
  assert.equal(agentBusy(card("idle")), "");
  assert.equal(agentBusy({ ...card("idle"), fixing: { what: "conflict" } }), "Wait for the agent to finish");
  assert.equal(agentBusy({ ...card("idle"), fixing: { what: "conflict" }, lane: { place: 1 } }), "");
  assert.equal(agentBusy(card("running")), "Wait for the agent to finish");
  assert.equal(agentBusy(card("waiting")), "Answer the agent first");
});

test("closing a task under its agent asks first and stops the agent, and no other move does", () => {
  assert.deepEqual([stops(card("idle"), "done"), stops(card("running"), "review"), stops(card("waiting"), "done"), stops(card("running"), "backlog")], [false, false, true, true]);
  assert.deepEqual(moving(card("idle"), "done"), { column: "done" });
  assert.deepEqual(moving(card("running"), "review"), { column: "review" });
  assert.deepEqual(moving(card("waiting"), "done"), { column: "done", stop: true });
  assert.deepEqual([removing(card("running")), removing(card("idle"))], [{ stop: true }, {}]);
});

test("deleting a task says what the second click loses", () => {
  const work = (state, more) => ({ state, added: 12, removed: 7, ...more });
  assert.equal(removeSure(work("idle")), "Click again: loses 19 lines");
  assert.equal(removeSure(work("idle", { added: 1, removed: 0 })), "Click again: loses 1 line");
  assert.equal(removeSure(work("running")), "Click again: stops the agent, loses 19 lines");
  assert.equal(removeSure(work("idle", { pull: { state: "OPEN", checks: "passing" } })), "Click again to delete");
  assert.equal(removeSure({ state: "running" }), "Click again: stops the agent, deletes");
});
