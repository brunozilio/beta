# Session protocol

What a channel speaks to the engine when the engine runs as a program of its own (`<name>-engine --stdio`, `engine/stdio/`, `<name>` being the name in `brand.toml`). The TypeScript SDK (`sdk/typescript/`) speaks it for a channel written in TypeScript; anything else may speak it too. `core/crates/serve` is the engine's side, over any pair of byte streams: `<name>-engine` speaks it over its standard input and output, and any other transport is a channel's, which bridges those or, written in Rust, calls `serve::serve` with its own reader and writer.

The engine is mechanism only. The channel brings everything else and the engine calls it back over the same wire: the providers (how to speak to each API, and the sign-ins), the agents, the tools, the skills and the hooks. The engine keeps nothing on disk: what a channel wants saved reaches it through hook events, and comes back with `resume` and `config`.

## Messages

The envelope is the wire protocol (`core/crates/wire/PROTOCOL.md`), implemented by `core/crates/wire`: one JSON object per line, in both directions, nothing else on the stream, a line at most 256 MiB.

- A request: `{"id": n, "method": "...", "params": ...}`. Each side numbers its own requests.
- An answer: `{"id": n, "result": ...}` or `{"id": n, "error": {"message": "...", "data": ...}}`. Every `message` says what to do next.
- A notification: `{"method": "...", "params": ...}`, never answered.
- A request made while answering one: the same request with `"within": m`, `m` being the id of the other side's request being answered. A hook or a tool calls back the core this way (`core.*` below), so the engine answers it from the turn that is waiting for that hook or tool.

Requests are answered in any order and each side handles many at once. The engine never sends `within`; the channel sends it only for `core.*`.

## Starting

The channel sends `hello` first; any other request before it is refused.

```json
{"protocol": 2, "client": {"name": "my-channel", "version": "1.0.0"},
 "listens": ["PreToolUse", "MessagesAppended"],
 "telemetry": {"endpoint": "https://collector.example", "headers": {}, "attributes": {}}}
```

`listens` names the hook events the channel may have hooks for, or `"*"` for any. A session's hook for an event outside it is refused when the session opens. Within it, the hooks each session declares decide what crosses the wire: the engine sends `hook.run` only for an event some declared hook listens to, so an event nobody listens to (a piece of the stream, `ModelStream`) costs nothing. `telemetry` is optional: OTLP/HTTP spans of every message, agent, model call and tool call, posted by the engine (an `https://` endpoint, or `http://` to `localhost`, `127.0.0.1` or `[::1]` by its parsed host; headers are given as their values, sent as written, a `$` included); `client`, optional, names the channel, and its `name` and `version` become the resource attributes `<name>.client.name` and `<name>.client.version` of every span exported, unless the channel's `attributes` set them. A protocol other than 1 is refused naming both.

The answer:

```json
{"protocol": 2, "engine": {"name": "<name>", "version": "0.133.0", "build": "..."}, "home": "/home/me/.<name>"}
```

## Sessions

### `session.open`

```json
{"id": "optional", "root": "/work", "config": {},
 "resume": {"messages": [], "calls": [], "folders": [], "metadata": {}},
 "attended": true,
 "providers": [{"declared": {...}, "settings": [["api", "https://..."]]}],
 "agents": [{...}], "tools": [{...}], "skills": [{...}], "hooks": [{...}]}
```

