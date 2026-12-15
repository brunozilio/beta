# Workflow engine

A durable workflow engine in Rust with a TypeScript SDK. The engine interprets a workflow graph and keeps an append-only event log; every step, journal and middleware belongs to the program that uses it and is reached over a pair of byte streams.

```ts
import { FatalError, createEngine, eq, memoryJournal, workflow } from "@<name>/sdk";
import type { Json, StepContext } from "@<name>/sdk";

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
```

`sdk/typescript/example/readme.ts` is this example, compiled and run by the SDK's `npm test`.

## What it does

- Linear flows, parallel fan-out and fan-in, sub-workflows and conditional cycles, defined in code or as JSON: both are the same definition.
- Durable by event sourcing: a run's state is its journal. The engine keeps nothing in memory between two calls, so a run survives the death of any process.
- Every step attempt carries a deterministic idempotency key.
- Durable timers, external signals, queries, and saga compensation in reverse order.
- Per-step retry with exponential backoff and jitter, timeouts, circuit breakers, a transition limit and deadlock detection.
- Definition versions: a run is always decided with the version it started with.
- OpenTelemetry traces and metrics, and a hook pipeline around every step and transition.

A step is an ordinary function, so it may call anything, an agent run through the engine core's SDK (https://github.com/brunozilio/beta) included.

## Layout

- `crates/sdk` the contracts, `crates/runtime` the pure decider, `crates/harness` the run, `crates/telemetry`, `crates/wire` the envelope, `crates/serve` the run protocol (`crates/serve/PROTOCOL.md`).
- `engine/stdio` the program `<name>-engine` (`<name>` being the name in `brand.toml`), `engine/machine` its machine adapters.
- `sdk/typescript` the SDK, `@<name>/sdk` (`sdk/typescript/README.md`).

`CLAUDE.md` holds the architecture and the rules of the code.

## Build

```sh
make check
make sdk-check
make compile
```

`make check` formats, lints and tests the Rust workspace; `make sdk-check` builds the engine and tests the SDK against it (Node 22 or later); `make compile` installs `<name>-engine` in `~/.local/bin` and links the SDK.
