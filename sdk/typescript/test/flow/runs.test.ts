import assert from "node:assert/strict";
import { test } from "node:test";
import { FatalError, eq, memoryJournal, workflow } from "../../src/flow/index";
import type { Json, StepContext } from "../../src/flow/types";
import { working } from "./started";

test("a linear workflow runs its steps in order, each taking the last output, and completes with the last", async (t) => {
  const ran: string[] = [];
  const flow = workflow("line")
    .step("a", (input) => {
      ran.push("a");
      return { n: (input as { n: number }).n + 1 };
    })
    .step("b", (input, ctx) => {
      ran.push(`b ${ctx.runId} ${ctx.workflow} ${ctx.version} ${ctx.node} ${ctx.visit} ${ctx.attempt}`);
      return { n: (input as { n: number }).n * 10, seen: ctx.state.steps.a };
    });
  await working(t, { workflows: [flow], journal: memoryJournal() }, async (worker) => {
    const done = await worker.start("line", { n: 1 }, { id: "line-1" });
    assert.deepEqual(done, { run: "line-1", outcome: { status: "completed", output: { n: 20, seen: { n: 2 } } } });
    assert.deepEqual(ran, ["a", "b line-1 line 1 b 1 1"]);
    assert.deepEqual(await worker.result("line-1"), done.outcome);
    const status = await worker.query("line-1");
    assert.equal(status.phase, "completed");
    assert.deepEqual(status.state.input, { n: 1 });
  });
});

test("a failed step is retried with a new key for each attempt until it succeeds, and a fatal error is not retried", async (t) => {
  const keys: string[] = [];
  const flaky = workflow("flaky").step(
    "charge",
    (_input, ctx) => {
      keys.push(ctx.idempotencyKey);
      if (ctx.attempt < 3) throw new Error(`declined ${ctx.attempt}`);
      return { attempt: ctx.attempt };
    },
    { retry: { maxAttempts: 3, initial: 1, max: 5 } },
  );
  let fatal = 0;
  const broken = workflow("broken").step(
    "charge",
    () => {
      fatal += 1;
      throw new FatalError("card stolen", "declined");
    },
    { retry: { maxAttempts: 5, initial: 1, max: 5 } },
  );
  await working(t, { workflows: [flaky, broken], journal: memoryJournal() }, async (worker) => {
    await worker.start("flaky", null, { id: "f-1" });
    assert.deepEqual(await worker.result("f-1"), { status: "completed", output: { attempt: 3 } });
    assert.equal(new Set(keys).size, 3);
    const failed = await worker.start("broken", null, { id: "b-1" });
    assert.deepEqual(failed.outcome, { status: "failed", failure: { message: "step charge failed: card stolen", fatal: true, kind: "declined" } });
    assert.equal(fatal, 1);
  });
});

test("a parallel node runs every branch and joins them before going on", async (t) => {
  const ran: string[] = [];
  const step = (name: string) => (_input: Json, ctx: StepContext) => {
    ran.push(`${name}@${ctx.node}`);
    return name;
  };
  const flow = workflow("fan")
    .parallel("both", { left: (b) => b.step("l1", step("l1")).step("l2", step("l2")), right: (b) => b.step("r1", step("r1")) })
    .step("after", (_input, ctx) => ({ l2: ctx.state.steps.l2, r1: ctx.state.steps.r1 }));
  await working(t, { workflows: [flow], journal: memoryJournal() }, async (worker) => {
    const done = await worker.start("fan", null, { id: "fan-1" });
    assert.deepEqual(done.outcome, { status: "completed", output: { l2: "l2", r1: "r1" } });
    assert.deepEqual([...ran].sort(), ["l1@l1", "l2@l2", "r1@r1"]);
    assert.ok(ran.indexOf("l1@l1") < ran.indexOf("l2@l2"));
  });
});

test("a branch that points back makes a loop, each visit a new one, until its condition sends the flow on", async (t) => {
  const visits: number[] = [];
  const flow = workflow("loop")
    .step("count", (_input, ctx) => {
      visits.push(ctx.visit);
      return { done: ctx.visit >= 3 };
    })
    .branch("again", [{ when: eq("steps.count.done", false), to: "count" }])
    .step("finish", (input) => input);
  await working(t, { workflows: [flow], journal: memoryJournal() }, async (worker) => {
    const done = await worker.start("loop", null, { id: "loop-1" });
    assert.deepEqual(done.outcome, { status: "completed", output: { done: true } });
    assert.deepEqual(visits, [1, 2, 3]);
  });
});

test("a sub node runs the child workflow with its own run id and goes on with its output", async (t) => {
  const runs: string[] = [];
  const child = workflow("child").step("double", (input, ctx) => {
    runs.push(ctx.runId);
    return (input as number) * 2;
  });
  const parent = workflow("parent")
    .step("one", () => 21)
    .sub("kid", child)
    .step("last", (input) => ({ got: input }));
  await working(t, { workflows: [parent], journal: memoryJournal() }, async (worker) => {
    const done = await worker.start("parent", null, { id: "p-1" });
    assert.deepEqual(done.outcome, { status: "completed", output: { got: 42 } });
    assert.deepEqual(runs, ["p-1/kid.1"]);
    assert.equal((await worker.query("p-1/kid.1")).phase, "completed");
  });
});

test("a failed run compensates its completed steps in the reverse order, each undo given the step's output", async (t) => {
  const undone: Json[] = [];
  const flow = workflow("saga")
    .step("reserve", () => "room", { undo: (input) => void undone.push(["unreserve", input]) })
    .step("charge", () => "money", { undo: { id: "refund", fn: (input) => void undone.push(["refund", input]) } })
    .step("ship", () => {
      throw new FatalError("no truck");
    });
  await working(t, { workflows: [flow], journal: memoryJournal() }, async (worker) => {
    const done = await worker.start("saga", null, { id: "s-1" });
    assert.equal(done.outcome.status, "failed");
    assert.deepEqual(undone, [
      ["refund", "money"],
      ["unreserve", "room"],
    ]);
  });
});

test("cancel compensates a parked run and ends it cancelled, and query says where a run waits", async (t) => {
  const undone: string[] = [];
  const flow = workflow("wait")
    .step("hold", () => "held", { undo: () => void undone.push("released") })
    .waitForSignal("approval", "approved");
  await working(t, { workflows: [flow], journal: memoryJournal() }, async (worker) => {
    const parked = await worker.start("wait", null, { id: "w-1" });
    assert.deepEqual(parked.outcome, { status: "parked", wake: null, signals: ["approved"] });
    const status = await worker.query("w-1");
    assert.equal(status.phase, "parked");
    assert.deepEqual(
      status.tokens.map((token) => token.waiting),
      [{ type: "signal", name: "approved" }],
    );
    const ending = worker.result("w-1");
    const cancelled = await worker.cancel("w-1", "no longer needed");
    assert.deepEqual(cancelled.outcome, { status: "cancelled" });
    assert.deepEqual(await ending, { status: "cancelled" });
    assert.deepEqual(undone, ["released"]);
  });
});
