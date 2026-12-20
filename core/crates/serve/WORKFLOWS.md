# Run protocol

What a channel and the engine (`<name>-engine --runs`, `<name>` being the name in `brand.toml`) say to each other, protocol **1**. It is built on the wire envelope, `core/crates/wire/PROTOCOL.md`: one JSON object per line on the engine's standard input and output, requests in both directions, answers `{"id", "result"}` or `{"id", "error": {"message", "data"?}}`, notifications without an `id`, and a request made while answering another carrying `"within": m`. Read that document first; this one lists the methods and what each carries. `core/crates/serve/src/workflow/` implements the engine's side.

The engine keeps, per connection, only the `hello`, the registered definitions and (unless the channel brings its own) the breakers' tallies. A run's state lives in the channel's journal; the engine reads it at every call and keeps nothing between two calls.

## Order of a connection

1. The channel starts the engine and says `hello`. Every other request before it is refused with `say hello first, ...`. `hello` is said once; a second is refused.
2. The channel registers its workflows with `workflow.register`, as many times as it likes. The engine answers `hello` and `workflow.register` in the order it reads them, before it reads the next line, so a channel may send `hello`, `workflow.register` and its first `run.*` one after another without waiting for the answers.
3. The channel calls `run.start`, `run.resume`, `run.signal`, `run.cancel` and `run.query`, as many at once as it likes. The engine answers each on a thread of its own. While answering one, it asks the channel `journal.read`, `journal.append`, `step.run`, `hook.run`, `breaker.get` and `breaker.put` **within that call**, and tells it `step.cancel`, `step.late`, `run.note` and `run.carried`.
4. The channel closes the engine's standard input; the engine stops. A call still in flight is answered with an error, and so is every request the engine was waiting on.

A channel must therefore answer requests `within` its own pending `run.*` request, possibly several at once (the steps of a `parallel` node are asked at the same time, each its own `step.run`), and in any order.

## Common rules

- Every `params` object is read strictly: an unknown field, a field given twice, a wrong type, a name that is empty, holds a control character or passes 1024 bytes, a text past 1 MiB and a list past 1,000,000 items are refused with an error whose `message` says what to fix. A field marked optional may also be `null`.
- Times are whole milliseconds since 1970 (`at`, `wake`); durations whole milliseconds.
- **Run id** (`run`): 1 to 256 bytes of ASCII letters, digits and `- _ . : @ /`, with no empty, `.` or `..` part between slashes (so `a/b.1` is allowed, `../x`, `/a`, `a//b` are not). A child run's id is `<parent run>/<node>.<visit>`, which a channel sees in `journal.read` and may pass to `run.query`. A channel that stores journals in files must still encode the id itself.
- An error the engine answers has only `message`; it is meant for a person and says what to do next.

## Channel to engine

### `hello`

Params:

| Field | Type | |
|---|---|---|
| `protocol` | whole number | required; must be `1`, otherwise refused with `the channel speaks protocol N and this engine speaks 1; ...` |
| `listens` | list | optional; the hook events the channel answers `hook.run` for. Each item is an event name (`"RunEnd"`) or `{"event": name, "steps": [node ids] \| null}`; with `steps`, the hook fires only for those step nodes (and never for an event that has no node). Names: `RunStart`, `PreStep`, `PostStep`, `StepError`, `Transition`, `Parked`, `Resumed`, `RunEnd`. An event listed twice or another name is refused. Order matters: hooks run in this order. |
| `telemetry` | object | optional; `{"endpoint": text, "headers": {name: text} \| null, "attributes": {name: text} \| null}`. `endpoint` is `https://` with a host and no user, query or fragment, or plain `http://` only to `localhost`, `127.0.0.1` or `[::1]`; a header name is an HTTP token, a value holds no line break. `headers` are sent as given with every post; `attributes` become the OTLP resource attributes. |
| `breakers` | bool | optional, default `false`; `true` when the channel keeps the breakers' tallies itself and answers `breaker.get` and `breaker.put`. With `false` the engine keeps them in memory for this connection. |
| `grace` | whole number | optional, default `10000`, from `0` to `600000`; how many ms of its clock the engine waits for a `step.run` answer after `step.cancel` before it stops waiting (see `step.late`). |

