# betaflow

A durable workflow engine in Rust with a TypeScript SDK. The engine interprets a workflow graph and keeps an append-only event log; every step, journal and middleware belongs to the program that uses it and is reached over a pair of byte streams.

```ts
import { createEngine, workflow, memoryJournal, eq } from "@betaflow/sdk";

const order = workflow("order", { version: 1 })
  .step("reserve", reserveStock, { undo: releaseStock })
  .step("charge", chargeCard, { retry: { maxAttempts: 5, initial: "1s", jitter: 0.2 }, undo: refund })
  .waitForSignal("approval", "payment_approved", { timeout: "7d" })
  .branch("approved", [{ when: eq("signals.payment_approved.ok", true), to: "ship" }], { otherwise: "charge" })
  .step("ship", ship);

const engine = await createEngine();
const worker = await engine.worker({ workflows: [order], journal: memoryJournal() });
const { run } = await worker.start("order", { sku: "A1", amount: 120 });
await worker.signal(run, "payment_approved", { ok: true });
console.log(await worker.result(run));
```

## What it does

- Linear flows, parallel fan-out and fan-in, sub-workflows and conditional cycles, defined in code or as JSON: both are the same definition.
- Durable by event sourcing: a run's state is its journal. The engine keeps nothing in memory between two calls, so a run survives the death of any process.
- Every step attempt carries a deterministic idempotency key.
- Durable timers, external signals, queries, and saga compensation in reverse order.
- Per-step retry with exponential backoff and jitter, timeouts, circuit breakers, a transition limit and deadlock detection.
- Definition versions: a run is always decided with the version it started with.
- OpenTelemetry traces and metrics, and a hook pipeline around every step and transition.

A step is an ordinary function, so it may call anything, an agent run through `@beta/sdk` included.

## Layout

- `crates/sdk` the contracts, `crates/runtime` the pure decider, `crates/harness` the run, `crates/telemetry`, `crates/wire` the envelope, `crates/serve` the run protocol (`crates/serve/PROTOCOL.md`).
- `engine/stdio` the program `betaflow-engine`, `engine/machine` its machine adapters.
- `sdk/typescript` the SDK, `@betaflow/sdk` (`sdk/typescript/README.md`).

`CLAUDE.md` holds the architecture and the rules of the code.

## Build

```sh
make check
make sdk-check
make compile
```

`make check` formats, lints and tests the Rust workspace; `make sdk-check` builds the engine and tests the SDK against it (Node 22 or later); `make compile` installs `betaflow-engine` in `~/.local/bin` and links the SDK.
