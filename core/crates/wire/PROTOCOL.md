# Wire protocol

The envelope every program of this repository speaks with another over a pair of byte streams, and the calls that carry an `sdk::Provider` across it. `core/crates/wire` implements both: `peer` (requests in both directions, `within`), `codec` (every `sdk` type that crosses) and `provider` (a provider on the other side). The engine's session protocol (`core/crates/serve/PROTOCOL.md`) is built on it, and so is any channel's plugin protocol.

## Messages

One JSON object per line, in both directions. Nothing else may be written to the stream: a line that is not JSON stops the peer. A line is at most 256 MiB.

- A request: `{"id": n, "method": "...", "params": ...}`. Each side numbers its own requests.
- An answer: `{"id": n, "result": ...}` or `{"id": n, "error": {"message": "...", "data": ...}}`, `data` optional. Every `message` says what to do next.
- A notification: `{"method": "...", "params": ...}`, never answered.
- A request made while answering one: the same request with `"within": m`, `m` being the id of the other side's request being answered. The other side answers it from the call that is waiting for `m`, so the call reaches the ports lent to that one call.

Requests are answered in any order; each side handles many at once.

## Providers

A provider on the other side is declared once: `info` (`id`, `name`, `label`, `access`: `key`, `browser` or `code`, `window`, `framing`: `sse`, `binary` or `ndjson`), `settings` (pairs of key and default), `pricing` (`prices`, `prefixes`) and whether it has a `session`, `plan_limits` and `web_search`.

Its methods are called by the names of `sdk::Provider`, each with `{"provider": "<id>", "call": {...}}` and, where the method takes a context, `"ctx": {"settings": [[key, value]...], "platform": {"os", "arch"}}`: `base`, `headers`, `encode`, `frame`, `classify`, `catalog`, `page`, `check`, `finish`, and for the optional parts `session.refresh`, `session.tokens`, `session.retries_after_refresh`, `plan_limits.limits`, `plan_limits.windows`, `web_search.search`, `web_search.hits`. A program built on this envelope may add methods of its own to the same shape (`Remote::ask_for`). The values are the `sdk` types written as `core/crates/wire/src/codec/` writes them.

`encode` answers the request with a `state` number: the side that owns the provider keeps the stream's state and `frame` names it. The caller sends `provider.release` with `{"state": n}` when the stream is over. An `encode` that refuses answers an error whose `data` is the refusal (`kind`, `message`, `retry_after_ms`), so the caller knows whether to wait, sign in again or give up.

The provider does no input or output of its own: inside a call that has a context it asks the caller, with `within`, for `http.get`, `http.post`, `http.put`, `http.post_bytes` (body in base64), `http.post_within`, `clock.now_ms`, `clock.sleep`, `random.token`, `random.uuid`, `browser.open`, and `callback.listen`, `handed`, `next`, `code`, `redirect`, `confirm`, `finish`, `cancel` and `cancelled` for a sign-in. `callback.confirm` takes `{"answer": n, "text": "..."}`, the answer `callback.next` gave and a short text: the caller shows the text in the browser tab that reached the callback, with Continue and Cancel, and answers `true` only when the person chose Continue there, `false` when they cancelled or did not answer in time; that answer of the callback stays open for `finish`. A caller that cannot ask answers an error, which the provider treats as a refusal. The caller streams the turn itself and hands the frames to `frame`. A caller that lends none of these ports answers each with an error.
