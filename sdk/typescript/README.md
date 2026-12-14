# beta: core and SDK

The core is mechanism only. Every implementation belongs to a channel (CLI, desktop, mobile, a server), each written from scratch, sharing no implementation code. The core never reads a file, runs a command or knows a setting.

## The boundary

| Stays in the core | Goes to each channel |
|---|---|
| the loop (`runtime`): stream, tool calls, parallel reads, retries | tools: Bash, Read, Write, Edit, Grep, Glob, LSP, REPL, WebFetch, WebSearch, connectors, TodoWrite, Monitor, cron |
| the gate: `PreToolUse` hooks of the session, then the agent's; a call none answers is asked of the person | what were guardrails (secrets, sensitive, workspace, worktree, plain, frozen, failures, cycle), now `tool.before` hooks |
| the hook events and their order (`hooks.ts`) | every hook: what were reminders, guardrails, command hooks, the veil and every text `sdk::Prompts` held (title, compaction, side questions, advisor, notes) |
| `Agent` and `Skill` tools, threads, forks | agents (each with its model, tools, skills, subagents and hooks), permission modes, styles, `.agents/`, `AGENTS.md`, settings |
| replacing messages safely (a tool result never leaves its call), the cached prefix for one-off calls | when and how to compact or mask |
| metering every model call, telemetry (OTLP GenAI spans), and `Span` for a channel's own spans beneath the core's | metrics, `/status`, usage screens |
| the `Provider` contract | provider definitions and instances, sign-ins, plugins |
| ports: `Http`, `Clock`, `Random`; nothing is kept by the core |  their implementations, each provider instance's `Credentials`, and every saving: the conversation, calls, records and settings through hooks (`MessagesAppended`, `ConversationRewritten`, `PostModelCall`, `TurnEnd`, `SubagentStop`, `FolderAdded`, `SettingsSaved`), handed back with `resume` and `config` |
| the session protocol (`beta-engine`) and this SDK | memory, watches, mail between sessions, remote control, browser extension, i18n, brand |

**Every extension carries `metadata`**, free JSON fields given at definition and changed while the session runs; the session's own `metadata` is saved with its conversation. The core never reads them.

**Every moment of the engine is a hook event.** A behaviour a channel wants to change is a new event in `hooks.ts`, never a new kind of extension and never a policy in the core. Events missing today are added as a channel needs them.

## Using the SDK

`src/` is the SDK, `@beta/sdk`: a channel written in TypeScript runs the engine as a child process (`beta-engine --stdio`, built from `engine/stdio/` in this repository) and brings everything else in its own process. Its types, in `src/types/`, are the one description of the contract in TypeScript: what the hook events carry, what a session offers and what a provider definition must do. It has no runtime dependency; `typescript` is its only development one.

```ts
import { createEngine, createProvider, defineAgent, defineHook, defineTool } from "@beta/sdk";

const openai = createProvider(openaiApi, { credentials: { get: async () => ({ api_key: key, base_url: "", method: "key", auth: null }), put: async () => {} } });
const note = defineTool<{ path: string }>({
  name: "note", description: "Writes a note.", schema: { type: "object", properties: { path: { type: "string" } } },
  run: async (ctx, args) => `noted ${args.path}`,
});
const guard = defineHook({ name: "guard", event: "PreToolUse", run: (_ctx, { attempt }) => (attempt.tool === "note" ? { allow: true } : undefined) });
const keep = defineHook({ name: "keep", event: "MessagesAppended", run: (ctx, { messages }) => db.append(ctx.session.id, messages) });

const engine = await createEngine({ transport: { kind: "stdio", binary: "/path/to/beta-engine" } });
const session = await engine.session({
  root: "/work",
  agent: defineAgent({ name: "main", description: "Takes notes", instructions: "You take notes.", model: openai("gpt-5", { effort: "low" }), tools: [note] }),
  hooks: [guard, keep],
  handlers: { approve: async (request) => (await askThePerson(request)) ? "yes" : "no" },
});
const turn = session.send("note the plan");
for await (const event of turn) draw(event);
const outcome = await turn;
```

`session.send` returns a `Turn`, both the stream of `SessionEvent`s and the promise of the `Outcome`. To resume, open a session with the same `id` and `resume: { messages, metadata, calls, folders }`, as the channel's hooks saved them.

### How it maps to the protocol

