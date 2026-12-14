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
| the session protocol (`beta serve`) and this SDK | memory, watches, mail between sessions, remote control, browser extension, i18n, brand |

**Every extension carries `metadata`**, free JSON fields given at definition and changed while the session runs; the session's own `metadata` is saved with its conversation. The core never reads them.

**Every moment of the engine is a hook event.** A behaviour a channel wants to change is a new event in `hooks.ts`, never a new kind of extension and never a policy in the core. Events missing today are added as a channel needs them.

## Types

| File | What |
|---|---|
| `engine.ts` | `createEngine`, `Engine`, `Session`, `Turn`, `Agents` |
| `extensions.ts` | `Tool`, `Agent`, `Skill`, `Style`, `Metadata` |
| `hooks.ts` | every hook event, its input and its answer, and what a hook may do with the core |
| `ports.ts` | the three ports the core reaches |
| `provider.ts` | a provider's definition, its instance and the models it makes |
| `events.ts`, `interaction.ts` | what a screen draws, and the one thing the core asks the person: may this call run |
| `conversation.ts`, `models.ts`, `usage.ts`, `telemetry.ts` | data |
| `protocol.ts` | the wire between the SDK and `beta serve` |
| `define.ts` | `defineTool`, `defineAgent`, `defineHook`... `createProvider` and `createEngine` |
| `example.ts` | a channel built from nothing: provider instances, agents with their models and subagents, tools in a sandbox, hooks for secrets, the meter, the title, compaction and the call limit |

## Moving the Rust code

The core already takes every implementation through `Parts`; most of the work is moving code, not redesigning it. The CLI's end-to-end tests must pass at every step, which is what keeps the CLI's features while the code moves.

