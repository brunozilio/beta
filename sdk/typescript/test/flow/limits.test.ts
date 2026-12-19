import assert from "node:assert/strict";
import { createServer } from "node:http";
import { test } from "node:test";
import { memoryJournal, workflow } from "../../src/flow/index";
import type { Json } from "../../src/flow/types";
import { working } from "./started";

test("an attempt past its start-to-close time is aborted through its signal and tried again", async (t) => {
  const reasons: string[] = [];
  const flow = workflow("slow").step(
    "wait",
    (_input, ctx) => {
      if (ctx.attempt > 1) return "fast enough";
      assert.equal(ctx.timeout, 200);
      return new Promise<Json>((_done, failed) => {
        ctx.signal.addEventListener("abort", () => {
          reasons.push(String(ctx.signal.reason));
          failed(ctx.signal.reason);
        });
      });
    },
    { startToCloseTimeout: "200ms", retry: { maxAttempts: 2, initial: 1, max: 1 } },
  );
  await working(t, { workflows: [flow], journal: memoryJournal() }, async (worker) => {
    const began = Date.now();
    await worker.start("slow", null, { id: "slow-1" });
    assert.deepEqual(await worker.result("slow-1"), { status: "completed", output: "fast enough" });
    assert.ok(Date.now() - began < 5_000);
    assert.equal(reasons.length, 1);
    assert.match(reasons[0], /did not answer within 200 ms/);
  });
});

test("hooks replace the input, mask an output, block a step, mark a failure fatal, and their notes reach onNote", async (t) => {
  const notes: string[] = [];
  const seen: string[] = [];
  let tries = 0;
  const flow = workflow("hooked")
    .step("card", (input) => ({ card: "4242424242424242", amount: (input as { amount: number }).amount }))
    .step(
      "risky",
      () => {
        tries += 1;
        throw new Error("flaky");
      },
      { retry: { maxAttempts: 5, initial: 1, max: 1 } },
    );
  const blocked = workflow("blocked").step("forbidden", () => "ran");
  await working(
    t,
    {
      workflows: [flow, blocked],
      journal: memoryJournal(),
      onNote: (_run, note) => notes.push(note),
      hooks: [
        { event: "RunStart", run: (event) => (event.type === "RunStart" ? { update: { input: { amount: 7 } } } : undefined) },
        { event: "PostStep", steps: ["card"], run: () => ({ update: { output: { card: "****" } }, notes: ["masked the card"] }) },
        { event: "PostStep", steps: ["card"], run: (event) => void seen.push(JSON.stringify(event)) },
        { event: "StepError", run: (event) => (event.type === "StepError" ? { update: { failure: { ...event.failure, fatal: true } } } : undefined) },
        { event: "PreStep", steps: ["forbidden"], run: () => ({ block: "not today" }) },
        {
          event: "RunEnd",
          run: () => {
            throw new Error("the log is down");
          },
        },
      ],
    },
    async (worker) => {
      const done = await worker.start("hooked", { amount: 1 }, { id: "h-1" });
      assert.equal(done.outcome.status, "failed");
      assert.equal(tries, 1);
      const status = await worker.query("h-1");
      assert.deepEqual(status.state.input, { amount: 7 });
      assert.deepEqual(status.state.steps.card, { card: "****" });
      assert.deepEqual(seen, [JSON.stringify({ type: "PostStep", output: { card: "****" } })]);
      const refused = await worker.start("blocked", null, { id: "h-2" });
      assert.equal(refused.outcome.status, "failed");
      assert.ok(refused.outcome.status === "failed" && refused.outcome.failure.message.includes("not today"), JSON.stringify(refused));
      assert.ok(notes.includes("masked the card"), JSON.stringify(notes));
      assert.ok(
        notes.some((note) => note.includes("the log is down")),
        JSON.stringify(notes),
      );
    },
  );
});

test("a span a step files lands under the span of its own attempt", async (t) => {
  const posted: string[] = [];
  const collector = createServer((request, response) => {
    let body = "";
    request.on("data", (chunk) => (body += new TextDecoder().decode(chunk)));
    request.on("end", () => {
      if (request.url === "/v1/traces") posted.push(body);
      response.writeHead(200, { "content-type": "application/json" });
      response.end("{}");
    });
  });
  await new Promise<void>((ready) => collector.listen(0, "127.0.0.1", ready));
  const address = collector.address();
  const port = typeof address === "object" && address !== null ? address.port : 0;
  const ids: string[] = [];
  const flow = workflow("traced").step("lookup", async (_input, ctx) => {
    ids.push(ctx.traceId, ctx.spanId);
    return ctx.span("fraud.check", { score: 0.1 }, async () => "clean");
  });
  try {
    await working(t, { workflows: [flow], journal: memoryJournal(), telemetry: { endpoint: `http://127.0.0.1:${port}` } }, async (worker) => {
      const done = await worker.start("traced", null, { id: "tr-1" });
      assert.deepEqual(done.outcome, { status: "completed", output: "clean" });
    });
    const [trace, span] = ids;
    assert.match(trace, /^[0-9a-f]{32}$/);
    assert.match(span, /^[0-9a-f]{16}$/);
    const body = posted.join("\n");
    assert.ok(body.includes("fraud.check"), body);
    assert.ok(body.includes(`"parentSpanId":"${span}"`), body);
  } finally {
    collector.close();
  }
});
