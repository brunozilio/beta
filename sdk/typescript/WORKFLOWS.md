# Workflows

Durable workflows in TypeScript, the second half of `@<name>/sdk`: [`README.md`](README.md) describes the first, agents. One `createEngine()` gives both, `engine.session(...)` and `engine.worker(...)`; each worker runs on an engine process of its own, started as `<name>-engine --runs`.

Where this SDK's types share a name with the agents' (`Hook`, `HookContext`, `HookEvent`, `HookResult`, `Outcome`), the package exports the workflow ones as `WorkflowHook`, `WorkflowHookContext`, `WorkflowHookEvent`, `WorkflowHookResult` and `RunOutcome`, and the run protocol's number as `RUN_PROTOCOL`.

 You write the workflow and its steps; the workflow engine (`<name>-engine`, built from this repository; `<name>` is the name in its `brand.toml`) decides what runs next from the run's journal and asks your process to run each step, keep each journal entry and answer each hook. The engine keeps nothing between two calls: a run's whole state is its journal, and the journal is yours.

No runtime dependency, Node 22 or later, `typescript` as the only development dependency.

## Install

From packages packed by hand (`scripts/npm.sh`, then `npm pack`): install `<name>-sdk-<version>.tgz` and the engine package for your machine, `<name>-sdk-<platform>-<version>.tgz` (`linux-x64`, `linux-arm64`, `darwin-x64`, `darwin-arm64`), side by side:

```sh
npm install ./<name>-sdk-0.1.0.tgz ./<name>-sdk-darwin-arm64-0.1.0.tgz
```

From a checkout: `make compile` installs `<name>-engine` in `~/.local/bin` and links the SDK; in your project, `npm link @<name>/sdk`.

The SDK starts the engine given as `binary`, else the one `<NAME>_BINARY` names (`<NAME>` the name upper-cased, hyphens as underscores), else the platform package's, else `<name>-engine` on the `PATH`.

## Quick start

```ts
import { FatalError, createEngine, eq, fileJournal, workflow } from "@<name>/sdk";

const order = workflow("order", { version: 1 })
  .step("charge", (input, ctx) => payments.charge(input, { idempotencyKey: ctx.idempotencyKey }), {
    retry: { maxAttempts: 5, initial: "1s", max: "30s" },
    startToCloseTimeout: "20s",
    undo: (charge) => payments.refund(charge),
  })
  .waitForSignal("approval", "payment_approved", { timeout: "2d" })
  .branch("approved", [{ when: eq("signals.payment_approved.ok", true), to: "ship" }])
  .step("cancel", () => { throw new FatalError("not approved"); })
  .step("ship", (_input, ctx) => shipping.send(ctx.state.input, ctx.idempotencyKey));

const engine = await createEngine();
const worker = await engine.worker({ workflows: [order], journal: fileJournal("./runs") });
await worker.recover();
const { run } = await worker.start("order", { amount: 120 }, { id: "order-1001" });
await worker.signal(run, "payment_approved", { ok: true });
console.log(await worker.result(run));
await engine.close();
```

`example/channel.ts` is a whole program: an order with a parallel fan-out, a retried charge with a breaker, compensations, a wait for `payment_approved` with a timeout, a reminder loop, a sleep and a hook that masks the card number. `npm test` compiles it and runs it against the engine. `npm run build` (and so `npm test`) empties `dist/` first, so a compiled test whose source was deleted never runs again.

## The builder