| The SDK | The wire (`crates/serve/PROTOCOL.md`) |
|---|---|
| `createEngine` | spawns the engine with `--stdio`, says `hello` with `listens: ["*"]` and the telemetry; `welcome` is the answer |
| `engine.session` | `session.open`: the agent and every subagent it reaches, their tools, skills and hooks (each hook numbered), the providers of their models, `attended` when `handlers.approve` is given; the session's id is made here when not given, so hooks fired while it opens already reach it |
| `session.send`, `wake` | `session.metadata` with the session's `metadata`, then `session.send` or `session.wake`; `session.event` notifications feed the `Turn` and every `on` listener; the answer is the `Outcome` |
| `session.cancel`, `turn.cancel` | the `session.cancel` notification, and the turn's `signal` aborts |
| a hook's `run` | `hook.run`, routed by session and hook number; `ctx.llm`, `tool`, `runAgent`, `fire`, `searches`, `search` are `core.*` requests sent `within` it; the answer carries the session's `metadata`; a hook past its `timeout` (30 s) fails |
| a tool's `run`, `preview` | `tool.run`, `tool.preview`; a string or `{ text, images }` |
| a provider definition | the plugin provider methods: `encode` keeps the stream's state under a number until `provider.release`, `frame` is called once per frame, `catalog` answers through `finish`; `credentials.get` and `put` reach the instance's `Credentials` |
| `agentTool` | `agent_tool` of `session.open`: the `Agent` tool's description and the options the channel adds to it |
| `session.agents.run`, `continue`, `threads` | `session.run_agent`, `session.continue_agent`; `threads()` is kept from the events |
| `session.assign` | `session.metadata` with the session's `metadata`, then `session.assign`: a subagent run apart under the thread id given, from the `history` given, in `root`, on `model` and `effort`, not kept; how a channel runs a background agent in an engine of its own |
| `session.agents.stop`, `tell` | the `session.stop_agent` and `session.tell_agent` notifications |
| `session.agents.skill`, `setTask`, `setAgent` | `session.skill`, `session.set_task`, `session.set_agent` (only what the session declared when it opened) |
| `ctx.threads`, `ctx.continue`, `ctx.setTask` | `core.threads`, `core.continue`, `core.set_task` |
| `handlers.approve` | `approve`; without it the session is unattended and such a call is refused |
| `session.messages()`, `spend()` | kept in the SDK by its own `MessagesAppended`, `ConversationRewritten` and `PostModelCall` hooks |

