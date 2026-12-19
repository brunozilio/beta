# Workflow engine

A durable workflow engine in Rust with a TypeScript SDK. Mechanism only: the engine interprets a workflow graph and keeps an event log; it never runs a step, reads a file or knows a database. Every step, journal and middleware is a channel's, reached over the wire.

This repository holds the contracts (`crates/sdk`), the mechanism (`crates/runtime`, the pure decider; `crates/harness`, the run), telemetry (`crates/telemetry`), the envelope (`crates/wire`), the run protocol the engine speaks (`crates/serve`), the small crates they share (`json`, `sys`, `testkit`) and the rule helpers (`crates/rules`); the engine program `<name>-engine` (`engine/stdio`) with its machine adapters (`engine/machine`); and the TypeScript SDK (`sdk/typescript/`) a channel builds workflows and runs the engine with. It is independent of https://github.com/brunozilio/beta: the same structure and rules, its own copies of every crate, no dependency on it.

A step is a channel's function, so it may do anything a program can: call an API, or start an agent through the engine core's SDK (https://github.com/brunozilio/beta) and return its answer. The engine only records what the step returned.

## Commands

- `make check` runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`. All of them must pass before a change is done.
- `make sdk-check` builds the engine program and runs the TypeScript SDK's checks in `sdk/typescript/` (`npm ci`, a strict `tsc` build and `node --test`, the end-to-end tests starting that program through `<NAME>_BINARY`). Node 22 or later.
- `make engine`, `make engine-linux`, `make engine-<platform>`, `make npm`, `make compile`, `make hooks` and `make deliver` work as in the engine core (`Makefile`, `scripts/`).
- `<NAME>_LOG_LEVEL` (`off` by default, `error`, `info` or `debug`) logs every HTTP exchange the engine makes to `<home>/logs/<name>.log` (`engine/machine/src/log/`), secrets written `[hidden]`.

## Brand

The name comes from `brand.toml` at the root (`name = "<name>"`, `coauthor = "<Name> <<name>@agent.invalid>"`), read at compile time by `sys::brand` through `BRAND_TOML` (`.cargo/config.toml`). It gives the engine program (`<name>-engine`), the npm packages (`@<name>/sdk`, `@<name>/sdk-<platform>`), the telemetry service and scope, `home()` (`~/.<name>`) and `variable(suffix)` (`<NAME>_HOME`, `_LOG_LEVEL`). In this file `<name>`, `~/.<name>` and `<NAME>_*` stand for that name, and `<Name>` for it capitalized.

## Principles

- SOLID, DRY, KISS, YAGNI, Separation of Concerns, Clean Architecture. No overengineering.
- Mechanism here, policy in the channels. A behaviour a channel wants to change is a hook event, never a policy in the core.
- Never couple: the journal may be memory, a file or a database; steps may run anywhere. The core speaks only to ports.
- Determinism: the decider is a pure function of the history. Time comes from `Clock`, randomness from `Random`, and whatever they gave is written to the journal before it is used again.
- Security from the start: validate every input that crosses a port or the wire, least privilege, no credentials in code or logs.
- Tests are written with the code: unit, integration, end to end, regression, security.

## Code rules

Enforced by the tools (`Cargo.toml` lints, `clippy.toml`, `crates/rules/tests/architecture.rs`, `.githooks/`):

- No `unwrap`, `expect`, `panic!`, `todo!`, `dbg!`, `println!`, `eprintln!`, `process::exit` outside tests.
- Functions up to 60 lines, 7 arguments, 5 levels of nesting, cognitive complexity 15.
- Files up to 300 lines, one responsibility each; `tests.rs`, `*_tests.rs`, `testing.rs` and `testkit` are exempt.
- Tests in their own file: `foo.rs` declares `#[cfg(test)] mod tests;` and the tests live in `foo/tests.rs`, never inline.
- No external crates: only path dependencies, no `source =` in `Cargo.lock`.
- A crate depends only on what its layer allows (`LAYERS`).
- `sdk`, `runtime`, `harness`, `telemetry`, `wire` and `serve` never use `std::fs`, `std::process`, `std::net`, `std::env`, stdin, stdout or stderr (`CORE`).
- No `unsafe`, no `#[allow]` or `#[expect]`.
- No comments in code, manifests, the Makefile, scripts, hooks, workflows or the TypeScript SDK; only `sdk/typescript/src/types/` may carry JSDoc (`/** ... */`) on its exported types.
- Conventional Commits; no vendor or model in a commit message, no `Co-authored-by` naming one, no session trailer.

Not enforced by a tool, still required:

- English only: identifiers, strings, tests, commit messages.
- Errors are `Result<T, String>` with text that says what to do next.
- A trait only when it is a port or an extension point.
- A test name is a sentence about behaviour.
- No dead code.

## Architecture

Dependencies point inward.

| Layer | Crates | May depend on |
|---|---|---|
| Leaves | `json`, `sys`, `rules` | nothing |
| Contracts | `sdk` | `json` |
| Test support | `testkit` | `json`, `sdk`; only as a dev-dependency of the others |
| Mechanism | `runtime`, `harness` | `json`, `sdk`, and `harness` on `runtime` and `sys` |
| Telemetry | `telemetry` | `json`, `sdk`, `sys` |
| Wire | `wire` | `json`, `sdk` |
| Run protocol | `serve` | `harness`, `runtime`, `telemetry`, `wire`, `sdk`, `json` |
| Machine | `machine` (`engine/machine`) | `sdk`, `sys` |
| Engine program | `stdio` (`engine/stdio`, the binary `engine`, installed as `<name>-engine`) | `serve`, `machine`, `sdk`, `sys`, `json` |

### The definition (`sdk::definition`)

A workflow is data: `Definition { name, version, start, nodes, max_transitions }`, each `Node { id, kind, next }`. It reads from and writes to JSON (`sdk::definition::json`), so a workflow built in code and one written by hand or drawn are the same thing. Node kinds:

- `Step { policy, undo, on_error }`: the channel's function named by the node id. `undo` names the step that compensates it; `on_error` names the node that takes over when it fails for good.
- `Parallel { branches, join }`: fan-out to each branch's first node, fan-in when `join` (`All`, `Any`, `Count(n)`) holds. A branch ends at a node with no `next`.
- `Branch { cases, otherwise }`: the first case whose `Condition` holds names the next node. A case may point at an earlier node: that is a cycle.
- `Sleep { duration }` and `Until { at }`: a durable timer.
- `Signal { name, timeout }`: waits for an external signal; a signal that arrived earlier is taken at once.
- `Sub { workflow, version, on_error }`: a child run with its own journal, `<run>/<node>.<visit>`; `on_error` names the node that takes over, with the failure as its input, when the child fails (`Kind::on_error` gives a step's or a sub's).

A `Condition` is a small declarative expression over the state (`sdk::expr`: a path such as `input.amount`, `steps.charge.status` or `signals.approved.by`, compared with a literal, joined by `all`, `any`, `not`). A rule too rich for it is a step whose output a branch reads. The state is `{ input, steps, signals }`: the run's input, each step's last output by node id, and the payload each signal wait took by name, `null` included; a wait that timed out removes the name, and `exists` holds for a present path even when its value is `null`, so a branch tells a timeout from a `null` signal.

`runtime::check` validates a definition before it is registered: unique ids, every reference found, every node reachable, a branch with an `otherwise`, a cycle that passes through at least one `Branch`, a compensation that is a step, limits on sizes.

### The journal (`sdk::event`, `sdk::ports::Journal`)

A run's whole state is its journal, an append-only list of `Event`s, each with a sequence number and the time `Clock` gave: `WorkflowStarted` (name, version, input, and `given`, the input as the start gave it when a `RunStart` hook changed it, which a repeated start is compared with), `StepScheduled` (node, visit, attempt, idempotency key), `StepCompleted`, `StepFailed`, `TimerScheduled`, `TimerFired`, `SignalReceived`, `SignalTaken`, `Transitioned` (from, to), `BranchStarted`, `BranchJoined`, `ChildStarted`, `ChildFinished`, `CompensationScheduled`, `CompensationCompleted`, `CompensationFailed`, `CancelRequested`, `WorkflowCompleted`, `WorkflowFailed`, `WorkflowCancelled`.

`Journal` is the channel's port: `read(run)` and `append(run, expected, events)`, which refuses when the journal no longer ends at `expected`, so two workers never advance one run. The engine keeps nothing between two calls.

A node visited again in a cycle has a new `visit`. The idempotency key of an attempt is a hash of the run id, the node id, the visit and the attempt (`sdk::idempotency`), the same on every replay.

### The decider and the run

- `runtime::decide(definition, history, now) -> Decision` is pure: it folds the history into a `runtime::State` (the tokens, each at a node; pending steps, timers and signals; counters) and answers the `Command`s to carry out next (`RunStep`, `SetTimer`, `StartChild`, `Compensate`, `Record` of events) or that the run is parked (`Parked { wake }`: the earliest timer, and the signals awaited) or over. It knows no port. For each `Transitioned` it records it also answers a `Change` (the state before, after and their `Diff`, from the previous transition or the start), computed as it goes: the fold keeps the state at the last transition of the history, so deciding applies each entry and each derived event once and the diffs of a run cost O(N) in all.
- `harness::Run` is the only thing a channel talks to: `start`, `resume`, `signal`, `cancel` and `query`. A `harness::Carrying` (in the `Host`, one per connection) lets one call carry a run at a time, a child counting as carried by the call that runs it: `signal` and `cancel` record their event first and, when another call carries the run, mark it to look again (`cancel` also aborts that run's step attempts in flight through `Steps::cancel`, recorded as failed with kind `cancelled`) and answer `None`; `resume` does the same without an event; `start` of a carried run is refused; a call that waits for a child another call carries waits for it. A carrying call that was marked decides again before it answers. A `resume`, `signal` or `cancel` of a child run by its own id that ends it goes on, in the same call, to carry on the parent whose journal holds its `ChildStarted` (`harness::parents`), and up the chain while each parent ends, at most `MAX_DEPTH` runs; a parent another call carries is only marked, each parent carried on is told to `Notes::carried`, a parent that cannot be is a note, and the call still answers the child's outcome. An append of the call's own record or starts that meets only `SignalReceived` or `CancelRequested` decides again; any other event appended meanwhile fails the call (`another worker advanced the run`). Each reads the journal, asks the decider, carries the commands out through the ports (`Steps::run` for a step, on scoped threads when several are due at once), appends what happened and asks again, until the run parks or ends. It answers an `Outcome`: `Completed(output)`, `Failed(error)`, `Cancelled`, or `Parked { wake, signals }`. The engine never sleeps: a channel calls `resume` at `wake`, and the decider turns timers that are due into `TimerFired`.
- A `Host` is the ports a channel hands over (`Journal`, `Steps`, `Breakers`, `Clock`, `Random`, a `Notes` sink for `run.note`, the registered `Definitions`, the hooks and an optional `Tracer`); `Run::new(host)` gives the five calls, and `start` answers the run id with the outcome. A step with a timeout runs on a scoped thread while the harness watches `Clock`; past the timeout it calls `Steps::cancel` with the failure, records `StepFailed` of kind `timeout` and waits for `Steps::run` to return before the call ends, so `Steps::cancel` must make the running attempt return soon. A child runs inside its parent's call; a parked child's wake is folded into its parent's `Parked { wake }`.
- `query` folds the journal into a `Status` (state, where each token is, what it waits for, attempts) and writes nothing.
- A step that fails is tried again as its `Policy` says: `Retry { max_attempts, initial, factor, max, jitter }`, the delay drawn once with `Random` and written in `TimerScheduled`; `start_to_close` bounds one attempt and `schedule_to_close` the step with all its attempts; a `Failure` marked `fatal` by the step is not retried. A step that fails for good goes to `on_error`, or fails the run.
- A run that fails or is cancelled compensates: every completed step with an `undo`, in the reverse order of completion, each `undo` with its own policy, then `WorkflowFailed` or `WorkflowCancelled`.
- A `Breaker { key, failures, cooldown }` in a policy opens after that many failures in a row under the key and fails attempts at once until the cooldown passes. Its state lives in the `sdk::ports::Breakers` port, in memory in the engine unless a channel brings its own.
- A run stops with `WorkflowFailed` when it passes `max_transitions` (1000 unless the definition says), and when no token can move and nothing is pending (a deadlock).
- `WorkflowStarted` carries the version; a run is always decided with the definition of that version, and resuming one whose version is not registered is refused with what to register.

### Hooks (`sdk::hook`)

The hook is the one extension kind, the middleware pipeline. A `Hook` names the `event` it listens to and may keep to some `steps`; `harness::dispatch` runs the hooks of an event in order, each `update` reaching the next, a `block` winning and stopping the rest. A hook that errs blocks at `PreStep` and is a note elsewhere.

- `RunStart` (`update` replaces the input), `PreStep` (`block` fails the attempt with its text, `update` replaces the step's input: rate limits, budgets), `PostStep` (`update` replaces the output before it is written: masking), `StepError` (`update` may mark the failure fatal), `Transition` (from, to and the `sdk::Diff` of the state), `Parked`, `Resumed`, `RunEnd`: the lifecycle of a run, from its first call to its last.
- A `HookResult` carries `block`, `update` and `notes`. Its `HookCtx` carries the run id, the workflow and version, the node, visit and attempt, and the current span.

### Telemetry

On when the channel hands the core a `telemetry::Telemetry` (`endpoint`, `headers`, resource `attributes`; `https://` anywhere, plain `http://` only to the loopback). `harness::trace` files one span per call that advances a run and one per step attempt (workflow, version, node, visit, attempt, the outcome, the state diff of each transition as span events); `crates/telemetry` posts them as OTLP JSON to `<endpoint>/v1/traces` and the step counts, failures and durations to `<endpoint>/v1/metrics` with `Http::post_within` (10 seconds) when the call ends. A failure is one note and the data is dropped.

### Wire, run protocol and engine

- `crates/wire` is the envelope (`crates/wire/PROTOCOL.md`): one JSON object per line, requests in both directions, a request made while answering another carrying `within` (`wire::peer`; a `Handler` gets the `&Arc<Peer>` it is called with and may take some methods in order on the reading thread; `Peer::call_until` stops waiting when its `Until` says so, and a late answer is dropped, told back with the `Until`'s `Late` notification when it names one), and the codec of every `sdk` type that crosses.
- `crates/serve` is the engine's side of the run protocol (`crates/serve/PROTOCOL.md`), protocol 1. A channel says `hello` once (the protocol, the hook events it listens to, each optionally kept to some steps, optional telemetry, `breakers` when it keeps the breakers' tallies itself, and `grace`, how long to wait for a cancelled step), registers definitions (`hello` and `workflow.register` are answered in order, before the next line is read) (`workflow.register`, checked, kept by name and version for the connection), and calls `run.start`, `run.resume`, `run.signal`, `run.cancel` and `run.query`, each on a thread of its own with a `harness::Host` whose ports forward over the wire within that call. While answering one, the engine asks the channel `journal.read`, `journal.append` (a refusal whose `data.kind` is `conflict` when the journal moved), `step.run` (with the node, visit, attempt, idempotency key, input and state), `hook.run`, `breaker.get` and `breaker.put` (only with `breakers`; otherwise in memory per connection), and tells it `step.cancel` when an attempt passes its timeout or its run is cancelled while it runs (it stops waiting `grace`, 10 seconds of `Clock` by default, later), `step.late` when an answer comes after that, `run.note` for a note, and `run.carried` for each parent a call on a child run carried on. `run.resume`, `run.signal` and `run.cancel` of a run another call carries answer `outcome: null` at once. Within `hook.run` or `step.run` the channel may file its own span with `telemetry.span`. Run ids are 1 to 256 bytes of letters, digits and `-_.:@/`, no `.` or `..` part. An answer the engine cannot read is a failure of that step or hook, never a crash. `serve::serve(machine, reader, writer)` speaks until the other side closes.
- `<name>-engine` (`engine/stdio/`) speaks that protocol over its standard input and output; `--version` prints its version. `engine/machine/` holds HTTP through curl with the log, the clock and the random source.
- The TypeScript SDK (`sdk/typescript/src/`, `@<name>/sdk`, no runtime dependency, Node 22 or later): `workflow(name, { version })` is the fluent builder (`.step`, `.parallel`, `.branch`, `.sleep`, `.until`, `.waitForSignal`, `.sub`, `.goto`), which gives the definition as JSON (`.definition()`) and its step functions; `defineWorkflow(json, steps)` takes one written as data. `createEngine` starts `<name>-engine --stdio`; `engine.worker({ workflows, journal, hooks })` answers the engine's calls, calls `resume` when a parked run's `wake` comes and gives `start`, `signal`, `query`, `cancel` and `recover` (resume what the journal says is still open). `memoryJournal()` and `fileJournal(dir)` (one host per folder: its lock is a folder taken by renaming a prepared one onto it, holding one owner file named by a random token with the host and pid; a stale owner is removed by its exact name, so of any number of contenders one takes the lock and the rest start over or get a conflict, and a lock held from another host is never taken over) come with it. `start` calls on one id go one at a time; `resume`, `signal` and `cancel` go at once and answer a `Carried` whose outcome is `null` when another call carries the run; `result` rejects for a run never started; a late step answer reaches `onLate` (else `onNote`); the worker settles `result` and arms the wake of each parent the engine tells it carried on (`run.carried`). A step gets `(input, ctx)`, `ctx` with `runId`, `node`, `visit`, `attempt`, `idempotencyKey`, `state` and an `AbortSignal`. `npm run build` empties `dist/` first.

## Git

- Small commits, Conventional Commits, one branch per change, in a worktree: `git worktree add .claude/worktrees/<name> -b <branch> origin/main`.
- Deliver with `make deliver` once the repository has a remote (`scripts/deliver.sh`, as in the engine core): it bumps the version by the commits, opens a pull request that merges itself after `check` and `version`, tags `v<version>` and cleans up.
- A change to a contract (`sdk`, the hook events, the wire or the run protocol) that a channel cannot build or speak against unchanged is a breaking change: mark it with `!`.
- Never overwrite someone else's work. No destructive operation without authorization.
