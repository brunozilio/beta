# Plugin protocol

What the program speaks to a plugin. A plugin is a program of its own, kept in its own repository, that adds to this one what is not built in: AI providers today. This file is the contract both sides follow; `crates/plugin` implements both sides, so a plugin written in Rust links it and calls `plugin::guest::serve`.

## Installing

A plugin is a folder holding `plugin.toml` and the program it names:

```toml
name = "providers"
version = "1.0.0"
description = "Claude, ChatGPT, Copilot, Grok and Antigravity"
command = "beta-providers"
```

`name` is a lowercase letter followed by lowercase letters, digits or hyphens, 32 at most; `command` is a file name in the same folder, with no path. `/plugins install <folder>` copies the folder's files into `~/.beta/plugins/<name>/`, replacing an older copy; `/plugins remove <name>` deletes it. Changes take effect at the next start.

At start the program runs every installed plugin's command in its own folder, with no environment variables, its standard error written to `plugin.log` there. A plugin that fails to start or to describe itself is named in the welcome and left out; the program goes on.

## Messages

One JSON object per line on the plugin's standard input and output, in both directions. Nothing else may be written to standard output: a line that is not JSON stops the plugin. A line is at most 256 MiB.

- A request: `{"id": n, "method": "...", "params": ...}`. Each side numbers its own requests.
- An answer: `{"id": n, "result": ...}` or `{"id": n, "error": {"message": "...", "data": ...}}`, `data` optional.
- A notification: `{"method": "...", "params": ...}`, never answered.
- A request made while answering one: the same request with `"within": m`, `m` being the id of the other side's request being answered. The other side answers it from the call that is waiting for `m`, so a provider reaches the ports lent to that one call.

Requests are answered in any order; each side handles many at once.

## Starting

The program sends `describe` with `{"protocol": 1, "program": "<name>"}` and waits ten seconds at most. The plugin answers `{"protocol": 1, "providers": [...]}`; a plugin speaking another protocol is left out.

Each provider is declared once: `info` (`id`, `name`, `label`, `access`: `key`, `browser` or `code`, `rank`, `window`, `framing`: `sse`, `binary` or `ndjson`), `settings` (pairs of key and default), `routing` (`owns`, `serves_all`, `aliases`, `tier_models`), `pricing` (`prices`, `prefixes`, `date`, `later_discount`, `search_price`) and whether it has a `session`, `plan_limits`, `web_search` and `account`.

## Providers

The program calls the methods of `sdk::Provider` by name, each with `{"provider": "<id>", "call": {...}}` and, where the method takes a context, `"ctx": {"settings": [[key, value]...], "platform": {"os", "arch"}}`: `base`, `headers`, `encode`, `frame`, `classify`, `catalog`, `page`, `check`, `finish`, `sign_in`, and for the optional parts `session.refresh`, `session.tokens`, `session.retries_after_refresh`, `plan_limits.limits`, `plan_limits.windows`, `web_search.search`, `web_search.hits`, `account.key`, `account.name`. The values are the `sdk` types written as `crates/plugin/src/codec/` writes them.

`encode` answers the request with a `state` number: the plugin keeps the stream's state and `frame` names it. The program sends `provider.release` with `{"state": n}` when the stream is over. An `encode` that refuses answers an error whose `data` is the refusal (`kind`, `message`, `retry_after_ms`), so the program knows whether to wait, sign in again or give up.

The plugin does no input or output of its own: inside a call that has a context it asks the program, with `within`, for `http.get`, `http.post`, `http.put`, `http.post_bytes` (body in base64), `http.post_within`, `clock.now_ms`, `clock.sleep`, `random.token`, `random.uuid`, `browser.open`, and `callback.listen`, `handed`, `next`, `code`, `redirect`, `finish`, `cancel` and `cancelled` for a sign-in. The program streams the turn itself and hands the frames to `frame`.
