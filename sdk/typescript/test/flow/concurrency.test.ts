import assert from "node:assert/strict";
import { test } from "node:test";
import { FatalError, exists, memoryJournal, workflow } from "../../src/flow/index";
import type { Hook, Json, LateStep, Worker } from "../../src/flow/types";
import { gate, later, working } from "./started";

test("a step may signal its own run, and the call in flight takes the signal", async (t) => {
  let worker: Worker | undefined;
  const flow = workflow("self")
    .step("ask", async (_input, ctx) => {
      const sent = await worker!.signal(ctx.runId, "answered", { by: "the step" });
      return { outcome: sent.outcome === null ? null : sent.outcome.status };
    })
    .waitForSignal("wait", "answered")
    .step("after", (_input, ctx) => ({ got: ctx.state.signals.answered, asked: ctx.state.steps.ask }));
  await working(t, { workflows: [flow], journal: memoryJournal() }, async (given) => {
    worker = given;
    const done = await given.start("self", null, { id: "self-1" });
    assert.deepEqual(done.outcome, { status: "completed", output: { got: { by: "the step" }, asked: { outcome: null } } });
  });
});

test("a cancel while a step runs aborts that step, ignores its answer and compensates", async (t) => {
  const ran: string[] = [];
  const started = gate();
  const flow = workflow("trip")
    .step("book", () => void ran.push("book"), { undo: () => void ran.push("unbook") })
    .step("hold", (_input, ctx) => {
      ran.push("hold");
      started.open();
      return new Promise<Json>((_, reject) =>
        ctx.signal.addEventListener("abort", () => {
          ran.push(`aborted: ${String((ctx.signal.reason as Error).message)}`);
          reject(ctx.signal.reason);
        }),
      );
    })
    .step("after", () => void ran.push("after"));
  await working(t, { workflows: [flow], journal: memoryJournal() }, async (worker) => {
    const starting = worker.start("trip", null, { id: "trip-1" });
    await started.opened;
    const cancelled = await worker.cancel("trip-1", "changed my mind");
    assert.deepEqual(cancelled, { run: "trip-1", outcome: null });
    assert.deepEqual((await starting).outcome, { status: "cancelled" });
    assert.deepEqual(await worker.result("trip-1"), { status: "cancelled" });
    assert.equal(ran.length, 4, JSON.stringify(ran));
    assert.deepEqual([ran[0], ran[1], ran[3]], ["book", "hold", "unbook"]);
    assert.match(ran[2], /^aborted: .*cancelled/);
  });
});

test("the result of a run that was never started rejects instead of waiting forever", async (t) => {
  const flow = workflow("one").step("a", () => 1);
  await working(t, { workflows: [flow], journal: memoryJournal() }, async (worker) => {
    await assert.rejects(worker.result("nobody"), /has not started/);
    const [done, outcome] = await Promise.all([worker.start("one", null, { id: "one-1" }), worker.result("one-1")]);
    assert.deepEqual(outcome, done.outcome);
  });
});

test("a signal with a null payload is present in the state and a timed-out wait leaves its name absent", async (t) => {
  const flow = workflow("wait")
    .waitForSignal("approval", "approved", { timeout: "100ms" })
    .branch("came", [{ when: exists("signals.approved"), to: "came-in" }])
    .step("timed-out", (_input, ctx) => ({ signals: ctx.state.signals }))
    .goto("end")
    .step("came-in", (_input, ctx) => ({ signals: ctx.state.signals }))
    .step("end", (input) => input);
  await working(t, { workflows: [flow], journal: memoryJournal() }, async (worker) => {
    await worker.start("wait", null, { id: "null-1" });
    const signalled = await worker.signal("null-1", "approved", null);
    assert.deepEqual(signalled.outcome, { status: "completed", output: { signals: { approved: null } } });
    await worker.start("wait", null, { id: "none-1" });
    assert.deepEqual(await worker.result("none-1"), { status: "completed", output: { signals: {} } });
  });
});

