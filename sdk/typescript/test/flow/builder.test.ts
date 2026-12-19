import assert from "node:assert/strict";
import { test } from "node:test";
import { defineWorkflow, eq, exists, workflow } from "../../src/flow/index";
import type { Definition } from "../../src/flow/types";

const nothing = () => null;

test("sequential calls chain next and give the definition exactly as the engine reads it", () => {
  const child = workflow("child", { version: 2 }).step("c", nothing);
  const flow = workflow("order", { version: 3, maxTransitions: 50 })
    .step("charge", nothing, {
      retry: { maxAttempts: 3, initial: "1s", factor: 2, max: "1m", jitter: 0.1 },
      startToCloseTimeout: "30s",
      scheduleToCloseTimeout: 120_000,
      breaker: { key: "payments", failures: 5, cooldown: "5m" },
      undo: { fn: nothing, retry: { maxAttempts: 2 } },
    })
    .parallel("fan", { mail: (b) => b.step("mail", nothing), stock: (b) => b.step("reserve", nothing).sleep("settle", "2s") }, { join: { count: 1 } })
    .waitForSignal("approval", "payment_approved", { timeout: "7d" })
    .branch("check", [{ when: exists("signals.payment_approved"), to: "ship" }])
    .step("again", nothing)
    .goto("approval")
    .step("ship", nothing, { onError: "kid" })
    .until("deadline", "input.deadline")
    .sub("kid", child);
  const definition = flow.definition();
  const expected: Definition = {
    name: "order",
    version: 3,
    start: "charge",
    max_transitions: 50,
    nodes: [
      {
        id: "charge",
        kind: "step",
        next: "fan",
        undo: "undo-charge",
        policy: {
          retry: { max_attempts: 3, initial: 1000, factor: 2, max: 60_000, jitter: 0.1 },
          start_to_close: 30_000,
          schedule_to_close: 120_000,
          breaker: { key: "payments", failures: 5, cooldown: 300_000 },
        },
      },
      { id: "undo-charge", kind: "step", policy: { retry: { max_attempts: 2 } } },
      { id: "fan", kind: "parallel", branches: ["mail", "reserve"], join: { count: 1 }, next: "approval" },
      { id: "mail", kind: "step" },
      { id: "reserve", kind: "step", next: "settle" },
      { id: "settle", kind: "sleep", duration: 2000 },
      { id: "approval", kind: "signal", name: "payment_approved", timeout: 604_800_000, next: "check" },
      { id: "check", kind: "branch", cases: [{ when: { path: "signals.payment_approved", op: "exists" }, to: "ship" }], otherwise: "again" },
      { id: "again", kind: "step", next: "approval" },
      { id: "ship", kind: "step", on_error: "kid", next: "deadline" },
      { id: "deadline", kind: "until", at: "input.deadline", next: "kid" },
      { id: "kid", kind: "sub", workflow: "child", version: 2 },
    ],
  };
  assert.deepEqual(definition, expected);
  assert.deepEqual(Object.keys(flow.steps()).sort(), ["again", "charge", "mail", "reserve", "ship", "undo-charge"]);
  assert.deepEqual(flow.children(), [child]);
});

test("the definition is a copy, so changing it leaves the builder alone", () => {
  const flow = workflow("copy").step("a", nothing);
  flow.definition().nodes.pop();
  assert.equal(flow.definition().nodes.length, 1);
});

test("a duplicate id, a goto to an unknown node and a step without a function are caught with what to fix", () => {
  assert.throws(() => workflow("w").step("a", nothing).step("a", nothing), /node "a" appears twice/);
  assert.throws(() => workflow("w").step("a", nothing).goto("nowhere").definition(), /names "nowhere" as its goto, but no node has that id/);
  assert.throws(() => workflow("w").step("a", undefined as unknown as () => null), /the step "a" has no function/);
  assert.throws(() => workflow("w").step("a/b", nothing), /has a \/ in its id/);
  assert.throws(() => workflow("w").definition(), /adds no node/);
  assert.throws(() => workflow("w").goto("a"), /follows no node/);
  assert.throws(() => workflow("w", { version: 0 }), /version must be a whole number from 1/);
  assert.throws(() => workflow(""), /name must be 1 to 128/);
});

test("a branch takes the next node as its otherwise, and one with nothing after it asks for otherwise", () => {
  const ended = workflow("w")
    .step("a", nothing)
    .branch("b", [{ when: eq("steps.a", 1), to: "a" }]);
  assert.throws(() => ended.definition(), /the branch "b" in the workflow has no otherwise/);
  const kept = workflow("w")
    .step("a", nothing)
    .branch("b", [{ when: eq("steps.a", 1), to: "a" }], { otherwise: "a" })
    .step("late", nothing);
  const nodes = kept.definition().nodes;
  assert.deepEqual(nodes[1], { id: "b", kind: "branch", cases: [{ when: { path: "steps.a", op: "eq", value: 1 }, to: "a" }], otherwise: "a" });
  assert.equal("next" in nodes[1], false);
  assert.throws(() => workflow("w").step("a", nothing).branch("b", []), /at least one case/);
  assert.throws(
    () =>
      workflow("w")
        .step("a", nothing)
        .branch("b", [{ when: eq("steps.a", 1), to: "zzz" }], { otherwise: "a" })
        .definition(),
    /"zzz" as its case 1/,
  );
});

test("a parallel needs branches that each add a node, and bad durations and paths are refused early", () => {
  assert.throws(() => workflow("w").parallel("p", {}), /needs at least one branch/);
  assert.throws(() => workflow("w").parallel("p", { empty: (b) => b }), /the branch "empty" of "p" adds no node/);
  assert.throws(() => workflow("w").sleep("s", "soon"), /write it as milliseconds or as text/);
  assert.throws(() => workflow("w").sleep("s", -1), /whole milliseconds from 0/);
  assert.throws(() => workflow("w").until("u", "deadline"), /is not a state path/);
  assert.throws(() => workflow("w").step("a", nothing, { startToCloseTimeout: 0 }), /longer than 0 ms/);
  assert.throws(() => workflow("w").step("a", nothing, { retry: { maxAttempts: 0 } }), /maxAttempts must be a whole number from 1/);
  const date = new Date(Date.UTC(2030, 0, 1));
  assert.deepEqual(workflow("w").until("u", date).definition().nodes[0], { id: "u", kind: "until", at: date.getTime() });
});

test("defineWorkflow takes a definition written as data and checks every step has its function", () => {
  const data: Definition = {
    name: "data",
    version: 1,
    start: "a",
    nodes: [
      { id: "a", kind: "step", next: "nap" },
      { id: "nap", kind: "sleep", duration: 10 },
    ],
  };
  const defined = defineWorkflow(data, { a: nothing });
  assert.deepEqual(defined.definition(), data);
  assert.deepEqual(Object.keys(defined.steps()), ["a"]);
  assert.throws(() => defineWorkflow(data, {}), /the step "a" has no function/);
  assert.throws(() => defineWorkflow(data, { a: nothing, nap: nothing }), /"nap" is not a step node/);
  assert.throws(() => defineWorkflow(data, { a: nothing, typo: nothing }), /"typo" is not a node of the definition/);
  assert.throws(() => defineWorkflow({ ...data, version: 0 }, { a: nothing }), /version must be a whole number/);
});