Result: `{"protocol": 1, "engine": {"name", "version", "build"}, "home"}` (`home` is the engine's folder, where its log goes).

```json
{"id":1,"method":"hello","params":{"protocol":1,"listens":["RunEnd",{"event":"PostStep","steps":["charge"]}],"telemetry":{"endpoint":"https://otel.example.com","headers":{"authorization":"Bearer ..."}},"breakers":false}}
{"id":1,"result":{"protocol":1,"engine":{"name":"<name>","version":"0.1.0","build":"1765700000"},"home":"/home/ann/.<name>"}}
```

### `workflow.register`

Params: `{"definitions": [Definition, ...]}`, at least one. Each definition is checked (unique ids, every reference found, every node reachable, a `branch` with an `otherwise`, a cycle through a `branch`, compensations that are steps, sizes) and, together with every definition already held, checked again; all are kept or none is. Registering the same name and version again with the same content is accepted and changes nothing; with other content it is refused (`raise the version to register a change`).

Result: `{"registered": [{"name", "version"}, ...]}`, every definition the connection now holds.

```json
{"id":2,"method":"workflow.register","params":{"definitions":[{"name":"order","version":1,"start":"charge","nodes":[{"id":"charge","kind":"step","next":"ship","policy":{"retry":{"max_attempts":3,"initial":1000,"factor":2,"max":60000,"jitter":0},"start_to_close":30000}},{"id":"ship","kind":"step"}]}]}}
{"id":2,"result":{"registered":[{"name":"order","version":1}]}}
```

#### Definition

`{"name", "version" (≥ 1), "start" (node id), "nodes": [Node], "max_transitions" (optional, ≥ 1, default 1000)}`. A node is `{"id", "kind", "next" (optional node id), ...}` with, by `kind`:

| `kind` | Fields |
|---|---|
| `step` | `policy` (optional Policy), `undo` (optional step node id compensating it), `on_error` (optional node id taking over when it fails for good) |
| `parallel` | `branches` (node ids, at least one), `join`: `"all"` (default), `"any"` or `{"count": n}` |
| `branch` | `cases`: `[{"when": Condition, "to": node id}]`, at least one; `otherwise` (node id); no `next` |
| `sleep` | `duration` (ms) |
| `until` | `at`: a time (ms) or a state path whose value is a time |
| `signal` | `name`, `timeout` (optional ms) |
| `sub` | `workflow`, `version` (≥ 1), `on_error` (optional node id taking over when the child run fails; it gets the failure as its input) |

A branch of a `parallel` ends at a node with no `next`. Policy: `{"retry": {"max_attempts" (≥ 1, default 1), "initial" (ms, default 1000), "factor" (≥ 1, default 2), "max" (ms, default 60000), "jitter" (0..1, default 0)}, "start_to_close" (ms, optional), "schedule_to_close" (ms, optional), "breaker": {"key", "failures", "cooldown" (ms)} (optional)}`. Condition: `{"path", "op", "value"}` with `op` one of `eq`, `ne`, `lt`, `le`, `gt`, `ge`, `in` (value a list), `contains`; `{"path", "op": "exists"}` (holds when the path is present, even when its value is `null`); `{"all": [Condition]}`, `{"any": [Condition]}`, `{"not": Condition}`. A path starts with `input`, `steps` or `signals` (`input.amount`, `steps.charge.status`, `signals.approved.by`); a step or signal whose name has dots is found by its whole name (`steps.fetch.user.status` reads `status` of the step `fetch.user`), the shortest name that reads first.

### `run.start`

Params: `{"workflow": name, "version": n (optional, ≥ 1; the latest registered when absent), "run": run id (optional; a fresh UUID when absent), "input": any JSON (optional, null when absent)}`.

Starting a run id whose journal already holds the same start (the same workflow, version and input as given, before any `RunStart` hook changed it) is a resume; one that holds another start is refused. Starting a run another call of this connection is carrying on is refused with `the run <run> is being carried on by another call; ...`.

Result: `{"run": run id, "outcome": Outcome}`.

```json
{"id":3,"method":"run.start","params":{"workflow":"order","run":"order-42","input":{"amount":5}}}
{"id":3,"result":{"run":"order-42","outcome":{"status":"completed","output":{"tracking":"X1"}}}}
```

### `run.resume`

Params: `{"run": run id}`. Carries the run on: fires timers that are due by the engine's clock, runs what is ready. A channel calls it at or after a parked outcome's `wake`, and to recover runs left open by a crash.

Result: `{"run", "outcome"}`; `outcome` is `null` when another call is carrying the run on (see Concurrent calls on one run).

```json
{"id":4,"method":"run.resume","params":{"run":"nap-1"}}
{"id":4,"result":{"run":"nap-1","outcome":{"status":"parked","wake":1765700060000,"signals":[]}}}
```

### `run.signal`

Params: `{"run": run id, "name": signal name, "payload": any JSON (optional, null)}`. Records `SignalReceived` and carries the run on. A signal sent before the run waits for it is taken when it does. A signal to a run that ended is accepted and changes nothing.

Result: `{"run", "outcome"}`; `outcome` is `null` when another call is carrying the run on.

```json
{"id":5,"method":"run.signal","params":{"run":"approve-7","name":"approved","payload":{"by":"ann"}}}
{"id":5,"result":{"run":"approve-7","outcome":{"status":"completed","output":{"node":"ship"}}}}
```

### `run.cancel`

Params: `{"run": run id, "reason": text (optional)}`. Records `CancelRequested`, compensates the completed steps that have an `undo`, and ends the run `WorkflowCancelled`.

Result: `{"run", "outcome"}`; `outcome` is `null` when another call is carrying the run on.

### Concurrent calls on one run

The engine carries one run with one call at a time on a connection; a child run counts as carried by the call that runs it. Calls never wait behind each other:

- `run.signal` and `run.cancel` first record their event (`SignalReceived`, `CancelRequested`) in the journal, then, when another call is carrying the run, ask that call to look at the journal again and answer at once `{"run", "outcome": null}`. That call takes the event before it answers: it decides again from the journal, so a signal is never lost, and an outcome it was about to answer is replaced by the one after the event. A step of the run may therefore signal or cancel its own run.
- `run.cancel` also aborts the run's step attempts in flight on this connection: each gets `step.cancel` (its `failure` of kind `cancelled`), is recorded as failed with that failure, and its answer is ignored (dropped with `step.late` past the `grace`); the call in flight then compensates and answers `cancelled`. Compensations already running are not aborted.
- `run.resume` of a carried run asks the carrying call to look again and answers `outcome: null`.
- `run.start` of a carried run is refused.

A child run may be resumed, signalled or cancelled by its own id, `<parent run>/<node>.<visit>`. When such a call ends the child (completed, failed or cancelled) and the parent's journal holds its `ChildStarted` and has not ended, the same call goes on to carry the parent on, and so on up the chain while each parent ends (at most 32 runs, the bound on nesting). A parent another call is carrying is only asked to look again, as `run.resume` would. The answer stays the outcome of the run the call named; each parent the call carried on is told first as a `run.carried` notification with its outcome (parked included, which ends the chain). A parent that cannot be carried on (its version not registered, a journal that failed) is a `run.note`, never an error of the call; `run.resume` it.

When a call fails (an error answer), the events recorded meanwhile stay in the journal; call `run.resume` to carry them on. When a call's own append meets a `SignalReceived` or `CancelRequested` another call appended, it decides again from the journal, which may fire `PreStep` again for an attempt it had not yet scheduled; any other event appended meanwhile fails the call with `another worker advanced the run ...`.

```json
{"id":6,"method":"run.cancel","params":{"run":"approve-7","reason":"no longer needed"}}
{"id":6,"result":{"run":"approve-7","outcome":{"status":"cancelled"}}}
```

### `run.query`

Params: `{"run": run id}`. Reads the journal (within this call, `journal.read`) and writes nothing.

Result: a Status: `{"run", "workflow", "version", "phase", "state", "tokens", "transitions"}`. `phase` is `running`, `parked`, `compensating`, `completed`, `failed` or `cancelled`; `state` is `{"input", "steps": {node: last output}, "signals": {name: payload}}`, `signals` holding the payload each signal wait took, `null` included, and no name for a wait that timed out; each token is `{"node", "visit", "attempt", "waiting"}`, `waiting` being `{"type": "ready"}`, `{"type": "step"}`, `{"type": "join"}`, `{"type": "timer", "at": ms}`, `{"type": "signal", "name"}` or `{"type": "child", "run"}`.

```json
{"id":7,"method":"run.query","params":{"run":"approve-7"}}
{"id":7,"result":{"run":"approve-7","workflow":"approve","version":1,"phase":"parked","state":{"input":null,"steps":{},"signals":{}},"tokens":[{"node":"approval","visit":1,"attempt":0,"waiting":{"type":"signal","name":"approved"}}],"transitions":0}}
```

### Outcome

`{"status": "completed", "output": any}`, `{"status": "failed", "failure": Failure}`, `{"status": "cancelled"}` or `{"status": "parked", "wake": ms | null, "signals": [names]}`. A parked run moves on only when the channel calls `run.resume` (at `wake`), `run.signal` or `run.cancel`; the engine never sleeps.

Failure: `{"message": text, "fatal": bool (optional, default false), "kind": name (optional, default "error")}`. The engine's own kinds: `blocked` (a `PreStep` hook blocked the attempt), `breaker` (its breaker is open), `timeout` (the attempt passed `start_to_close` or the step `schedule_to_close`), `cancelled`, `depth` (children nested too deep).

A call that cannot be carried out (unknown workflow, unregistered version, a journal that failed, another worker that advanced the run) is answered with an error, not an outcome.

## Engine to channel, within a run call

Each request below carries `"within": m`, `m` being the id of the channel's `run.*` request being answered. The channel answers it like any request.

### `journal.read`

Params: `{"run": run id}`. Result: the run's entries in order, `[Entry, ...]`, `[]` for a run never started. An Entry is `{"seq": n, "at": ms, "event": Event}`; `seq` must run 1, 2, 3... without gaps, or the call fails.

```json
{"id":11,"method":"journal.read","params":{"run":"order-42"},"within":3}
{"id":11,"result":[{"seq":1,"at":1765700000000,"event":{"type":"WorkflowStarted","name":"order","version":1,"input":{"amount":5}}}]}
```

### `journal.append`

Params: `{"run": run id, "expected": n, "entries": [Entry, ...]}`. Append the entries only if the journal still ends at `seq` `expected` (0 for an empty one), all of them or none, atomically. Result: `null` (any result counts as done).

When the journal no longer ends at `expected` (another worker appended), answer the **conflict** error, whose `data.kind` is `"conflict"`:

```json
{"id":12,"method":"journal.append","params":{"run":"order-42","expected":1,"entries":[{"seq":2,"at":1765700000001,"event":{"type":"StepScheduled","node":"charge","visit":1,"attempt":1,"key":"5f1c...","input":{"amount":5}}}]},"within":3}
{"id":12,"result":null}
{"id":13,"error":{"message":"order-42 ends at 3, not 1","data":{"kind":"conflict"}}}
```

On any refused append the engine reads the journal again: if only `SignalReceived` or `CancelRequested` came in meanwhile it decides again; if another worker moved it otherwise, it carries on from there when it can or fails the call with `another worker advanced the run ...`. Any other error is a failure of the journal and fails the call with its message.

#### Event

`{"type": name, ...fields}`:

| `type` | Fields |
|---|---|
| `WorkflowStarted` | `name`, `version`, `input` (after the `RunStart` hooks), `given` (optional, `{"input"}`: the input as the start gave it, present only when a `RunStart` hook changed it) |
| `StepScheduled` | `node`, `visit`, `attempt`, `key`, `input` |
| `StepCompleted` | `node`, `visit`, `attempt`, `output` |
| `StepFailed` | `node`, `visit`, `attempt`, `failure` |
| `TimerScheduled` | `timer`, `node`, `visit`, `cause` (`sleep`, `retry` or `timeout`), `at` |
| `TimerFired` | `timer` |
| `SignalReceived` | `name`, `payload` |
| `SignalTaken` | `name`, `node`, `visit` |
| `Transitioned` | `from`, `to` |
| `BranchStarted`, `BranchJoined` | `node`, `visit`, `branch` |
| `ChildStarted` | `node`, `visit`, `run`, `workflow`, `version`, `input` |
| `ChildFinished` | `node`, `visit`, `run`, and `output` or `failure` |
| `CompensationScheduled` | `node`, `visit`, `undo`, `attempt`, `key` |
| `CompensationCompleted` | `node`, `visit`, `undo`, `attempt` |
| `CompensationFailed` | `node`, `visit`, `undo`, `attempt`, `failure` |
| `CancelRequested` | `reason` (optional) |
| `WorkflowCompleted` | `output` |
| `WorkflowFailed` | `failure` |
| `WorkflowCancelled` | nothing |

A journal stores entries as given and answers them back unchanged; it never needs to understand them.

### `step.run`

Params: a StepCall, `{"run", "workflow", "version", "node", "visit", "attempt", "key", "input", "state", "timeout", "trace", "span"}`: the node id names the channel's function; `key` is the attempt's idempotency key (the same on every replay; pass it to the APIs the step calls); `input` the step's input (after `PreStep` hooks); `state` the run's `{input, steps, signals}`; `timeout` the attempt's time limit in ms (from `start_to_close`, shortened by what is left of `schedule_to_close`) or `null`; `trace` and `span` the ids of the attempt's own span, empty when telemetry is off.

Result: exactly one of `{"output": any}` or `{"failure": Failure}`. A failure marked `"fatal": true` is not retried. An answer of any other shape, and an error answer, are a failure of that attempt (kind `error`, retried as its policy says), never a crash of the run.

```json
{"id":14,"method":"step.run","params":{"run":"order-42","workflow":"order","version":1,"node":"charge","visit":1,"attempt":1,"key":"5f1c...","input":{"amount":5},"state":{"input":{"amount":5},"steps":{},"signals":{}},"timeout":30000,"trace":"4bf92f3577b34da6a3ce929d0e0e4736","span":"00f067aa0ba902b7"},"within":3}
{"id":14,"result":{"output":{"charged":true}}}
{"id":15,"result":{"failure":{"message":"card declined","fatal":true,"kind":"declined"}}}
```

Compensations (`undo`) are asked the same way, with the `undo` node id as `node`.

### `hook.run`

Sent for each event the channel listed in `hello.listens`, when it applies (for a listen with `steps`, only at those nodes). Params: `{"event": Event, "context": Context}`.

Hook Event, `{"type": name, ...}`:

| `type` | Fields | What an `update` changes |
|---|---|---|
| `RunStart` | `input` | `{"input"}` replaces the run's input before it is written |
| `PreStep` | `input`, `state` | `{"input"}` replaces the step's input |
| `PostStep` | `output` | `{"output"}` replaces the output before it is written (masking) |
| `StepError` | `failure` | `{"failure"}` replaces the failure (mark it fatal) |
| `Transition` | `from`, `to`, `diff` (`{"added", "removed", "changed"}`, lists of state paths) | nothing |
| `Parked` | `wake` (ms or null), `signals` | nothing |
| `Resumed` | `at` | nothing |
| `RunEnd` | `outcome` | nothing |

Context: `{"run", "workflow", "version", "node" (null outside a step), "visit", "attempt", "trace", "span"}`; `trace` and `span` are the current span's ids, empty when telemetry is off.

Result: a HookResult, `{"block": text (optional), "update": {"input"} | {"output"} | {"failure"} (optional, exactly one key), "notes": [texts] (optional)}`, or `null` for nothing. Hooks of one event run in `listens` order, each `update` reaching the next; a `block` stops the rest. A `block` at `RunStart` refuses the start; at `PreStep` it fails the attempt with kind `blocked` and the block's text; elsewhere it only stops the later hooks. An update an event does not take is ignored with a note. Each note comes back as `run.note`. A hook that fails (an error answer, or a result of another shape) blocks at `PreStep` and is a note elsewhere.

```json
{"id":16,"method":"hook.run","params":{"event":{"type":"PostStep","output":{"card":"4242"}},"context":{"run":"order-42","workflow":"order","version":1,"node":"charge","visit":1,"attempt":1,"trace":"","span":""}},"within":3}
{"id":16,"result":{"update":{"output":{"card":"****"}},"notes":["masked the card"]}}
```

### `breaker.get` and `breaker.put`

Only when `hello.breakers` was `true`. `breaker.get` params `{"key"}`, result a Tally `{"failures": n, "opened": ms | null}` (`{"failures":0,"opened":null}` for a key never seen). `breaker.put` params `{"key", "tally": Tally}`, result `null`. An error from `breaker.get` fails the run call with its message; an error from `breaker.put` is a `run.note` and the run goes on.

```json
{"id":17,"method":"breaker.get","params":{"key":"payments"},"within":3}
{"id":17,"result":{"failures":0,"opened":null}}
{"id":18,"method":"breaker.put","params":{"key":"payments","tally":{"failures":1,"opened":null}},"within":3}
{"id":18,"result":null}
```

### Notifications

- `step.cancel`, params `{"run", "node", "visit", "attempt", "key", "failure"}`: the attempt with that `key` passed its `timeout` (`failure.kind` `timeout`) or its run was cancelled while it ran (`failure.kind` `cancelled`). Abort the step's function and answer its `step.run` soon (any answer: the engine has already recorded the attempt as failed with that failure). The engine waits at most `hello.grace` (10 seconds by default) of its clock after `step.cancel`; past that it stops waiting and the run call goes on.
- `step.late`, params `{"run", "node", "visit", "attempt", "key"}`: the channel answered that attempt's `step.run` after the engine stopped waiting for it. The answer was dropped and the attempt stays failed; whatever the step changed under that key is the channel's to reconcile. The engine remembers the last 1024 attempts it gave up on for this.
- `run.note`, params `{"run", "note"}`: a note about the run for a person or a log (a hook's note, a hook that failed outside `PreStep`, a `breaker.put` that failed, telemetry that was dropped, a parent that could not be carried on). Never an error of the call.
- `run.carried`, params `{"run", "outcome"}`: a call on a child run carried its parent `run` on to this Outcome (see Concurrent calls on one run). Sent before the call's answer; settle what waits for that run, and call `run.resume` at a parked outcome's `wake`.

```json
{"method":"step.cancel","params":{"run":"order-42","node":"charge","visit":1,"attempt":1,"key":"5f1c..."}}
{"method":"run.note","params":{"run":"order-42","note":"masked the card"}}
{"method":"run.carried","params":{"run":"order-42","outcome":{"status":"completed","output":{"node":"ship"}}}}
```

## Channel to engine, within an engine request

While answering `hook.run` or `step.run` (with `"within"` set to that request's id), the channel may ask `telemetry.span` to file a span of its own with the run's telemetry. Any other method asked within them is refused.

Params: `{"span": Span}`. A Span is `{"trace", "id", "parent", "run", "workflow", "version", "work", "marks", "start_ms", "end_ms", "error"}` (see `core/crates/wire/PROTOCOL.md`): `id` is required (16 hex digits), `work` is `{"type": "custom", "name", "attributes": {name: any}}`, `marks` `[{"at_ms", "name", "attributes"}]`, `end_ms` not before `start_ms`, `error` a text or null. An empty `trace` takes the trace and an empty `parent` the span of the request it is asked within: within `hook.run` the hook context's `trace` and `span`, so the span lands under the step attempt or the run call the hook fired in; within `step.run` the step call's `trace` and `span`, so it lands under that attempt. With telemetry off the span is accepted and dropped. Result: `null`.

```json
{"id":900,"method":"telemetry.span","params":{"span":{"trace":"","id":"00000000000000ab","parent":"","run":"order-42","workflow":"order","version":1,"work":{"type":"custom","name":"fraud.check","attributes":{"score":0.1}},"marks":[],"start_ms":1765700000002,"end_ms":1765700000009,"error":null}},"within":16}
{"id":900,"result":null}
```

## Telemetry

With `hello.telemetry`, each run call gets its own exporter: one span per call (`work.type` `run`), one per step attempt, the transitions as span marks, and the channel's `telemetry.span`s. When the call ends the engine posts them as OTLP JSON to `<endpoint>/v1/traces`, and the step counts, failures and durations to `<endpoint>/v1/metrics`, each within 10 seconds. A failure becomes one `run.note` and the data is dropped.

## Errors

| When | `message` says |
|---|---|
| a request before `hello` | `say hello first, ...` |
| a second `hello` | `hello was already said on this connection; ...` |
| another protocol | `the channel speaks protocol N and this engine speaks 1; use the SDK made for this engine` |
| an unknown method | `<method> is unknown; the engine answers hello, workflow.register, run.start, run.resume, run.signal, run.cancel and run.query` |
| malformed params | what to fix, naming the field (`run.start has an unknown field "x"; ...`) |
| a run never started | `the run <run> has not started; start it first` |
| a workflow not registered | `no version of <name> is registered; register the workflow first`, or `<name> version <v> is not registered; ...` |
| another worker advanced the run | `another worker advanced the run <run> at the same time; let it finish, or resume the run again` |
| the journal failed | `the channel failed journal.read: <the channel's message>` |
| the channel is gone | `the channel stopped; start the engine again` |
| a start of a run another call carries | `the run <run> is being carried on by another call; wait for that call's answer, ...` |
| a `grace` out of bounds | `hello.grace is N ms; give from 0 to 600000 ms, ...` |