`workflow(name, { version, maxTransitions })` gives a builder. Each call adds a node, and sequential calls chain `next`, so the flow reads top to bottom. Every id is unique in the workflow (a step's id names its function, and `steps.<id>` is its last output in the state), holds no `/` and is best kept to letters, digits, `-` and `_`, since condition paths split on dots.

| Call | Node |
|---|---|
| `.step(id, fn, options?)` | runs `fn(input, ctx)`. Options: `retry: { maxAttempts, initial, factor, max, jitter }`, `startToCloseTimeout` (one attempt), `scheduleToCloseTimeout` (all attempts), `breaker: { key, failures, cooldown }`, `undo` (a function, or `{ id, fn, ...policy }`; its node is `undo-<id>` by default), `onError` (the node that takes over when the step fails for good). |
| `.parallel(id, { name: (b) => b.step(...)... }, { join })` | runs each branch, built in its own flow `b`, at the same time; `join` is `"all"` (the default), `"any"` or `{ count }`. A branch keeps to its own nodes and ends at its last; the flow goes on after the join. |
| `.branch(id, [{ when, to }...], { otherwise })` | goes to the first case whose condition holds; `otherwise` defaults to the next node added. A case may name an earlier node: that is a loop. |
| `.sleep(id, duration)` | a durable timer. |
| `.until(id, at)` | a durable timer until a `Date`, a time in ms, or a state path such as `input.deadline`. |
| `.waitForSignal(id, name, { timeout })` | waits for the signal `name`; a signal sent before the run gets there is taken at once and `signals.<name>` holds its payload, `null` included. Past `timeout` the flow goes on without it and `signals.<name>` is left absent, so a branch can test `exists("signals.<name>")`, which holds for a `null` payload too. |
| `.sub(id, workflow \| { workflow, version }, { onError })` | runs a child workflow with its own journal, run id `<run>/<id>.<visit>`. A child given as a workflow is registered with its parent. When the child fails, `onError` names the node that takes over with the failure as its input; without it the parent fails. |
| `.goto(node)` | sends the last node on to `node`, earlier or later; the next node added starts unlinked. A cycle must pass through a branch. |

Conditions: `eq`, `ne`, `lt`, `le`, `gt`, `ge`, `isIn`, `contains` take a path and a value, `exists` a path (it holds when the path is present, even with a `null` value), and `all`, `any`, `not` join them. A path starts with `input`, `steps` or `signals`. A rule richer than that is a step whose output a branch reads.

Durations are whole milliseconds or text: `"250ms"`, `"30s"`, `"5m"`, `"2h"`, `"7d"`, `"1w"`, `"1h30m"`.

`.definition()` gives the workflow as JSON, exactly as the engine reads it; `.steps()` the functions by node id. `defineWorkflow(json, steps)` takes a definition written as data (or drawn by a tool) and checks that every step node has a function and every function a step node. The builder throws at once on a duplicate id, a step without a function, a bad duration or path, and, in `.definition()`, on a `goto`, case, `otherwise` or `onError` that names no node; the engine checks the rest when the worker registers the workflow (every node reachable, a cycle through a branch, a compensation that is a step).

A step's input is what the node before it gave: the run's input for the first, a step's or child's output, after a parallel an object of each branch's last output by the branch's first node; sleeps, signals and branches pass it on. Any step reads the whole state in `ctx.state`.

## The worker

`createEngine(options?)` starts `<name>-engine --stdio` for sessions. `engine.worker({ workflows, journal, hooks?, telemetry?, breakers?, onNote?, onLate?, grace? })` starts one more engine process, `<name>-engine --runs`, says `hello` on it, registers the workflows and answers its calls; each worker has its own process, and `engine.close()` closes them all. `grace` (10s by default, at most 10 minutes) is how long the engine waits for a cancelled step to answer; an answer that comes later is dropped and reported to `onLate({ run, node, visit, attempt, key })`, or to `onNote` without it. It gives:

| Method | |
|---|---|
| `start(workflow, input?, { id?, version? })` | starts a run (a fresh UUID without `id`; the latest registered version without `version`) and carries it until it parks or ends; `{ run, outcome }`. Starting an id that already started the same way (the same input as given, even when a `RunStart` hook changed it) resumes it. |
| `resume(run)` | fires due timers and runs what is ready; `{ run, outcome }`. |
| `signal(run, name, payload?)` | records the signal and carries the run on; `{ run, outcome }`. |
| `cancel(run, reason?)` | compensates the completed steps and ends the run cancelled; `{ run, outcome }`. |
| `query(run)` | where the run stands (`phase`, `state`, `tokens`), writing nothing. |
| `result(run)` | settles with the `Outcome` when the run ends; rejects at once for a run the journal does not hold that no `start` of this worker is starting. |
| `recover()` | resumes every run the journal lists as open; call it once after a restart. |
| `close()` | clears the timers and aborts the steps in flight. |

An `Outcome` is `completed` (with `output`), `failed` (with `failure`), `cancelled`, or `parked` (with `wake`, the time of the earliest timer, and the `signals` awaited). The engine never sleeps: the worker arms a timer for each parked run's `wake` and resumes it then, again after every call, including `signal`.

`start` calls on one id go one at a time. `resume`, `signal` and `cancel` never wait behind another call: while one call carries a run (a step of it may be the one calling), `signal` and `cancel` record their event, the call in flight takes it before it answers, and they answer at once with `outcome: null`; `resume` answers the same way. `cancel` also aborts the run's steps in flight: their `ctx.signal` fires, their answers are ignored, and the call in flight compensates and answers `cancelled`. So a step may signal or cancel its own run. A child run may be signalled, cancelled or resumed by its own id, `<run>/<id>.<visit>`; the answer is the child's outcome, and once the child ends the engine carries its parent on in the same call (and the parent's parent, while each ends). The worker settles `result` of each parent carried on, and arms its wake when it parks.

A step gets `(input, ctx)`: `runId`, `workflow`, `version`, `node`, `visit` (new each time a loop comes back), `attempt`, `idempotencyKey`, `state`, `timeout`, `signal` (an `AbortSignal` aborted when the attempt passes its `startToCloseTimeout`, when its run is cancelled while it runs, or when the worker closes), `traceId`, `spanId` and `span(name, attributes, fn)`. What it returns, or resolves to, is its output (`undefined` is `null`; it must be JSON). An error it throws fails the attempt, retried as its policy says; a `FatalError(message, kind?)` fails it for good. An undo is a step too: it gets the compensated step's output as its input.

## Journals

A journal is `{ read(run), append(run, expected, entries), open() }`, synchronous or not. `append` writes all the entries or none, only when the run's journal still ends at `expected`, and otherwise throws a `ConflictError` (the engine then reads the journal again), so two workers never advance one run. `open()` lists the runs without `WorkflowCompleted`, `WorkflowFailed` or `WorkflowCancelled`. A journal stores entries as given; it never needs to understand them.

- `memoryJournal()` keeps them in the process, for tests and short-lived work.
- `fileJournal(dir)` keeps one append-only JSON-lines file per run in `dir` (made `0700`, files `0600`). The run id is encoded into the file name byte by byte (only letters, digits, `-` and `_` stay; a long id becomes a hash), so `/` and `..` never leave `dir`, and each file starts with a header naming its run. Each append holds a lock (`<file>.lock`, a folder holding one owner file named by a random token, naming the host and the process that holds it), checks the expected end, writes and `fsync`s the file (and the folder, for a new file). The lock is taken by renaming a folder prepared with its owner onto `<file>.lock`, which succeeds only while that is missing or empty, and a stale owner is removed by its exact name; so of any number of processes that find one stale lock, exactly one takes it and the others start over and get a `ConflictError` (`kind` `conflict`) while it holds, never removing a lock taken meanwhile. A last line torn by a crash is ignored and replaced by the next append. The lock is only meaningful on one machine: a lock left by a process of this host that is gone is taken over, but one held from another host is never taken over, since its process cannot be checked from here; the append fails saying which host and process hold it and which lock folder to delete once that process is surely gone. Share a journal folder between hosts only through a journal that locks across them (a database).

A database journal is the same three functions over a table keyed by run and sequence, with the uniqueness of `(run, seq)` as the conflict.

## Hooks

A hook is `{ event, steps?, run(event, ctx) }`, run in the order given, `steps` keeping it to those step nodes. It returns nothing or `{ block?, update?, notes? }`; each `update` reaches the next hook of the event, a `block` stops the rest, and every note reaches `onNote`. `ctx` carries the run, workflow, version, node, visit, attempt, the current span's ids and `span(name, attributes, fn)`.

| Event | Carries | `update` | `block` |
|---|---|---|---|
| `RunStart` | `input` | `{ input }` replaces the run's input (the journal keeps the input given too, so the same start again resumes) | refuses the start |
| `PreStep` | `input`, `state` | `{ input }` replaces the step's input | fails the attempt with kind `blocked` (rate limits, budgets); when a signal or cancel lands while an attempt is being scheduled, `PreStep` may fire again for it |
| `PostStep` | `output` | `{ output }` replaces it before it is written (masking) | stops later hooks |
| `StepError` | `failure` | `{ failure }` replaces it, for one to mark it fatal | stops later hooks |
| `Transition` | `from`, `to`, `diff` | nothing | stops later hooks |
| `Parked` | `wake`, `signals` | nothing | stops later hooks |
| `Resumed` | `at` | nothing | stops later hooks |
| `RunEnd` | `outcome` | nothing | stops later hooks |

A hook that throws blocks at `PreStep` and is a note elsewhere.

## Telemetry

With `telemetry: { endpoint, headers?, attributes? }` (`https://`, or `http://` to the loopback), the engine posts OTLP JSON to `<endpoint>/v1/traces` (a span per run call, one per step attempt, the transitions as span events) and the step counts, failures and durations to `<endpoint>/v1/metrics` when each call ends; a failed post is one note. `ctx.span(name, attributes, fn)` in a step or a hook files a span of your own under the attempt's span (or the hook's), with its time and its error; without telemetry it only runs `fn`.

## What is guaranteed

- **A step runs at least once, not exactly once.** The engine writes `StepScheduled` before it asks for the step and `StepCompleted` after. If the process dies in between, `recover()` runs the step again, with the **same attempt and the same idempotency key**. A new attempt after a failure has a new key. Pass `ctx.idempotencyKey` to every API a step changes the world through, or make the step idempotent by itself.
- **A completed step never runs again.** Its output is in the journal, and a replay reads it from there. `test/durability.test.ts` kills the engine in the middle of a run and recovers it with a new engine.
- **Timers and signals are durable.** A sleep's due time, a retry's delay and a signal's payload are in the journal; a run parked across a restart is carried on by `recover()`, which also fires what came due meanwhile.
- **One writer per run.** The journal's expected end refuses a second writer; with `fileJournal`, two processes of one host sharing a folder are kept apart by the lock file as well. Within one worker, one call carries a run at a time; signals and cancels sent meanwhile are recorded and taken by it, never lost.
- **What is not durable**: a run nobody resumes stays parked. The worker's timers live in its process, so after a restart call `recover()`. A step that ignores its `AbortSignal` keeps running after its timeout or its run's cancel; an answer that comes within the `grace` is ignored, and one that comes later is dropped and reported to `onLate`. The memory journal ends with the process.
- **Versions**: a run is always decided with the definition of the version it started with. Change a workflow only under a new version, and keep the old one registered while its runs are open.

## Steps that call an agent

A step may do anything a program can, including starting an agent through the same engine and returning its answer. The engine only records what the step returned; the agent's own conversation is the core's to keep.

```ts
import { createEngine, defineAgent, workflow } from "@<name>/sdk";

const agents = await createEngine();
const reviewer = defineAgent({ name: "reviewer", description: "Reviews a change", instructions: "Review the diff you are given.", model: opus });

const review = workflow("review").step("ask", async (input, ctx) => {
  const session = await agents.session({ id: `review-${ctx.idempotencyKey}`, root: "/work", agent: reviewer });
  try {
    const answer = await session.send(`Review this change:\n${String(input)}`);
    return { verdict: answer.text };
  } finally {
    await session.close();
  }
}, { startToCloseTimeout: "10m", retry: { maxAttempts: 2 } });
```

Naming the session after the idempotency key keeps a step that runs again after a crash on the same conversation, when the channel resumes it.

## The boundary

| Stays in the engine | Is the channel's |
|---|---|
| reading a definition, checking it, deciding what runs next from the history (pure) | the workflows, written with the builder or as data |
| idempotency keys, retries and their delays, time limits, breakers' rules | every step function and what it calls |
| parallel joins, branches, loops, sleeps, signal waits, child runs | when to resume: the worker's timers, `recover()` after a restart |
| compensation order and cancellation | the undo functions |
| the hook events and their order | every hook: masking, rate limits, budgets, logs |
| the journal's events and their order, the conflict rule | where the journal lives: memory, files, a database |
| telemetry spans and metrics, posted to the collector given | the collector, its headers, the channel's own spans |

## Packages

`scripts/npm.sh` writes `dist/npm/sdk` (`@<name>/sdk`) and one `dist/npm/sdk-<platform>` (`@<name>/sdk-<platform>`, with `bin/<name>-engine`) per engine built; `npm pack` in each folder makes its `.tgz`, and releases carry none. The SDK names no platform package as a dependency, so nothing is fetched from a registry.
