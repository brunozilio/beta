import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { createEngine, fileJournal, workflow } from "../../src/flow/index";
import type { Json, StepFunction } from "../../src/flow/types";
import { gate, program, started } from "./started";
import { NAME } from "../../src/brand";

interface Seen {
  node: string;
  attempt: number;
  key: string;
}

function flow(seen: Seen[], blocking: StepFunction) {
  const step =
    (output: Json): StepFunction =>
    (_input, ctx) => {
      seen.push({ node: ctx.node, attempt: ctx.attempt, key: ctx.idempotencyKey });
      return output;
    };
  return workflow("durable")
    .step("a", step("a done"))
    .step("b", (input, ctx) => {
      seen.push({ node: ctx.node, attempt: ctx.attempt, key: ctx.idempotencyKey });
      return blocking(input, ctx);
    })
    .step("c", step("c done"));
}

test("a run left half done by an engine that died is recovered by a new engine without running its completed steps again", async (t) => {
  const first = await started(t);
  if (first === null) return;
  const dir = mkdtempSync(join(tmpdir(), `${NAME}-durable-`));
  try {
    const before: Seen[] = [];
    const reached = gate();
    const hanging: StepFunction = () => {
      reached.open();
      return new Promise<Json>(() => undefined);
    };
    const crashed = await first.worker({ workflows: [flow(before, hanging)], journal: fileJournal(dir) });
    const running = crashed.start("durable", null, { id: "order/42" });
    await reached.opened;
    process.kill(first.pid ?? 0, "SIGKILL");
    await assert.rejects(running, /the engine stopped/);
    await first.close();
    assert.deepEqual(
      before.map((seen) => seen.node),
      ["a", "b"],
    );

    const after: Seen[] = [];
    const second = await createEngine({ binary: program });
    try {
      const worker = await second.worker({ workflows: [flow(after, () => "b done")], journal: fileJournal(dir) });
      const recovered = await worker.recover();
      assert.deepEqual(recovered, [{ run: "order/42", outcome: { status: "completed", output: "c done" } }]);
      assert.deepEqual(
        after.map((seen) => seen.node),
        ["b", "c"],
      );
      assert.deepEqual(after[0], before[1]);
      assert.deepEqual(await worker.recover(), []);
    } finally {
      await second.close();
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