- `root`: the folder the session works in, given to every tool and hook.
- `config`: the channel's configuration of this session (the settings the engine keeps: `model`, `effort` and sections it hands back), fired back with `SettingsSaved`.
- `resume`: the conversation (`Message`s), the model calls already made (as `PostModelCall` gave them), the folders and the session's `metadata`, as the channel saved them. With `id` and no `resume` the session starts empty under that id.
- `attended`: whether the channel answers `approve`. A call no hook allows is refused when it does not.
- `providers`: each provider instance, `declared` as the wire protocol declares one (`core/crates/wire/PROTOCOL.md`) (`info`, `settings`, `pricing`, `session` true when it renews a sign-in, and `plan_limits` and `web_search` false) and its `settings` as pairs. The engine calls its methods as the wire protocol says (below).
- `agents`: the first is the one the person talks to; every other one is a subagent some agent may hand work to. Each is `{"name", "description", "instructions", "model": "<provider>:<id>" or null, "effort", "tools": [names] or null, "skills": [names] or null, "subagents": [names] or null, "fork", "read_only", "hooks": [hooks]}`. The first agent's `model` and `effort` are the session's; a subagent without a `model` runs on it.
- `agent_tool`: optional, `{"description", "options": [{"name", "schema", "description", "required"}]}`: the `Agent` tool's description in place of the engine's own (which names no tool of a channel), and arguments the channel adds to it for its own `SubagentStart` hooks to read (`run_in_background`, `isolation`).
- `tools`: every tool any agent names, once: `{"name", "description", "schema" (JSON Schema of the arguments), "read_only", "preview"}`.
- `skills`: `{"name", "description", "instructions", "user_invocable"}`.
- `hooks`: the hooks of every agent of the session, run before an agent's own: `{"id", "name", "event", "tools": [names] or null, "agents": "all" | "main" | "subagents"}`. `id` is the channel's, given back in `hook.run`; `name` is what the engine uses to keep a hook from calling itself.

The answer is `{"id": "<session id>"}`. An `id` a session of this engine already holds is refused: close that session first, or open under another id. A session opens with `SettingsSaved` (`changed` false) and `SessionStart` (`resumed`), both fired before the answer.

### `session.send`

`{"session", "prompt": {"text", "images": [{"media_type", "data"}], "extra"}}`: one message of the person and the whole turn it starts; `images` that are not such a list refuse the call. While it runs the engine sends `session.event` notifications (below), then answers the `Outcome`:

```json
{"text": "the last answer", "input": 1200, "output": 80, "ended": "done"}
```

`ended` is `done`, `cancelled` or `error` (the text is then the refusal, which says what to do). The events of a turn always come before its answer.

### The other calls