1. **Contract.** `sdk` gets one `Hook` with the events of `hooks.ts` in place of `Guardrail`, `Reminder`, `Veil` and `Prompts`; `Agent` carries its model, tools, skills, subagents and hooks; the ports narrow to the three above. `harness` fires the events where it used its texts, and `Store` gives way to those events and `resume`. Modes leave the core: a channel keeps its mode in the session's `metadata` and judges calls with its own `PreToolUse` hooks.
2. **Move, same repository.** `src/` (all but telemetry), `crates/{ui,local,browser,remote,plugin,commands,cli,sys,httpd,ws,toml,regex,encoding}`, `plugins/` and `vendor/lsp/` move under `channels/cli/`. `tests/architecture.rs` gains a rule: no core crate depends on anything under `channels/`. Telemetry moves into the core.
3. **Strip `harness` of policy**, one piece per pull request, each into the CLI channel behind a hook or a port. Done: the compaction (a `ContextFull` and `Compact` hook), `advisor_tool`, `web_fetch` and `WebSearch` (tools reaching the core through `ToolCtx::core`; a search goes through `Core::search`, and `Core::searches` tells a hook whether the provider in use has one), the language note and `sdk::Prompts`, `llm` at events outside a turn, the agents' models (the channel's `Models` resolver; the core has no tiers, and the Agent tool's model names come from `Models::offered`) and "always allow"; `Store` is gone: the conversation is saved by the channel from `MessagesAppended` and `ConversationRewritten`, the calls, turns, helpers and folders from `PostModelCall`, `TurnEnd`, `SubagentStop` and `FolderAdded`, the configuration from `SettingsSaved` (`changed: true`), and all of it comes back through `Session::resume` (`Resumed { messages, calls, folders }`) and `Host::config`; `/metrics`, the usage lines and listing sessions are the channel's; masking and the "full" threshold are a `UserPromptSubmit` hook told the `Room` (the core keeps only `ContextFull` for a turn refused as too long); the 100-call limit is a `PreModelCall` hook; the command hooks runner is the channel's, its agents run through `Core::agent`; the settings only the channel reads (insights, suggestions, meter, code mode, command hooks, connectors, environment, telemetry) are sections the core keeps as they are; the system prompt's workspace line, output style and the listings of agents and skills are the channel's `SystemPrompt` hook (the event carries the agents and skills), the side question is a `Core::llm` call on the main prefix, a stopped agent is told by `SubagentStop`'s `stopped`, worktree isolation is the channel's `SubagentStart` hook placing the agent with `Update::Root` (the event carries the thread and the call's arguments, and the channel adds its options to the Agent tool with `Parts::agent_options`), and the wake-up note is the channel's; the `!` command and checking `/add-dir` are the channel's (the core keeps the folders it is given, firing `FolderAdded`, and the channel tells the agent of them and of the commands the person ran in its own `UserPromptSubmit` hooks); the sign-ins are the channel's: each provider reaches the core as an `sdk::Instance` with its `Settings` and `Credentials`, and `/connect`, the vault, the variables that lend a sign-in and `beta sign-in` live in the CLI. Left, each with what moving it needs:
   - **Background agents**: `run_in_background` in the Agent tool, `engine/detach.rs` (the task file and the `Launcher` port), `session/detached.rs` (`Session::detached`, `chore`, `task_metadata`), `relay.rs` and `session/relayed.rs` (approvals and questions through files), `feed.rs`. Needs: `SubagentStart` answered with `Update::Report` meaning "the agent ran elsewhere, this is the call's result" (the event already carries the thread and the call's arguments; it also needs the thread's starting messages, for a fork), a public `Session` call that runs one agent with a given front (`Engine::alone` today) plus a way to set the session's `metadata`, and the CLI taking the task file, the launcher, the relayed front and the feed, its `PostToolUse` hook serving the relay where `Rules` calls `relay_asks` today.
   - **Mail between sessions**: `mail/` (badges, letters, idle notifications), `SendMessage` and `ListAgents`, `Engine::letters`. Needs: `Core::session()` (a tool's session id), `Core::threads()` and `Core::tell(thread, message)` (carrying an agent thread on, which stays in the core), the letters handed in by the CLI's `UserPromptSubmit`, `PostToolUse` and `Idle` hooks, and the badges written at `SessionStart`, `UserPromptSubmit`, `TurnEnd` and `SessionEnd`.
   - **`metadata.task`**: `dispatch::task` reads the `task` key of the session's metadata for the accounting (`Call::task`), the spans (`task_id`) and the badges; a channel should hand it in through a mechanism of its own (a `PostModelCall` update of the call, a field of the trace) instead of a key the core reads.
   - **`HEARD`**: the core puts its note before what `Front::heard` returns; the CLI's fronts (the screen and the relayed front) should return it with the note.
   - **`Host` ports**: the core still calls `files` (the above), `shell` and `vault` only to fill `ToolCtx` for the channel's tools, `browser` and `callback` to fill the provider's `Ctx`, and `launcher` (background agents); `env` is no longer read by the core but the CLI's commands still reach it through `Host`. Once the above move, `Host` narrows to `Http`, `Clock`, `Random`, the `Front`, the tracer and the `ToolCtx` ports, and `channels/cli/tests/architecture.rs` gains a test that `harness` and `runtime` never call the others.
   - **Deliberate**: `Saved` keeps `model` and `effort` (the main agent's, as the channel gives them) and the sections it is handed back; `READ_ONLY` and `FORKED` stay in `notes.rs` as texts of the core's own mechanisms (a read-only agent's refusal, the fork's first message).
4. **`beta serve --stdio`** (JSON lines, the plugins' envelope; WebSocket for the mobile) and the TypeScript SDK over it, tested by running the CLI's scenarios through the SDK.
5. **Rewrite `CLAUDE.md`** for the core alone (contracts, hook events, the protocol, the SDK); what it says today about the CLI, its tools, guardrails, modes and screens moves to `beta-cli`'s own.
6. **Split the repositories:** `beta` (core and SDK), `beta-cli`, `beta-mobile`. The desktop app was moved out unchanged, for later.

## Open questions

- JSDoc in the SDK against the repository's no-comment rule.
