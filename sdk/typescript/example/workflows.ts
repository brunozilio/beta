import { FatalError, createEngine, exists, fileJournal, workflow } from "../src/index";
import type { Duration, Json, StepContext, WorkflowHook as Hook } from "../src/index";

export interface Order {
  id: string;
  card: string;
  amount: number;
  items: string[];
  email: string;
}

export interface Shop {
  reserve(items: string[], key: string): Promise<string>;
  release(reservation: string): Promise<void>;
  charge(card: string, amount: number, key: string, signal: AbortSignal): Promise<{ charge: string; card: string }>;
  refund(charge: string): Promise<void>;
  remind(email: string, time: number): Promise<void>;
  pack(order: string): Promise<string>;
  ship(parcel: string, key: string): Promise<string>;
}

export interface Timing {
  approval: Duration;
  coolOff: Duration;
  reminders: number;
}

const DAYS: Timing = { approval: "2d", coolOff: "1h", reminders: 3 };

function order(ctx: StepContext): Order {
  return ctx.state.input as unknown as Order;
}

export function orderWorkflow(shop: Shop, timing: Timing = DAYS) {
  return workflow("order", { version: 1 })
    .step("validate", (input) => {
      const given = input as unknown as Order;
      if (!(given.amount > 0) || given.items.length === 0) throw new FatalError("an order needs items and a positive amount", "invalid");
      return { valid: true };
    })
    .parallel("prepare", {
      stock: (b) =>
        b.step("reserve", async (_input, ctx) => ({ reservation: await shop.reserve(order(ctx).items, ctx.idempotencyKey) }), {
          undo: async (output) => shop.release((output as { reservation: string }).reservation),
        }),
      payment: (b) =>
        b.step("charge", async (_input, ctx) => shop.charge(order(ctx).card, order(ctx).amount, ctx.idempotencyKey, ctx.signal), {
          retry: { maxAttempts: 5, initial: "1s", factor: 2, max: "30s", jitter: 0.2 },
          startToCloseTimeout: "20s",
          breaker: { key: "payments", failures: 10, cooldown: "1m" },
          undo: { id: "refund", fn: async (output) => shop.refund((output as { charge: string }).charge), retry: { maxAttempts: 10 } },
        }),
    })
    .waitForSignal("approval", "payment_approved", { timeout: timing.approval })
    .branch("approved", [{ when: exists("signals.payment_approved"), to: "pack" }])
    .step("remind", async (_input, ctx) => {
      if (ctx.visit > timing.reminders) throw new FatalError(`the payment was not approved after ${timing.reminders} reminders`, "unapproved");
      await shop.remind(order(ctx).email, ctx.visit);
      return { reminded: ctx.visit };
    })
    .goto("approval")
    .step("pack", async (_input, ctx) => ({ parcel: await shop.pack(order(ctx).id) }))
    .sleep("cool-off", timing.coolOff)
    .step("ship", async (_input, ctx) => {
      const parcel = (ctx.state.steps.pack as { parcel: string }).parcel;
      return { tracking: await shop.ship(parcel, ctx.idempotencyKey) };
    });
}

export const masking: Hook = {
  event: "PostStep",
  steps: ["charge"],
  run: (event) => {
    if (event.type !== "PostStep") return;
    const output = event.output as { [key: string]: Json };
    const card = String(output.card ?? "");
    return { update: { output: { ...output, card: `**** ${card.slice(-4)}` } }, notes: ["masked the card number"] };
  },
};

export async function main(shop: Shop, folder: string): Promise<void> {
  const engine = await createEngine();
  try {
    const worker = await engine.worker({
      workflows: [orderWorkflow(shop)],
      journal: fileJournal(folder),
      hooks: [masking],
      onNote: (run, note) => console.log(`${run}: ${note}`),
    });
    for (const recovered of await worker.recover()) console.log(`recovered ${recovered.run}: ${recovered.outcome?.status ?? recovered.error}`);
    const placed: Order = { id: "1001", card: "4242424242424242", amount: 120, items: ["lamp"], email: "ann@example.com" };
    const { run, outcome } = await worker.start("order", placed as unknown as Json, { id: `order-${placed.id}` });
    console.log(`${run} is ${outcome.status}`);
    await worker.signal(run, "payment_approved", { by: "risk-team" });
    console.log(await worker.result(run));
  } finally {
    await engine.close();
  }
}
