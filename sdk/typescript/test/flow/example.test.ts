import assert from "node:assert/strict";
import { test } from "node:test";
import { masking, orderWorkflow, type Shop } from "../../example/workflows";
import { memoryJournal } from "../../src/flow/index";
import type { Json } from "../../src/flow/types";
import { later, working } from "./started";

function shop(log: string[]): Shop {
  let declines = 1;
  return {
    reserve: async (items) => {
      log.push(`reserve ${items.join(",")}`);
      return "res-1";
    },
    release: async (reservation) => void log.push(`release ${reservation}`),
    charge: async (card, amount) => {
      if (declines-- > 0) throw new Error("gateway busy");
      log.push(`charge ${amount}`);
      return { charge: "ch-1", card };
    },
    refund: async (charge) => void log.push(`refund ${charge}`),
    remind: async (_email, time) => void log.push(`remind ${time}`),
    pack: async (id) => `parcel-${id}`,
    ship: async (parcel) => `track-${parcel}`,
  };
}

const placed: Json = { id: "7", card: "4242424242424242", amount: 30, items: ["lamp"], email: "a@example.com" };
const fast = { approval: "150ms", coolOff: "50ms", reminders: 2 };

test("the example order retries its charge, masks the card, loops on reminders until approved and ships after its sleep", async (t) => {
  const log: string[] = [];
  const flow = orderWorkflow(shop(log), fast);
  await working(t, { workflows: [flow], journal: memoryJournal(), hooks: [masking] }, async (worker) => {
    const parked = await worker.start("order", placed, { id: "order-7" });
    assert.equal(parked.outcome.status, "parked");
    while (!log.includes("remind 1")) await later(20);
    const masked = await worker.query("order-7");
    assert.deepEqual(masked.state.steps.charge, { charge: "ch-1", card: "**** 4242" });
    await worker.signal("order-7", "payment_approved", { by: "risk" });
    assert.deepEqual(await worker.result("order-7"), { status: "completed", output: { tracking: "track-parcel-7" } });
    assert.ok(log.includes("remind 1"), JSON.stringify(log));
    assert.ok(!log.some((line) => line.startsWith("refund")));
  });
});

test("the example order that is never approved fails after its reminders and compensates in reverse order", async (t) => {
  const log: string[] = [];
  await working(t, { workflows: [orderWorkflow(shop(log), fast)], journal: memoryJournal(), hooks: [masking] }, async (worker) => {
    await worker.start("order", placed, { id: "order-8" });
    const ended = await worker.result("order-8");
    assert.equal(ended.status, "failed");
    assert.ok(ended.status === "failed" && ended.failure.message.includes("not approved"), JSON.stringify(ended));
    assert.deepEqual(
      log.filter((line) => /^(remind|refund|release)/.test(line)),
      ["remind 1", "remind 2", "refund ch-1", "release res-1"],
    );
  });
});
