import assert from "node:assert/strict";
import { test } from "node:test";
import { exists, memoryJournal, workflow } from "../../src/flow/index";
import { working } from "./started";

test("a short sleep parks the run and the worker's timer resumes it at its wake", async (t) => {
  const flow = workflow("nap")
    .step("before", () => Date.now())
    .sleep("rest", "150ms")
    .step("after", () => Date.now());
  await working(t, { workflows: [flow], journal: memoryJournal() }, async (worker) => {
    const parked = await worker.start("nap", null, { id: "nap-1" });
    assert.equal(parked.outcome.status, "parked");
    const wake = parked.outcome.status === "parked" ? parked.outcome.wake : null;
    assert.ok(wake !== null && wake > Date.now() - 50);
    const done = await worker.result("nap-1");
    assert.equal(done.status, "completed");
    const status = await worker.query("nap-1");
    const before = status.state.steps.before as number;
    const after = status.state.steps.after as number;
    assert.ok(after - before >= 150, `${after - before}`);
  });
});

test("until waits for a moment the input names", async (t) => {
  const flow = workflow("later")
    .until("deadline", "input.at")
    .step("done", () => "on time");
  await working(t, { workflows: [flow], journal: memoryJournal() }, async (worker) => {
    const at = Date.now() + 100;
    const parked = await worker.start("later", { at }, { id: "later-1" });
    assert.deepEqual(parked.outcome, { status: "parked", wake: at, signals: [] });
    assert.deepEqual(await worker.result("later-1"), { status: "completed", output: "on time" });
  });
});

test("a signal carries a parked run on with its payload, and one sent early is taken when the run gets there", async (t) => {
  const flow = workflow("approve")
    .waitForSignal("approval", "approved")
    .step("ship", (_input, ctx) => ({ by: ctx.state.signals.approved }));
  const early = workflow("early")
    .sleep("first", "100ms")
    .waitForSignal("approval", "approved")
    .step("ship", () => "shipped");
  await working(t, { workflows: [flow, early], journal: memoryJournal() }, async (worker) => {
    const parked = await worker.start("approve", null, { id: "a-1" });
    assert.deepEqual(parked.outcome, { status: "parked", wake: null, signals: ["approved"] });
    const done = await worker.signal("a-1", "approved", { who: "ann" });
    assert.deepEqual(done.outcome, { status: "completed", output: { by: { who: "ann" } } });
    const sleeping = await worker.start("early", null, { id: "e-1" });
    assert.equal(sleeping.outcome.status, "parked");
    const still = await worker.signal("e-1", "approved", null);
    assert.equal(still.outcome?.status, "parked");
    assert.deepEqual(await worker.result("e-1"), { status: "completed", output: "shipped" });
  });
});

test("a signal wait with a timeout goes on without the signal once the worker's timer fires it", async (t) => {
  const flow = workflow("timed")
    .waitForSignal("approval", "approved", { timeout: "100ms" })
    .branch("got", [{ when: exists("signals.approved"), to: "ship" }])
    .step("expire", () => "expired")
    .goto("end")
    .step("ship", () => "shipped")
    .step("end", (input) => input);
  await working(t, { workflows: [flow], journal: memoryJournal() }, async (worker) => {
    const parked = await worker.start("timed", null, { id: "t-1" });
    assert.equal(parked.outcome.status, "parked");
    assert.deepEqual(await worker.result("t-1"), { status: "completed", output: "expired" });
    await worker.start("timed", null, { id: "t-2" });
    const done = await worker.signal("t-2", "approved", true);
    assert.deepEqual(done.outcome, { status: "completed", output: "shipped" });
  });
});
