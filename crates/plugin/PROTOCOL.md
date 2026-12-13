# Plugin protocol

What the program speaks to a plugin. A plugin is a program of its own, kept in its own repository, that adds to this one what is not built in: AI providers, the services `/tools` connects, the watches it offers, the signatures some services need, the gateways a long-running daemon opens to the network, the skills and agents it brings and the texts to show them in other languages. This file is the contract both sides follow; `crates/plugin` implements both sides, so a plugin written in Rust links it and calls `plugin::guest::serve` with an `Offer` of what it brings.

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

The program sends `describe` with `{"protocol": 1, "program": "<name>"}` and waits ten seconds at most. The plugin answers `{"protocol": 1, "providers": [...], "connectors": [...], "watches": [...], "signers": [...], "gateways": [...], "skills": [...], "agents": [...], "words": {...}}`, every field but `protocol` optional; a plugin speaking another protocol is left out. What another plugin or the program already offers under the same name is left out and named in the welcome.

Each provider is declared once: `info` (`id`, `name`, `label`, `access`: `key`, `browser` or `code`, `rank`, `window`, `framing`: `sse`, `binary` or `ndjson`), `settings` (pairs of key and default), `routing` (`owns`, `serves_all`, `aliases`, `tier_models`), `pricing` (`prices`, `prefixes`, `date`, `later_discount`, `search_price`) and whether it has a `session`, `plan_limits`, `web_search` and `account`.

## Providers

The program calls the methods of `sdk::Provider` by name, each with `{"provider": "<id>", "call": {...}}` and, where the method takes a context, `"ctx": {"settings": [[key, value]...], "platform": {"os", "arch"}}`: `base`, `headers`, `encode`, `frame`, `classify`, `catalog`, `page`, `check`, `finish`, `sign_in`, and for the optional parts `session.refresh`, `session.tokens`, `session.retries_after_refresh`, `plan_limits.limits`, `plan_limits.windows`, `web_search.search`, `web_search.hits`, `account.key`, `account.name`. The values are the `sdk` types written as `crates/plugin/src/codec/` writes them.

`encode` answers the request with a `state` number: the plugin keeps the stream's state and `frame` names it. The program sends `provider.release` with `{"state": n}` when the stream is over. An `encode` that refuses answers an error whose `data` is the refusal (`kind`, `message`, `retry_after_ms`), so the program knows whether to wait, sign in again or give up.

The plugin does no input or output of its own: inside a call that has a context it asks the program, with `within`, for `http.get`, `http.post`, `http.put`, `http.post_bytes` (body in base64), `http.post_within`, `clock.now_ms`, `clock.sleep`, `random.token`, `random.uuid`, `browser.open`, and `callback.listen`, `handed`, `next`, `code`, `redirect`, `finish`, `cancel` and `cancelled` for a sign-in. The program streams the turn itself and hands the frames to `frame`.

## Connectors and watches

Each entry of `connectors` is a service `/tools` offers to connect: data, never code. `name` (lowercase letters, digits and `_`), `label`, either a fixed `url` or an `example` address, `token` and `user` (the variables, in capitals, its secrets are kept under), `header`, `scheme`, `headers` (an object; a value starting with `$` names a variable), `places` (`label` and `url`, an empty `url` meaning the person types it), `site` and `browser` (reaching it through the person's browser), `asks` (`key`, `header`, `title`, `secret`: one field of the form each), `signin` with its `signin_label` and `token_label`, `gateway`, `probes` (`path` and what its refusal means, `refused`) and `about`, the text that tells the agent how to call it. `signin` is one of `{"kind": "mcp", "servers": [{"api", "mcp"}]}`, `{"kind": "handed", "ports", "opens", "query", "status", "told", "path", "field"}` or `{"kind": "session", "site", "start", "asked", "grant", "caught", "redeem", "state", "user", "renames", "key", "headers"}`. An entry is refused, and named, when an address is not `https://`, when a secret it sends is not asked in a hidden field, or when a probe is not a path. Every variable an entry names is withheld from the commands the agent runs.

Each entry of `watches` is a preset `/watch` offers once its service is connected: `service`, `name`, `label`, the `path` it polls, the `items` list in the answer, the `key` that tells one from another and the field that gives its `title`.

## Skills and agents

`skills` and `agents` list documents, each `{"name", "document"}`: the whole text of a skill's `SKILL.md` or of an agent's file, in the format a repository keeps under `.agents/skills/<name>/SKILL.md` and `.agents/agents/<name>.md` (frontmatter, then the instructions), 256 KB at most. A skill's `name` in its frontmatter must be the one offered. They join the program's own after the built-in ones: a name the program or an earlier plugin already has is left out and named in the welcome, and a skill or agent of the same name in a repository's `.agents/` or the person's `~/.agents/skills/` replaces the plugin's, so a team adapts one without forking the plugin. A document carries no other files: what a skill needs to say is in its text.

## Texts

`words` maps a language's English name (`portuguese`, `spanish`, `french`, `german`, `italian`) to lines `english<TAB>translation`, the format of `crates/sys/src/words/`. They are added before the screen speaks, and a line the program has itself wins. The labels, headers, titles and refusals of `connectors` and `watches` are shown through them.

## Signatures

`signers` lists the schemes the plugin signs, such as `["hmac"]`. A connector whose entry names that `scheme` is signed by the plugin on every call: the program sends `sign` with `{"scheme", "method", "url", "user", "secret", "now_ms", "nonce"}` (the user and secret read from the variables the entry names, the time and a random nonce from the program) and puts the answer, a text, in the `Authorization` header. An error answer stops the call with its message. A connector whose scheme no plugin signs is never called.

## Gateways

`gateways` lists names of network doors the plugin opens for the program's daemon, such as `phones` or `webhooks`. The daemon starts the plugin and sends `gateway.open` with `{"name", "given"}` when the door is wanted, and `gateway.close` with `{"name"}` when it is not; the answer to `gateway.open` is an object the gateway's own contract defines. `phones` is given `{"agent": <port>}`, the daemon's port on `127.0.0.1`, and answers `{"port": <port>}`, the port phones reach; for each phone it connects to the agent port and sends `{"type": "phone", "key": "<the key the phone gave>"}` as its first line, then relays the phone's messages, one JSON object per line, both ways (`crates/remote/PROTOCOL.md`).

`webhooks` is opened while a watch with the `webhook` trigger is active and is asked again every 20 seconds, so `gateway.open` must answer at once and the same way when the door is already open; it is given `{"agent": <port>}` and answers `{"url": "https://..."}`, the public address the internet reaches, or an error saying what the person still has to do (a sign-in, a setup), which `/watch` shows and the next call asks again. A watch's address is `<url>/hooks/<watch>/<token>`. For each request to such an address the plugin connects to the agent port and sends one line, `{"type": "event", "watch", "token", "headers": [[name, value], ...], "body"}`, the body as text of at most 1 MB and at most 100 headers, and gets one line back: `{"type": "accepted"}` (answer 202) or `{"type": "error", "status", "text"}` (answer that status with the text). No key is needed: the daemon checks the watch's token, its signature when it has one, and how many runs it started in the last minute; the plugin never knows a secret. `gateway.close` takes the address down.