| Method | Params | Result |
|---|---|---|
| `session.wake` | `session`, `text` | an `Outcome`: a turn with no words from the person |
| `session.fire` | `session`, `event` (a name the engine does not use; one it fires itself, such as `PreToolUse`, is refused), `input` | the `HookResult` the session's hooks answered |
| `session.compact` | `session`, `focus` (optional) | whether the conversation was compacted: fires `Compact` with the `focus`, and a hook's `messages` replace the conversation (firing `ConversationRewritten`); false when no hook answered with them; a hook's `block` is the error |
| `session.waiting` | `session` | whether to wake the session: fires `Idle`, and true when a hook asked for a message (`run`), which the next `session.wake` carries |
| `session.messages` | `session` | the conversation, `Message[]` |
| `session.metadata` | `session`, `metadata` (optional) | the session's `metadata`; given, it replaces it first |
| `session.add_folder` | `session`, `folder` | whether it was new; fires `FolderAdded` |
| `session.spend` | `session` | `{"total", "by_part", "by_model", "calls"}`, each `Spent` as `sdk::spend` adds it up |
| `session.run_agent` | `session`, `agent` (a subagent of the main agent), `prompt`, `label` | `{"thread", "report"}`: the agent runs in a thread of its own, kept for `session.continue_agent`; its events reach `session.event` |
| `session.assign` | `session`, `thread`, `agent` (a subagent of the main agent), `prompt`, `label` (optional, the agent's name), `history` (optional, the `Message[]` it starts from), `root`, `model`, `effort` (optional) | the report: the agent runs apart under the thread id the channel gives, from that history, in that folder, on that model (named as an agent names one) and effort, and is not kept; a channel answering `SubagentStart` with `update.report` runs a background agent this way in an engine of its own, with the session's `metadata` set first |
| `session.continue_agent` | `session`, `thread`, `message` | the report: the thread carries on with what it already knows |
| `session.threads` | `session` | `[{"id", "agent", "label"}]`, the threads kept |
| `session.skill` | `session`, `skill` | null: the skill is loaded for the next message, as if the person had loaded it |
| `session.set_task` | `session`, `task` (or null) | null: the task every call and span is accounted to |
| `session.set_agent` | `session`, `agent` (as in `session.open`) | null: the main agent from now on; its tools, skills, subagents and provider must have been declared when the session opened, its hooks are new |
| `session.close` | `session` | null; cancels the turn under way, if any, and refuses every call still queued behind it (`the session is closed`), then fires `SessionEnd` and exports the spans |

`session.cancel` is a notification, `{"session"}`: the turn under way stops at its next check (the stream, between tool calls), and its answer says `cancelled`. `session.stop_agent` (`{"session", "thread"}`) stops one agent thread the same way, the rest of the turn going on, and `session.tell_agent` (`{"session", "thread", "text"}`) hands the text to that agent after its next tool call, as it is. Closing the stream closes every session.

A session runs one request at a time: a `session.fire` or `session.messages` sent while a turn runs waits for the turn. Inside a turn, a hook or a tool reaches the session through `core.*`.

## What the engine asks the channel

### `session.event` (notification)

`{"session", "event"}`, where `event` is one of:

| `type` | Fields |
|---|---|
| `turn_start` | |
| `text`, `thinking` | `text` |
| `tool_call` | `id` (the id the model gave the call), `name`, `args`, `preview` |
| `tool_result` | `id` (the call's), `name`, `ok`, `text`, `preview` |
| `usage` | `input`, `output`, `window`: the main agent's last model call |
| `note` | `text`: a retry, or a hook's `show` |
| `skill` | `skill`, `args` |
| `agent_start` | `id`, `agent`, `label`, `args` |
| `agent_step` | `id`, `label`, `tool`, `step`, `tokens` |
| `agent_text` | `id`, `text` |
| `agent_result` | `id`, `ok`, `text` |
| `agent_done` | `id`, `label`, `ok`, `text` |
| `turn_end` | `outcome` |

### `hook.run`

`{"session", "hook": <id>, "event": "<name>", "input": {...}, "ctx": {...}}`. `input` is the event's, as `sdk/typescript/src/types/hooks.ts` lists them (`PreToolUse`: `{"attempt": {"tool", "args", "read_only", "edits", "paths", "root", "skill"}, "past": [{"tool", "args", "ok"}]}`, where `edits` is true only for a tool that does not only read and declares at least one path, so a tool declared over this protocol, which declares none, gets false; a channel's own event: the input it was fired with). `SubagentStart` also carries the agent's `root` and the `messages` it starts from (a fork's copy), and may answer `update.report`: the agent ran elsewhere and this is the call's result. `SubagentStop` carries `kept`: whether the thread stays for `core.tell` to carry on, which a channel may name in the report it answers. `ctx`:

```json
{"session": {"id", "metadata"}, "turn": {"number", "started_ms", "calls"},
 "agent": {"thread": "main", "main": true}, "by": {"kind": "agent", "thread": "main"}, "root": "/work",
 "span": {"trace": "...", "id": "..."}}
```

`by` is `{"kind": "hook", "hook", "event"}` when another hook's work started the event.