test("a failed child with onError hands its failure to that node and the parent goes on", async (t) => {
  const child = workflow("charge-card").step("charge", () => {
    throw new FatalError("card declined", "declined");
  });
  const parent = workflow("checkout")
    .sub("pay", child, { onError: "fallback" })
    .step("ship", () => "shipped")
    .goto("done")
    .step("fallback", (input) => ({ fellBack: (input as { kind: string }).kind }))
    .step("done", (input) => input);
  await working(t, { workflows: [parent], journal: memoryJournal() }, async (worker) => {
    const done = await worker.start("checkout", null, { id: "co-1" });
    assert.deepEqual(done.outcome, { status: "completed", output: { fellBack: "declined" } });
  });
  assert.throws(() => workflow("bad").sub("pay", child, { onError: "nowhere" }).definition(), /nowhere/);
});

test("a start repeated after a RunStart hook rewrote the input resumes, and another input is refused", async (t) => {
  let ran = 0;
  const flow = workflow("stamped").step("a", (input) => {
    ran += 1;
    return input;
  });
  const stamp: Hook = { event: "RunStart", run: (event) => (event.type === "RunStart" ? { update: { input: { stamped: event.input } } } : undefined) };
  await working(t, { workflows: [flow], journal: memoryJournal(), hooks: [stamp] }, async (worker) => {
    const first = await worker.start("stamped", 7, { id: "s-1" });
    assert.deepEqual(first.outcome, { status: "completed", output: { stamped: 7 } });
    assert.deepEqual(await worker.start("stamped", 7, { id: "s-1" }), first);
    await assert.rejects(worker.start("stamped", 8, { id: "s-1" }), /another start/);
    assert.equal(ran, 1);
  });
});

test("a step that answers after the grace is reported through onLate with its key", async (t) => {
  const lates: LateStep[] = [];
  const flow = workflow("stubborn").step(
    "slow",
    () => {
      const until = Date.now() + 300;
      while (Date.now() < until) Math.sqrt(until);
      return "too late";
    },
    { startToCloseTimeout: "50ms" },
  );
  await working(t, { workflows: [flow], journal: memoryJournal(), grace: 0, onLate: (late) => void lates.push(late) }, async (worker) => {
    const done = await worker.start("stubborn", null, { id: "late-1" });
    assert.equal(done.outcome.status, "failed");
    for (let tries = 0; lates.length === 0 && tries < 100; tries += 1) await later(20);
    assert.equal(lates.length, 1);
    assert.equal(lates[0].run, "late-1");
    assert.equal(lates[0].node, "slow");
    assert.equal(typeof lates[0].key, "string");
  });
});

test("a child signalled by its own id carries its parent on once it ends, and the parent's result settles", async (t) => {
  const child = workflow("approval")
    .waitForSignal("wait", "approved")
    .step("record", (_input, ctx) => ctx.state.signals.approved);
  const parent = workflow("order")
    .sub("approve", child)
    .step("ship", (input) => ({ shipped: input }));
  await working(t, { workflows: [parent], journal: memoryJournal() }, async (worker) => {
    const parked = await worker.start("order", null, { id: "o-1" });
    assert.equal(parked.outcome.status, "parked");
    const result = worker.result("o-1");
    const signalled = await worker.signal("o-1/approve.1", "approved", "ann");
    assert.deepEqual(signalled, { run: "o-1/approve.1", outcome: { status: "completed", output: "ann" } });
    assert.deepEqual(await result, { status: "completed", output: { shipped: "ann" } });
    assert.equal((await worker.query("o-1")).phase, "completed");
  });
});

test("a parent carried on by its child's signal that parks on a timer is woken by the worker at its wake", async (t) => {
  const child = workflow("approval")
    .waitForSignal("wait", "approved")
    .step("record", (_input, ctx) => ctx.state.signals.approved);
  const parent = workflow("order")
    .sub("approve", child)
    .sleep("cool", 30)
    .step("ship", (input) => ({ shipped: input }));
  await working(t, { workflows: [parent], journal: memoryJournal() }, async (worker) => {
    await worker.start("order", null, { id: "o-2" });
    const result = worker.result("o-2");
    const signalled = await worker.signal("o-2/approve.1", "approved", "bo");
    assert.equal(signalled.outcome?.status, "completed");
    assert.equal((await worker.query("o-2")).phase, "parked");
    assert.deepEqual(await result, { status: "completed", output: { shipped: "bo" } });
  });
});
