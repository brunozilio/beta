# Wire protocol

The envelope every program of this repository speaks with another over a pair of byte streams, and the calls that carry an `sdk::Provider` across it. `core/crates/wire` implements both: `peer` (requests in both directions, `within`), `codec` (every `sdk` type that crosses), `workflow::codec` (the workflow types) and `provider` (a provider on the other side). The engine's session protocol (`core/crates/serve/PROTOCOL.md`) and run protocol (`core/crates/serve/WORKFLOWS.md`) are built on it, and so is any channel's plugin protocol.

## Messages

One JSON object per line, in both directions. Nothing else may be written to the stream: a line that is not JSON, or holds an object that names a key twice, stops the peer. A line is at most 256 MiB, and a longer one stops the peer too.

- A request: `{"id": n, "method": "...", "params": ...}`. Each side numbers its own requests.
- An answer: `{"id": n, "result": ...}` or `{"id": n, "error": {"message": "...", "data": ...}}`, `data` optional. Every `message` says what to do next.
- A notification: `{"method": "...", "params": ...}`, never answered.
- A request made while answering one: the same request with `"within": m`, `m` being the id of the other side's request being answered. The other side answers it from the call that is waiting for `m`, so the call reaches the ports lent to that one call. A request `within` a call no one is waiting for is answered with an error.

Requests are answered in any order; each side handles many at once, each request that is not `within` another on a thread of its own, except the methods its handler takes in order (`Handler::in_order`), which are answered on the reading thread before the next line is read. A handler gets the peer it is called with (`&Arc<Peer>`), so a request read in the first instant of a connection can already ask the other side. An id is a whole number from 0 to 2^53 - 1. A side may stop waiting for an answer it asked for (`Peer::call_until` with an `Until`, whose give-up test is polled every 10 ms; the engine does so after `step.cancel`): the call ends with the give-up's text as its error, a request `within` it that was still unanswered is refused, and an answer that comes later is dropped. When the `Until` names a `Late` notification, the side sends it once such a late answer comes (it remembers the last 1024 requests it gave up on): the engine's `step.late`.

## Providers

A provider on the other side is declared once: `info` (`id`, `name`, `label`, `access`: `key`, `browser` or `code`, `window`, `framing`: `sse`, `binary` or `ndjson`), `settings` (pairs of key and default), `pricing` (`prices`, `prefixes`) and whether it has a `session`, `plan_limits` and `web_search`.

Its methods are called by the names of `sdk::Provider`, each with `{"provider": "<id>", "call": {...}}` and, where the method takes a context, `"ctx": {"settings": [[key, value]...], "platform": {"os", "arch"}}`: `base`, `headers`, `encode`, `frame`, `classify`, `catalog`, `page`, `check`, `finish`, and for the optional parts `session.refresh`, `session.tokens`, `session.retries_after_refresh`, `plan_limits.limits`, `plan_limits.windows`, `web_search.search`, `web_search.hits`. A program built on this envelope may add methods of its own to the same shape (`Remote::ask_for`). The values are the `sdk` types written as `core/crates/wire/src/codec/` writes them.

`encode` answers the request with a `state` number: the side that owns the provider keeps the stream's state and `frame` names it. The caller sends `provider.release` with `{"state": n}` when the stream is over. An `encode` that refuses answers an error whose `data` is the refusal (`kind`, `message`, `retry_after_ms`), so the caller knows whether to wait, sign in again or give up.

The provider does no input or output of its own: inside a call that has a context it asks the caller, with `within`, for `http.get`, `http.post`, `http.put`, `http.post_bytes` (body in base64), `http.post_within`, `clock.now_ms`, `clock.sleep`, `random.token`, `random.uuid`, `browser.open`, and `callback.listen`, `handed`, `next`, `code`, `redirect`, `confirm`, `finish`, `cancel` and `cancelled` for a sign-in. `callback.confirm` takes `{"answer": n, "text": "..."}`, the answer `callback.next` gave and a short text: the caller shows the text in the browser tab that reached the callback, with Continue and Cancel, and answers `true` only when the person chose Continue there, `false` when they cancelled or did not answer in time; that answer of the callback stays open for `finish`. A caller that cannot ask answers an error, which the provider treats as a refusal. The caller streams the turn itself and hands the frames to `frame`. A caller that lends none of these ports answers each with an error.

## Workflow types

Every value of the run protocol is a JSON object whose fields are exactly the ones listed: a reader refuses an unknown field, a field given twice, a wrong type, a negative or fractional count, a name that is empty, holds a control character or passes 1024 bytes, a text past 1 MiB and a list past 1,000,000 items, each with a message that says what to fix. A field that may be absent may also be `null`. Times are whole milliseconds since 1970, durations whole milliseconds.

The contracts that have a JSON form of their own in `sdk::workflow` cross in it: a `Definition` (`sdk::workflow::definition::json`), an `Entry` and the journal `Event` (`{"type": "StepCompleted", ...}`), a `Failure` (`message`, `fatal`, `kind`), an `Outcome` (`status`: `completed`, `failed`, `cancelled` or `parked`), a `Diff` (`added`, `removed`, `changed`) and a `Policy`. The others:

- `StepCall`: `run`, `workflow`, `version`, `node`, `visit`, `attempt`, `key` (the idempotency key), `input`, `state`, `timeout` (ms, optional), `trace` and `span` (the ids of the attempt's span, empty or absent when there is none).
- A step's answer: `{"output": ...}` or `{"failure": Failure}`, exactly one.
- `Status`: `run`, `workflow`, `version`, `phase` (`running`, `parked`, `compensating`, `completed`, `failed`, `cancelled`), `state`, `tokens`, `transitions`. A token: `node`, `visit`, `attempt`, `waiting`, which is `{"type": "ready" | "step" | "join"}`, `{"type": "timer", "at": ms}`, `{"type": "signal", "name": "..."}` or `{"type": "child", "run": "..."}`.
- `Tally` (a breaker's state): `failures`, `opened` (ms, optional).
- A hook `Event`: `{"type": name, ...}` with `RunStart` `input`; `PreStep` `input`, `state`; `PostStep` `output`; `StepError` `failure`; `Transition` `from`, `to`, `diff`; `Parked` `wake` (optional), `signals`; `Resumed` `at`; `RunEnd` `outcome`; a channel's own event its name and `input`.
- The hook context: `run`, `workflow`, `version`, `node` (optional), `visit`, `attempt`, `trace`, `span`. The span travels as its trace and span ids; the side that reads it records under them with its own tracer.
- `HookResult`: `block` (optional text), `update` (optional: `{"input": ...}`, `{"output": ...}` or `{"failure": Failure}`, exactly one), `notes` (texts).
- `Span`: `trace`, `id`, `parent` (empty for a root or to take the caller's), `run`, `workflow`, `version`, `work`, `marks`, `start_ms`, `end_ms` (not before `start_ms`), `error` (optional). `work` is `{"type": "run", "call", "outcome"}`, `{"type": "step", "node", "visit", "attempt", "key", "outcome"}` or `{"type": "custom", "name", "attributes"}`; a mark is `at_ms`, `name`, `attributes`; `attributes` is an object of names and JSON values.