The answer is a `HookResult`, every field optional: `context`, `show`, `block`, `confirm`, `allow` (true), `messages` (`{"from", "to", "with": [Message]}`), `run` (`[{"kind": "message", "text"} | {"kind": "tool", "tool", "args"} | {"kind": "agent", "agent", "prompt"}]`), `update` (the event's: `{"system"}`, `{"prompt": {"text"}}`, `{"prompt"}` or `{"root"}` for `SubagentStart`, `{"report"}`, `{"system", "messages"}`, `{"text"}` or `{"shown"}`, `{"groups"}`, `{"args"}`), and `metadata`, the session's metadata as the hook left it, which the engine keeps. An error answer is a hook that failed: it blocks where it guards (`PreToolUse`, `UserPromptSubmit`) and is a line on screen anywhere else. The channel enforces a hook's timeout and answers an error when it runs past it.

### `tool.run` and `tool.preview`

`{"session", "tool", "args", "ctx": {"session": {"id", "metadata"}, "turn": {"number", "started_ms", "calls"}, "agent": {"thread"}, "by", "root", "span": {"trace", "id"}}}`, where `turn` and `by` are as in `hook.run` (`by` null when the engine cannot tell). `tool.run` answers `{"text", "images": [Image], "metadata"}`; an error is a failed call whose `message` the model reads. `tool.preview` (only for a tool declared with `preview`) answers a text or null. The `metadata` a tool sees is the session's as of the last hook, tool or `session.metadata`; the `metadata` it answers, when it is an object, becomes the session's, as a hook's does.

### `core.*`, sent with `within`

While answering `hook.run` or `tool.run`, the channel may call the core back, the request carrying `within` with that call's id:

| Method | Params | Result |
|---|---|---|
| `core.messages` | | `Message[]`, the conversation so far |
| `core.skills` | | the names of the skills loaded since the person's last message |
| `core.llm` | `label`, `messages`, `system`, `model`, `effort`, `prefix` (`main` or `none`), `shown` | the text a model answered, counted and traced under `label` |
| `core.tool` | `name`, `args` | `{"ok", "text"}`: the call, judged by the hooks like any |
| `core.agent` | `name`, `prompt` | the agent's report |
| `core.fire` | `event`, `input` | the `HookResult` of a channel's own event; a name the engine fires itself is refused |
| `core.searches` | | whether the provider in use has a web search |
| `core.search` | `query` | `[{"title", "url", "snippet"}]` |
| `core.threads` | | `[{"id", "agent", "label"}]`, the agent threads kept |
| `core.continue` | `thread`, `message` | the report of that thread carried on |
| `core.set_task` | `task` (or null) | null |

### Providers

Each provider instance is called as the wire protocol calls a provider (`core/crates/wire/PROTOCOL.md`, Providers): `base`, `headers`, `encode`, `frame`, `classify`, `catalog`, `page`, `check` and `finish`, each `{"provider": "<id>", "call": {...}}` plus `ctx` where the method takes one, and `provider.release` when a stream's state is no longer needed. The values are the `sdk` types as `core/crates/wire/src/codec/` writes them. A provider id names one definition for the whole connection. The engine lends nothing to these calls: a definition that needs the network uses the channel's own ports. The engine itself does the HTTP of every turn, streaming the answer into `frame`.

### `telemetry.span` (notification, from the channel)

`{"session" (optional), "span": {"trace", "id", "parent", "name", "start_ms", "end_ms", "attributes": {...}, "events": [{"name", "at_ms", "attributes"}], "error"}}`: a span of the channel's own, ended. With `session` it is exported with that session's spans, at the end of the message or when the session closes; without it, when the stream closes. `trace` and `parent` come from the `span` of a `hook.run` or `tool.run` context for a span beneath the engine's (the agent's span of that moment; both empty when telemetry is off), or are the channel's own for a trace of its own. Attributes keep their type (text, number, boolean); nothing is exported when `hello` gave no `telemetry`.

### `credentials.get`, `credentials.put`

`{"session", "provider"}` answers the provider's sign-in (`Config`: `api_key`, `base_url`, `method`, `auth`) or null; `put` adds `config` as soon as the engine renewed it. Before renewing, the engine asks `get` again and uses what it answers when the token changed meanwhile, so a channel whose sessions share an account answers the newest one. A provider declared with `session` renews an expired sign-in: on the first refusal as unauthorized (or a status `session.retries_after_refresh` names) the engine asks `session.refresh` (`{"previous": Tokens}`, answered with the `Form` to post, or null when it cannot), posts it itself, hands the answer to `session.tokens` (`{"status", "body", "previous", "now_ms"}`, answered with the new `Tokens`), sends the turn again with them and keeps them with `credentials.put`.

### `approve`

`{"session", "tool", "args", "preview", "reason", "from"}`: whether a call may run, when a hook answered `confirm` (`reason` holds its words) or no hook answered; `from` is the thread of the agent that made the call (`explore-1`, or the agent a hook ran), null for the main agent. The answer is `"yes"` or `"no"`.

## Versioning

`hello` carries `protocol`; this is 2. Protocol 2 dropped `problems` from the welcome, named the `SubagentStart` input `prompt` (was `task`), flattened the `Compact` input to `window` (was `usage.window`), wrote every key in snake_case (`compact_at`, `began_ms`, `first_edit_ms`, `turn.started_ms`; were `compactAt`, `beganMs`, `firstEditMs`, `turn.startedAt`) and refuses firing an event the engine fires itself. A change that an older side cannot read raises it. Fields added to an object do not: each side ignores what it does not know.