The engine does the HTTP of every model call itself, through curl, so streams never cross the wire; `ports` (Node's `fetch`, clock and random by default) serve only the provider definitions' own work, such as `catalog`. The binary is found from `transport.binary`, then `BETA_BINARY`, then the platform package `@beta/sdk-<platform>-<arch>` (`bin/beta-engine`), which ships the engine as an optional dependency of `@beta/sdk`, one per platform, the way esbuild ships its binaries, then the first runnable `beta-engine` in a folder of the `PATH` (searched by the SDK itself, without a shell).

Spans: `ctx.span` stands for the engine's span of that moment (the message's, or the subagent's); its `child` opens a span beneath it that `end` sends as `telemetry.span`, exported with the engine's own spans of that session, and `engine.span` opens one in a trace of its own, exported when the engine closes. Without `telemetry` in `createEngine` both record nothing. A tool's `ctx.session.metadata`, changed while it runs, is sent back with its result and becomes the session's, as a hook's is. `tool_call` and `tool_result` events carry the id the model gave the call.

A provider definition with `session` (`refresh`, answering the `Form` to post, `tokens`, reading the answer, and optionally `retriesAfterRefresh`) has its expired sign-in renewed by the engine on the first unauthorized refusal, and the new one reaches its `Credentials.put`.

`ToolContext.printed` and `emit` reach the session's own listeners, as `running` and `custom` events for the channel's own screen; they never cross to the engine, and `ctx.fire` is how an event reaches the engine's hooks. `relist` lists through the provider definition.

Transports: the SDK starts the engine and speaks over its standard input and output. Any other transport (a WebSocket, a socket to another machine) is a channel's: it bridges `beta-engine`'s standard input and output, or a channel in Rust calls `serve::serve` with any reader and writer.

`make sdk-check` builds the engine (`cargo build -p stdio --bin engine`) and runs `npm ci` and `npm test` here: a strict `tsc` build, then `node --test` on the unit tests and on the end-to-end tests, which start the real binary with a provider written in TypeScript replaying fixed answers from a local server, a tool, a `PreToolUse` hook, a persistence hook and a resume. CI runs it on Node 22; `make check` does not, so a machine without Node still checks the Rust.

## Packages

To use the SDK of a checkout of this repository before any package is published, run `make compile` at its root: it installs `beta-engine` into `~/.local/bin` (`BINDIR=` to change it, a folder on the `PATH`) and registers this SDK with `npm link`. In the channel's project, `npm link @beta/sdk` then makes `import ... from "@beta/sdk"` load it, and `createEngine` finds the engine on the `PATH`. Run `make compile` again after pulling; the channel sees the new build at once. `npm unlink @beta/sdk` in the channel, and `npm unlink -g @beta/sdk`, undo it.

`make npm` (from the repository's root) builds the engine for this machine and the SDK and assembles the packages in `dist/npm/`: `sdk/` is `@beta/sdk`, and `sdk-<platform>/` is `@beta/sdk-<platform>` for each engine found in `dist/engine/<platform>/` (`make engine-linux` adds the two static Linux builds, `make engine-darwin-x64` and the others one more). Everything is named from `brand.toml` and versioned from `Cargo.toml`: `npm run build` writes `src/brand.ts` before compiling, and `scripts/npm.sh` writes each `package.json`. For a tag, `release.yml` builds the four engines (`linux-x64`, `linux-arm64`, `darwin-x64`, `darwin-arm64`), packs the five packages and attaches the `.tgz` files to the GitHub release.

Publishing is not done: it needs an npm account that owns the `@beta` scope (the name in `brand.toml`), an automation token kept as a repository secret (`NPM_TOKEN`), and a step after `npm` in `release.yml` running `npm publish <file>.tgz --access public` (or `restricted` for a private scope) for each platform package first and `@beta/sdk` last, ideally with `--provenance` and `id-token: write`. Until then a channel installs the two `.tgz` files of the release it wants, the SDK and its platform's engine.

## Types

| File of `src/types/` | What |
|---|---|
| `engine.ts` | `Engine`, `Session`, `Turn`, `Agents`, the options of each and the `Transport` |
| `extensions.ts` | `Tool`, `Agent`, `Skill` and what a hook or a tool is told of the session, the turn, the agent and a call (`Attempt`, `Past`) |
| `hooks.ts` | every hook event (`HookEvents`), its input and its `update`, the `HookResult`, and the `Context` a hook or a tool gets |
| `events.ts` | what a screen draws (`SessionEvent`) and the one thing the engine asks the person, `Approval` |
| `provider.ts` | a provider's definition, its instance, its `Credentials` and the stream it reads |
| `models.ts`, `ports.ts`, `conversation.ts`, `usage.ts`, `telemetry.ts`, `json.ts` | data and the three ports |

Every exported type, field and method of `src/types/` carries a JSDoc block (`/** ... */`), which an editor shows; it is the one place a comment is allowed (`crates/rules/tests/architecture.rs`).

`example/channel.ts` is a channel built from nothing: provider instances, agents with their models and subagents, tools in a sandbox, hooks for secrets, the meter, the title, compaction, the call limit and saving to a database. `npm test` compiles it.

A channel adds events of its own by merging into `HookEvents` and fires them with `ctx.fire` or `session.fire`:

```ts
declare module "@beta/sdk/dist/src/types/hooks" {
  interface HookEvents { SessionNameSet: { input: { title: string }; update: never } }
}
```

### Hook events

Hooks run in order, the session's before the agent's, each given the value the one before it answered as `update`.

| Event | When, and what an answer does |
|---|---|
| `SessionStart` | a session opened or resumed (`resumed`) |
| `SessionEnd` | the session closes |
| `SystemPrompt` | an agent's system prompt is built: the engine gives only the agent's instructions, with the agents it may hand work to and its skills as data; `update.system` adds the rest (the workspace, a style, the listings) |
| `UserPromptSubmit` | a message of the person, before it joins the conversation: `block` refuses it, `messages` replaces earlier messages first (masking, or a compaction when `room` says the context is near its end; the engine holds no threshold of its own), `update.prompt` changes it |
| `SubagentStart` | a subagent about to start, with its thread, the `Agent` call's arguments (the channel's own options among them), its root and starting messages (a fork's copy): `update.prompt` is what it is told, `update.root` the folder it works in (a worktree), `update.report` means it ran elsewhere and is the call's result, with no `SubagentStop` after; `block` refuses the call |
| `SubagentStop` | a subagent finished (`stopped` when the person stopped it): `update.report` is what its caller gets |
| `PreModelCall` | before each model call: `block` ends the turn with its reason |
| `ModelRequest` | the request on its way out, a copy: `update` changes what the model sees, never what is kept; `block` refuses the call |
| `ModelStream` | each piece of the answer in order, `last` closing a block: `update.text` replaces the piece shown and kept (empty holds it back for a later one), `update.shown` only the piece shown, so a signed thinking stays valid |
| `PostModelCall` | after each model call: the reply as it joins the conversation, its label, model, stop reason and what it cost |
| `PreToolBatch` | the calls of one reply before any runs: `update.groups` lists the ones that run together; one at a time without it |
| `PreToolUse` | before a call, the session's hooks then the agent's: `block` refuses it and always wins, `confirm` asks the person, `allow` runs it; with none of the three the person is asked. `update.args` replaces its arguments, and the call is judged again with them |
| `PostToolUse` | after a call: `update.text` replaces the result the model reads |
| `StepEnd` | after each step of the main agent: a reading of the turn, the context, the tokens, the cost and the time |
| `Stop` | the agent wants to stop: `block` sends it back to work with the reason |
| `TurnEnd` | the turn ended: how, when it began, the approvals asked, its first edit and every call it made |
| `ContextFull` | the provider refused the turn as too long: `messages` is applied and the turn sent once more; no answer fails it |
| `Compact` | the person asked for a compaction: `messages` replaces the conversation, `block` says why it failed, no answer means nothing to compact |
| `ConversationRewritten` | earlier messages were replaced: the whole conversation, to save in place of the old one |
| `MessagesAppended` | messages joined the main conversation, exactly those, after each step and at the end of the turn: saving them as they come keeps a conversation that resumes to the same bytes |
| `Idle` | the session waits for its person: `run` with a message wakes it |
| `SettingsSaved` | the configuration, once when the session opens (`changed` false) and after every change (`changed` true, for the channel to write) |
| `FolderAdded` | a folder joined the session's workspace |

Every `HookResult` field means the same at every event: `context` is text the model reads with what it gets next, `show` a line on every screen that the model never sees, `block` stops what the event is about and wins over every other answer, `confirm` asks the person yes or no (a no is a block), `allow` goes on without asking unless another hook blocks or confirms, `messages` replaces a range of the conversation (the first hook's wins, and a tool result never leaves its call), `run` asks for a message, a tool call or an agent right after this moment, and `update` is the event's new value. A hook that throws or runs past its `timeout` (30 s) fails closed where it guards (`PreToolUse`, `UserPromptSubmit`) and open elsewhere. Work a hook starts (`ctx.llm`, `ctx.tool`, `ctx.fire`) goes through every hook of its events except the one that started it, so a hook never calls itself without end.

What the `Context` offers a hook or a tool: `session` (its id, start, main agent and free `metadata`), `turn`, `agent` (the thread, `main` or `explore-1`, and its definition), `by` (an agent, or the hook whose work this is), `root`, `span`, `signal` (aborted when the person interrupts), `messages()`, `skills()` (loaded since the person's last message), `llm` (one model call answered here, without tools, counted and traced under its `label` and passing the `ModelRequest` and `ModelStream` hooks; `prefix: "main"` sends it under the main agent's own system prompt, tools and cache key, as a compaction does; `shown` streams it to the screens), `searches()` and `search` (the web search of the agent's provider), `tool` (a call judged like any other), `runAgent` (an agent run apart, under the label `hook <agent>`) and `fire`.

## Moving the Rust code

The core already takes every implementation through `Parts`; most of the work is moving code, not redesigning it. The CLI's end-to-end tests must pass at every step, which is what keeps the CLI's features while the code moves.

1. **Contract.** `sdk` gets one `Hook` with the events of `hooks.ts` in place of `Guardrail`, `Reminder`, `Veil` and `Prompts`; `Agent` carries its model, tools, skills, subagents and hooks; the ports narrow to the three above. `harness` fires the events where it used its texts, and `Store` gives way to those events and `resume`. Modes leave the core: a channel keeps its mode in the session's `metadata` and judges calls with its own `PreToolUse` hooks.
2. **Move, same repository.** `src/` (all but telemetry), `crates/{ui,local,browser,remote,plugin,commands,cli,sys,httpd,ws,toml,regex,encoding}`, `plugins/` and `vendor/lsp/` move under `channels/cli/`. `tests/architecture.rs` gains a rule: no core crate depends on anything under `channels/`. Telemetry moves into the core.
3. **Strip `harness` of policy**, one piece per pull request, each into the CLI channel behind a hook or a port. Done: the compaction (a `ContextFull` and `Compact` hook), `advisor_tool`, `web_fetch` and `WebSearch` (tools reaching the core through `ToolCtx::core`; a search goes through `Core::search`, and `Core::searches` tells a hook whether the provider in use has one), the language note and `sdk::Prompts`, `llm` at events outside a turn, the agents' models (the channel's `Models` resolver; the core has no tiers, and the Agent tool's model names come from `Models::offered`) and "always allow"; `Store` is gone: the conversation is saved by the channel from `MessagesAppended` and `ConversationRewritten`, the calls, turns, helpers and folders from `PostModelCall`, `TurnEnd`, `SubagentStop` and `FolderAdded`, the configuration from `SettingsSaved` (`changed: true`), and all of it comes back through `Session::resume` (`Resumed { messages, calls, folders }`) and `Host::config`; `/metrics`, the usage lines and listing sessions are the channel's; masking and the "full" threshold are a `UserPromptSubmit` hook told the `Room` (the core keeps only `ContextFull` for a turn refused as too long); the 100-call limit is a `PreModelCall` hook; the command hooks runner is the channel's, its agents run through `Core::agent`; the settings only the channel reads (insights, suggestions, meter, code mode, command hooks, connectors, environment, telemetry) are sections the core keeps as they are; the system prompt's workspace line, output style and the listings of agents and skills are the channel's `SystemPrompt` hook (the event carries the agents and skills), the side question is a `Core::llm` call on the main prefix, a stopped agent is told by `SubagentStop`'s `stopped`, worktree isolation is the channel's `SubagentStart` hook placing the agent with `Update::Root` (the event carries the thread and the call's arguments, and the channel adds its options to the Agent tool with `Parts::agent_options`), and the wake-up note is the channel's; the `!` command and checking `/add-dir` are the channel's (the core keeps the folders it is given, firing `FolderAdded`, and the channel tells the agent of them and of the commands the person ran in its own `UserPromptSubmit` hooks); the sign-ins are the channel's: each provider reaches the core as an `sdk::Instance` with its `Settings` and `Credentials`, and `/connect`, the vault, the variables that lend a sign-in and `beta sign-in` live in the CLI. Then, in round six: background agents (a `SubagentStart` hook answering `Update::Report` means the agent ran elsewhere and gives the call's result; the event carries the thread's root and starting messages; `Session::assign` runs one agent on a given front and `Session::set_metadata` sets the session's metadata for the process the channel started; the task file, the `Launcher`, the relay, the relayed front and the feed are `builtin::background` and `cli::app::detached`), mail between sessions (`SendMessage`, `ListAgents`, badges, letters and idle notices are `builtin::mail`, reaching the core's agent threads through `Core::session`, `Core::threads` and `Core::tell`), the task (named with `Core::set_task` or `Session::set_task` instead of a `metadata` key), the note before what the person tells a working agent (`Front::heard` returns the whole note) and the ports (`harness::Host` holds only what the core uses; the channel's `Files`, `Shell`, `Vault`, `Browser` and `Callback` come as `harness::Lent`, handed untouched to `ToolCtx` and the provider's `Ctx`, and `the_mechanism_never_calls_the_ports_it_lends_to_tools_and_providers` holds `harness` and `runtime` to it). Nothing is left to move; kept on purpose:
   - `Saved` keeps `model` and `effort` (the main agent's, as the channel gives them) and the sections it is handed back.
   - `READ_ONLY` and `FORKED` stay in `notes.rs` as texts of the core's own mechanisms (a read-only agent's refusal, the fork's first message).
   - A declared path is resolved through the tool's own `Files::real` by `Tool::declared`, the contract's provided method: resolving is part of declaring a path, and the runtime only asks the tool.
   - The session's `metadata` stays a free value the core keeps for hooks and never reads.
4. **The engine program (`beta-engine --stdio`)** (JSON lines, the wire protocol's envelope, `crates/wire/PROTOCOL.md`) and the TypeScript SDK over it. Done: the protocol (`crates/serve/PROTOCOL.md`), the engine's side (`crates/serve`), the engine program (`engine/stdio`, at first the CLI's `serve` subcommand) and the SDK above with its end-to-end tests. Then the agent calls (`session.agents`, `session.assign`), sign-in renewal for a definition and the platform packages. Left: running the CLI's scenarios through the SDK. Transports other than stdio are a channel's.
5. **Rewrite `CLAUDE.md`** for the core alone (contracts, hook events, the protocol, the SDK). Done: what it said about the CLI, its tools, guardrails, modes and screens is `beta-cli`'s own `CLAUDE.md`.
6. **Split the repositories.** Done: `beta` (core, engine and SDK) and `beta-cli` (https://github.com/brunozilio/beta-cli, the terminal channel with its history since it moved under `channels/cli/`, taking the core crates by git tag). There is no mobile or desktop repository for now.

## Open questions

- JSDoc in the SDK against the repository's no-comment rule.
