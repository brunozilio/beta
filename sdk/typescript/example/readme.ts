import { FatalError, createEngine, eq, memoryJournal, workflow } from "../src/index";
import type { Json, StepContext } from "../src/index";

const short = (ctx: StepContext) => ctx.idempotencyKey.slice(0, 8);
const reserveStock = (_input: Json, ctx: StepContext) => ({ reservation: `res-${short(ctx)}` });
const releaseStock = (reserved: Json) => void console.log("released", reserved);
const chargeCard = (_input: Json, ctx: StepContext) => ({ charge: `ch-${short(ctx)}`, amount: (ctx.state.input as { amount: number }).amount });
const refund = (charged: Json) => void console.log("refunded", charged);
const ship = (_input: Json, ctx: StepContext) => ({ tracking: `track-${ctx.runId}` });

export const order = workflow("order", { version: 1 })
  .step("reserve", reserveStock, { undo: releaseStock })
  .step("charge", chargeCard, { retry: { maxAttempts: 5, initial: "1s", jitter: 0.2 }, undo: refund })
  .waitForSignal("approval", "payment_approved", { timeout: "7d" })
  .branch("approved", [{ when: eq("signals.payment_approved.ok", true), to: "ship" }])
  .step("decline", () => {
    throw new FatalError("the payment was not approved");
  })
  .step("ship", ship);

export async function main(): Promise<void> {
  const engine = await createEngine();
  try {
    const worker = await engine.worker({ workflows: [order], journal: memoryJournal() });
    const { run } = await worker.start("order", { sku: "A1", amount: 120 });
    await worker.signal(run, "payment_approved", { ok: true });
    console.log(await worker.result(run));
  } finally {
    await engine.close();
  }
}
