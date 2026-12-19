# Wire protocol

The envelope every program of this repository speaks with another over a pair of byte streams, and the JSON form of every `sdk` type that crosses it. `flow/crates/wire` implements both: `peer` (requests in both directions, `within`) and `codec` (the types). The engine's run protocol (`flow/crates/serve/PROTOCOL.md`) is built on it.

## Messages

One JSON object per line, in both directions. Nothing else may be written to the stream: a line that is not JSON stops the peer. A line is at most 256 MiB, and a longer one stops the peer too.

- A request: `{"id": n, "method": "...", "params": ...}`. Each side numbers its own requests.
- An answer: `{"id": n, "result": ...}` or `{"id": n, "error": {"message": "...", "data": ...}}`, `data` optional. Every `message` says what to do next.
- A notification: `{"method": "...", "params": ...}`, never answered.
- A request made while answering one: the same request with `"within": m`, `m` being the id of the other side's request being answered. The other side answers it from the call that is waiting for `m` (a `journal.read` made while answering `run.start` reaches that run's call). A request `within` a call no one is waiting for is answered with an error.

Requests are answered in any order; each side handles many at once, each request that is not `within` another on a thread of its own, except the methods its handler takes in order (`Handler::in_order`), which are answered on the reading thread before the next line is read. A handler gets the peer it is called with (`&Arc<Peer>`), so a request read in the first instant of a connection can already ask the other side. An id is a whole number from 0 to 2^53 - 1. A side may stop waiting for an answer it asked for (`Peer::call_until` with an `Until`, whose give-up test is polled every 10 ms; the engine does so after `step.cancel`): the call ends with the give-up's text as its error, a request `within` it that was still unanswered is refused, and an answer that comes later is dropped. When the `Until` names a `Late` notification, the side sends it once such a late answer comes (it remembers the last 1024 requests it gave up on): the engine's `step.late`.

## Types

Every value is a JSON object whose fields are exactly the ones listed: a reader refuses an unknown field, a field given twice, a wrong type, a negative or fractional count, a name that is empty, holds a control character or passes 1024 bytes, a text past 1 MiB and a list past 1,000,000 items, each with a message that says what to fix. A field that may be absent may also be `null`. Times are whole milliseconds since 1970, durations whole milliseconds.

The contracts that have a JSON form of their own in `sdk` cross in it: a `Definition` (`sdk::definition::json`), an `Entry` and the journal `Event` (`{"type": "StepCompleted", ...}`), a `Failure` (`message`, `fatal`, `kind`), an `Outcome` (`status`: `completed`, `failed`, `cancelled` or `parked`), a `Diff` (`added`, `removed`, `changed`) and a `Policy`. The others:

- `StepCall`: `run`, `workflow`, `version`, `node`, `visit`, `attempt`, `key` (the idempotency key), `input`, `state`, `timeout` (ms, optional), `trace` and `span` (the ids of the attempt's span, empty or absent when there is none).
- A step's answer: `{"output": ...}` or `{"failure": Failure}`, exactly one.
- `Status`: `run`, `workflow`, `version`, `phase` (`running`, `parked`, `compensating`, `completed`, `failed`, `cancelled`), `state`, `tokens`, `transitions`. A token: `node`, `visit`, `attempt`, `waiting`, which is `{"type": "ready" | "step" | "join"}`, `{"type": "timer", "at": ms}`, `{"type": "signal", "name": "..."}` or `{"type": "child", "run": "..."}`.
- `Tally` (a breaker's state): `failures`, `opened` (ms, optional).
- A hook `Event`: `{"type": name, ...}` with `RunStart` `input`; `PreStep` `input`, `state`; `PostStep` `output`; `StepError` `failure`; `Transition` `from`, `to`, `diff`; `Parked` `wake` (optional), `signals`; `Resumed` `at`; `RunEnd` `outcome`; a channel's own event its name and `input`.
- The hook context: `run`, `workflow`, `version`, `node` (optional), `visit`, `attempt`, `trace`, `span`. The span travels as its trace and span ids; the side that reads it records under them with its own tracer.
- `HookResult`: `block` (optional text), `update` (optional: `{"input": ...}`, `{"output": ...}` or `{"failure": Failure}`, exactly one), `notes` (texts).
- `Span`: `trace`, `id`, `parent` (empty for a root or to take the caller's), `run`, `workflow`, `version`, `work`, `marks`, `start_ms`, `end_ms` (not before `start_ms`), `error` (optional). `work` is `{"type": "run", "call", "outcome"}`, `{"type": "step", "node", "visit", "attempt", "key", "outcome"}` or `{"type": "custom", "name", "attributes"}`; a mark is `at_ms`, `name`, `attributes`; `attributes` is an object of names and JSON values.
