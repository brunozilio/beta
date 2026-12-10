# Beta

A small agent harness for a workshop, in Rust. Minimum features, nothing coupled to one front end or one machine.

The repository holds the contracts (`crates/sdk`), the core (`crates/runtime`, `harness`), the adapters (`crates/ui`, `local`, `browser`) and, in `src/`, the domain: every implementation of the `sdk` (AI providers, agents, skills, hooks, modes, styles, tools). The slash commands and the views they open are `crates/commands`, which speaks only to the `Console` port; the terminal front and the program `beta` are `crates/cli`. A `mock` provider (`crates/cli/tests/end_to_end/mock/`) exists only in the tests: it plays scripted answers through the real loop, so the assembly is tested without an account. The program itself offers only real providers.

## Commands

- `make check` runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`. All three must pass before a change is done.
- `make hooks` turns on the git hooks: `pre-commit` runs `make check`, `commit-msg` requires Conventional Commits.
- `.claude/settings.json` wires the Claude Code hooks in `.claude/hooks/`: `start.sh` turns on the git hooks when a session starts, `guard.sh` refuses an edit to the main checkout, `format.sh` runs `rustfmt` on a Rust file after each edit, and `check.sh` runs `make check` in every worktree with uncommitted changes before a turn ends.
- `make compile` builds in release and installs or replaces the binary at `~/.local/bin/beta` (`BINDIR` overrides the folder), copying to a temporary name and renaming so a running `beta` is not overwritten in place.
- `make run` opens the screen. `BETA_HOME` chooses where settings, sign-ins and conversations live (default `~/.beta`).

## Principles

- SOLID, DRY, KISS, YAGNI, Separation of Concerns, Clean Architecture. No overengineering.
- Never couple. The front end may become web or desktop, the filesystem may be cloud or SFTP, commands may run in a VM, a sandbox or over SSH. The core speaks only to ports.
- Security from the start: validate every input that crosses a port, least privilege, no credentials in code or logs (OWASP Top 10).
- Tests are written with the code: unit, integration, end to end, regression, security, performance where it matters.
- Point out duplication, debt and bottlenecks. No large refactor outside the task without asking.

## Code rules

Enforced by the tools:

| Rule | Where |
|---|---|
| Formatting | `rustfmt.toml` |
| No `unwrap`, `expect`, `panic!`, `todo!`, `dbg!`, `println!`, `eprintln!`, `process::exit` outside tests | `[workspace.lints]` in `Cargo.toml` |
| Functions up to 60 lines, 7 arguments, 5 levels of nesting, cognitive complexity 15 | `clippy.toml` |
| Files up to 300 lines before `#[cfg(test)]`, one responsibility each; `tests.rs`, `testing.rs` and `testkit` are exempt | `tests/architecture.rs` |
| No external crates | `tests/architecture.rs` |
| A crate depends only on what its layer allows | `tests/architecture.rs` (`LAYERS`) |
| The core never uses `std::fs`, `std::process`, `std::net`, `std::env`, stdin, stdout or stderr | `tests/architecture.rs` (`CORE`) |
| `unsafe` only in `crates/ui/src/tty.rs` | `tests/architecture.rs` |
| No `#[allow]` or `#[expect]`: fix the code | `tests/architecture.rs` |
| No comments in code, `config.toml`, manifests, scripts or workflows | `tests/architecture.rs` |
| Conventional Commits | `.githooks/commit-msg` |

Not enforced by a tool, still required:

- English only: identifiers, strings, tests, commit messages.
- Errors are `Result<T, String>` with text that says what to do next.
- A trait only when it is a port or an extension point.
- Tests live next to the code in `#[cfg(test)]` modules; a test name is a sentence about behaviour.
- No dead code.

## Architecture

Dependencies point inward: adapters and the core depend on the contracts, never on each other.

| Layer | Crates | May depend on |
|---|---|---|
| Leaves | `json`, `encoding`, `sys`, `httpd`, `ws` | nothing; `ws` on `encoding` |
| Formats | `toml` | `json` |
| Contracts | `sdk` | `json` |
| Core | `runtime`, `harness` | `sdk`, `json`, and `harness` on `runtime` |
| Adapters | `ui`, `local`, `browser` | `sdk` and leaves |
| Test support | `testkit` | `sdk`, `json`; only as a dev-dependency of the core |
| Domain | `src/` (`builtin`) | `sdk`, leaves and `toml` |
| Commands | `commands` | `builtin`, `harness`, `browser`, `sdk`, `json`, `sys`; never `ui` |
| Front and program | `cli` | everything, `builtin` and `commands` included |

Adding a crate means adding it to `LAYERS` in `tests/architecture.rs` first.

`src/` is the domain: the implementations of the `sdk`, with no screen, no terminal and no machine access. It has one folder per concern and no loose file besides `lib.rs`:

| Folder | Holds |
|---|---|
| `ai_providers/` | the AI providers, their wire formats and defaults |
| `agents/`, `skills/`, `modes/`, `styles/` | the agents, skills, permission modes and output styles |
| `hooks/` | guardrails and reminders |
| `store/` | `JsonFiles`, the `Store` the program uses: `config.json` and `sessions/<id>.jsonl` with `<id>.title` and `<id>.usage` under the home folder, over the `Files` port |
| `prompts/` | every text the core says to a model or to the person on its own: compaction, side questions, forks, the small-model tasks, the advisor; handed to the core as `sdk::Prompts` in `Parts::prompts` |
| `tools/` | the tools; `tools/connector/` holds the ones that reach a service over MCP or REST |

`crates/commands` holds the slash commands and what they open, with no terminal: they speak to the `Console` port (`src/console.rs`) in plain data (texts, choices, label and value fields, menu entries, a semantic `Tone`), so a web or desktop front can reuse them by implementing it:

| Path | Holds |
|---|---|
| `src/console.rs` | the `Console` port: notices, dialogs, tabs, slider, fields panel, context gauge, menus, and running a turn while the front keeps taking input |
| `src/app.rs`, `src/turn.rs` | `App`, what every command is handed, and one turn, a compaction, a side question or a wake-up |
| `src/slash/` | one slash command per file, only its name, description and a call into a view; `registry.rs` lists them, `menu.rs` builds the menus |
| `src/views/` | what a command opens: one file per view, a folder when it needs more than one |

`crates/cli` is the terminal front, the only place that knows about the screen:

| Folder | Holds |
|---|---|
| `src/app/` | startup and the read loop (`Repl`), which builds a `commands::App` over the terminal console |
| `src/screen/` | the terminal `Front`, the terminal `Console` (`console.rs`, which also pumps keys during a turn) and the layout of the fields panel (`panel.rs`) |
| `tests/end_to_end/` | the scripted `mock` provider and the end-to-end tests, by subject |

A new concern gets its own folder; a file never grows a second responsibility to avoid creating one.

Extension points, each one file implementing one trait plus one line in the registry:

| To add | Implement | In |
|---|---|---|
| Tool | `sdk::Tool` | `src/tools/`; a service reached over MCP or REST is a connector in `src/tools/connector/`, added by configuration |
| Agent | `sdk::Agent` | `src/agents/` |
| Skill | `sdk::Skill` | `src/skills/` |
| Permission mode | `sdk::Mode` | `src/modes/` |
| Output style | `sdk::Style` | `src/styles/` |
| Guardrail | `sdk::Guardrail` | `src/hooks/guardrails/` |
| Reminder | `sdk::Reminder` | `src/hooks/reminders/` |
| Slash command | `commands::Command` | `crates/commands/src/slash/`, listed in `registry.rs` |
| AI provider | `sdk::Provider` | `src/ai_providers/<provider>/` |

The task flow is the skills `task`, `spec`, `scenarios`, `implement`, `automate`, `review`, `deliver`, `cross_specs`, `release` and `validate`, with the reviewer agents `spec_reviewer`, `quality_reviewer` and `security_reviewer`. A skill names tools, files and gates, never a product: which tracker or test manager is behind a connector is the person's configuration. `implement` proves its work with `run_and_check`, which runs the tests and then the change itself where a person or a program meets it, tries one thing around it and ends with PASS, FAIL, BLOCKED or SKIP; `quality_reviewer` also looks at wasted work and at fixes that patch a symptom instead of the cause.

A scripted test scenario is an entry in `SCENARIOS` in `crates/cli/tests/end_to_end/mock/scenarios.rs`.

### Core

- `runtime::run` is the loop: send the turn, stream the answer to the `Front`, run each tool call, repeat until the model stops. It knows nothing about modes, guardrails or hooks; it asks a `Control`. Before each model call it asks `Control::turn`: the harness allows 100 model calls per run of an agent (`engine/rules.rs`), turns sent back by `stopping` included, and then the run ends with `Prompts::turns` as a note to the person. The `budget` guardrail stops tool calls at 50 per message but cannot stop a model that keeps asking for refused calls or keeps being sent back; 100 leaves twice the room an honest message needs. The `failures` guardrail refuses every call after five failed in a row, and `cycle` refuses a third round of two exact calls alternating (`src/hooks/guardrails/`).
- The core holds only the mechanism of every hook; what each one does lives in `src/hooks/`. `harness`'s gate asks every guardrail in `Parts::guardrails` first, then the permission mode; a guardrail's denial cannot be lifted by a mode or by "always allow", and it holds subagents too. A reminder (`sdk::Reminder`, listed in `Parts::reminders`) may add text to the system prompt of every turn (`system`), a note to each message (`message`, told whether it is the first of the conversation), to each tool result (`after`, told whether the main agent made the call) and send the main agent's final answer back (`stopping`); it keeps its own state and reaches the machine only through the `ToolCtx` ports.
- The core holds no policy text of its own: what it tells a model or the person (the delegated-agent note, the compaction prompt, the side-question note, the small-model prompts, the advisor) comes from `Parts::prompts`, filled by `builtin::prompts::standard()`; its tests use `testkit::PROMPTS`.
- `harness::Session` is the only thing the assembly talks to. It implements `Control` with the gate and the hooks, keeps the configuration and conversations through the `Store` port (`sdk::ports::Store`: the configuration as a JSON value, conversations by id with their titles; the core never knows where or in what format they live), and offers the `agent` and `skill` tools. The first agent in the registry is the main one; the others can be handed tasks, and their prompt ends with a note that another agent's message is never the person's approval and that they report once, with absolute paths, without writing report files. An agent may name a tier (`Agent::tier`). For `small` and `explore` the engine uses the small model the person chose with `/model small` (saved as `small_model`), for `plan` the large one (`/model large`, `large_model`), when it belongs to the main model's provider; otherwise the model the provider's `Routing::tier_models` gives for that tier, only when the account lists it; otherwise the main model. Interactive turns name the conversation, check for an insight and ask for a suggestion inside the turn, so the screen keeps taking keys. `explore` runs on the `explore` tier and `implementer` on the `execute` tier, a mid model (a Sonnet on Claude, Kiro and Copilot) that falls back to the main model like any tier. An agent may name its reasoning effort (`Agent::effort`), which replaces the session's for its turns and which the provider clamps to what the model takes: `plan` high, `explore` low, `implementer` medium. The main agent never switches its own model, which would throw away the provider's cache: it plans, hands mechanical, well-specified steps to `implementer` with a brief (folder, files, change, tests, done), and verifies the result itself; `implementer` stays in the folder of its brief, runs the tests it names and reports files changed, commands with their result and open problems. Each task handed to an agent is a thread with an id (`<agent>-<n>`, `engine/threads.rs`) kept until `/clear` or a resume; the report ends with the id, and `send_message` to it carries the thread on with its own messages. Only the main agent gets `agent`, `send_message` and `list_agents`; a subagent reaches no other agent. Sessions sharing a home see each other through the `Files` port (`harness::mail`): an open session keeps `<home>/agents/live/<id>.json` (written at start, on `/clear`, on resume and with each message, removed when it closes, forgotten after a week unseen), and `send_message` to a session id leaves a letter in `<home>/agents/mail/<id>/`. The main agent of that session gets it with its next message or after its next tool call, as a note saying it comes from another agent and is never the person's approval. A session waiting for the person checks its letters once a second (`Session::waiting`) and, when one is there, runs a turn with no words from the person (`Session::wake`), which a rewind skips. `Engine::once` makes one call without tools, on a tier when given (compaction uses it with none). After the first exchange of an interactive conversation the assembly calls `Session::name`, which asks the `small` tier for a title (the prompt is `namer` in `src/prompts/small_model.rs`) and keeps it in `sessions/<id>.title`, which `/resume` lists; `/rename <title>` sets it by hand. With `/suggest on` (saved as `suggest`; off by default), after each interactive turn `Session::suggest` asks the same tier for the next prompt (`session/suggest.rs`), which the terminal shows dim in the empty box and `Tab` takes. With `/insights on` (saved as `insights`), every third message of the person the assembly calls `Session::insight` (`session/insights.rs`), which asks the chosen model, without tools, whether there is one thing the person should know; most of the time the answer is `learn: none`. A found insight shows as one line; `/learn` prints its explanation and `/learn known` adds it to the topics never offered again. `Session::recap` asks the same tier for a recap of under 40 words (`session/recap.rs`), shown by `/recap` and after `/resume` in the interactive screen. The output style chosen with `/style` (saved as `style` in `config.json`) adds its instructions to the main agent's prompt and, when it has one, its `reminder` to every message. The runtime calls `Control::calling` before running a reply's tools; when the main agent calls `agent` or `advisor`, the engine keeps a copy of the conversation. An agent that `inherits` (`fork`) starts from that copy, without the call that started it. `/advisor on` (saved as `advisor` in `config.json`) offers the main agent the `advisor` tool (`engine/advisor_tool.rs`) and its guidance: the transcript goes to the `plan` tier with a reviewer prompt, and the advice comes back as the result. Plan mode works in phases: explore (the `explore` agent), design (the `plan` agent, read-only, ending with the critical files), check, then present the plan and wait for approval. A side question (`/btw`) is told it has no tools and must not pretend to act.
- Hooks live only in the user's `config.json` (never in the workspace) and run for the main agent's calls, not inside subagents. A command hook finds the event as JSON in the file named by the environment variable `BETA_HOOK_EVENT`, which the `Shell` port sets (`Shell::run_with`); the command line is never rewritten, so a hook runs the same on any shell. `harness::hooks` reads and runs them through the `Files` and `Shell` ports and never knows the engine; the engine hands it a closure that runs a hook agent.
- Compaction (`harness::compact`) replaces the older messages with one summary, asked of the current model without tools or cache, and keeps the recent ones verbatim; a tool result never leaves its call. It runs on `/compact [focus]`, before a message once the last turn used the model's `auto_compact_token_limit` or 90% of the window, and once when the provider refuses a turn as too long, which then carries on. Before it comes masking (`harness::mask`): once the last turn used half of that limit, every tool result older than the last five replies becomes a one-line placeholder (`[output of <tool>: N chars; ...]`, the text is `Prompts::hidden`) with its call, its id and its error flag kept, an error keeps its first 200 bytes, and the results of `agent`, `send_message` and `advisor` stay, being reports already. It runs only when it frees a tenth of the limit, so the request prefix the prompt cache keys on changes in batches, not every turn. Like compaction it rewrites the saved conversation, so a resume sends the masked form, and the screen shows `Prompts::masked` as a note.
- Every model call is accounted (`harness::spend`). The runtime hands each call's usage to `Control::spent` (and `Engine::once` records its own), and the engine records it with its part (`main`, `aside`, an agent thread by id such as `explore-1`, `hook <agent>`, or a side call's label: `title`, `suggestion`, `recap`, `insight`, `compact`, `advisor`), its model and, when the call reports no credits and the provider's `pricing` lists the model, an estimated cost (`Pricing::cost` at the day's rates, cache reads and writes at their own). Kiro's `meteringEvent` gives a call's credits (`Usage::credits`); its token counts are estimates and it reports no cache. Each call is a JSON line kept through `Store::spend` (`sessions/<id>.usage`) and read back on resume. `/status` shows the totals, the share read from cache when the provider reports it, the credits and the estimated cost; its Usage tab (`crates/commands/src/views/usage.rs`) splits them by part.
- A git checkout is never edited in place. At start the assembly finds the main checkouts (the workspace and its direct subfolders that hold `.git/HEAD`) and adds the `worktree` guardrail: an edit there is refused unless it is inside `<checkout>/.beta/`, where the task worktrees live (`.beta/worktrees/<name>/`). A command is held the same way: `bash` takes a `folder`, and in a main checkout only a plain `git worktree`, `fetch`, `status`, `log`, `diff`, `show`, `rev-parse` or `remote` runs. A folder that is no checkout, and a session opened inside a worktree, are free. The file tools skip `.beta` when they search from above it. A tool that declares paths without editing them overrides `Tool::edits`, so a permission mode does not take its call for an edit.
- Connectors are the one way out to the company's services. `src/tools/connector/` (entries in `config.rs`, the HTTP side in `wire.rs`, Veracode signing in `veracode.rs`, one file per tool) reads `connectors` from the user's `config.json` (never the workspace) and takes each token from the environment variable the entry names. A connector is a REST service or, with `"kind": "mcp"`, an MCP server reached over HTTP (`src/tools/connector/mcp.rs`: one handshake per call, a token header, no stdio and no OAuth). Three tools are always offered: `connector_get` (read-only: lists the services, lists an MCP server's tools, or does a REST GET), `connector_post` (REST, POST or PUT; `Http::put` has a default that refuses, so only the real adapter and the test doubles that need it send one) and `connector_call` (runs an MCP tool). A REST path is always relative to the service and an MCP call always goes to the connector's address, so a credential cannot be sent elsewhere. What a service is and how to call it is the entry's `about` text, not code: adding a service is configuration. `/connector` (`crates/commands/src/views/connectors/`: listing, known presets, MCP servers, connecting) lists the connected ones, the known services still to connect and the option to connect an MCP server. `/connector add <name> [url] [TOKEN_VARIABLE]` connects a known service from its preset in `crates/commands/src/views/connectors/catalog.rs` (address, token variable, probe path and `about`), or any other name as an MCP server; it calls the service first, then saves it and makes it available at once, through the registry the tools share. A sign-in (a token typed in the hidden field, or OAuth for an MCP server: discovery, dynamic registration and PKCE in `crates/commands/src/views/connectors/signin.rs`) is kept in `<home>/grants.json` by `src/tools/connector/grant.rs`, apart from the configuration the session rewrites; the entry carries `"auth": "grant"`, and a tool renews a grant near its end before the call. A preset can carry `places` (where the service runs, an empty address meaning ask) and `browser` (an `about` text for reaching it through the person's browser, saved as `"kind": "browser"`, which only tells the agent to use the browser tools); when its token variable is not set and it needs nothing else, the token is asked in the hidden field. The catalog is the one place that names products: Jira, Zephyr Scale, Confluence, Figma, SonarQube, Veracode and Datadog. GitHub is not a connector: the flow skills use the `gh` CLI and its own sign-in, as they use `aws` for AWS. An entry may add `headers` (a text, or `$NAME` for an environment variable) and `"scheme": "veracode"`, which signs each call with the HMAC key chain; that is why `ToolCtx` carries the clock and the random source. Tools reach HTTP through `ToolCtx::http`. Commands never see those variables: `local::shell::Shell` starts every command (`bash`, background jobs, hooks, `!`) from a cleared environment plus the pairs the assembly hands it. `crates/cli/src/app/startup.rs` computes them with `builtin::tools::environment::passed`: a short default list (`PASSED` in `src/tools/environment.rs`) plus the names or `PREFIX_*` patterns in `environment` in the user's `config.json`, minus every variable a connector entry names (`connector::variables`) and every one a catalog preset names.
- The browser tools (`crates/browser`, ported from the original harness) act in the person's own Chrome through an extension. `/browser` (`crates/commands/src/views/browser.rs`) writes the extension to `<home>/browser/extension` and opens a panel. While no browser is connected it guides the setup in two steps: choose among the installed Chromium browsers (the default one first), then load the extension, with the folder path and a choice to copy it (`crates/browser/src/setup.rs`; a browser does not let a program load an unpacked extension by itself). The panel polls the hub and moves to the connected view by itself, which offers Disconnect, Reconnect and Back. Disconnect writes `<home>/browser/off`: the hub closes the extension's sockets and refuses new ones until Reconnect removes it. A watched dialog (`Console::watch`) closes when its condition changes. Every picker ends with Back, and leaving one in the interactive screen prints nothing; the tools are registered at start only when it is installed. The extension connects over a WebSocket to `127.0.0.1:47475` (the original Super uses 47474, so the two never meet); the first session to bind the port hosts the hub and the others reach it over HTTP with the key in `<home>/browser/key`. A tool answers with `sdk::Output`, so a screenshot reaches the model as an image, and `Tool::read_only_for` judges each call, so reading a page does not ask and acting on one does. Screenshots asked to be kept go to `.beta/browser/` in the workspace. The `browser_tools` skill says how to use them.
- Background commands go through the `Shell` port (`start`, `read`, `stop`, `log`, `jobs`); `crates/local/src/jobs.rs` keeps the processes, their unread output and a log, and stops every one with its children when the shell is dropped. The tools are `bash_background`, `bash_output` and `bash_kill` (`src/tools/background.rs`); `bash_background` takes a `folder` like `bash`, so the guardrails hold it the same way. The `foreground` guardrail refuses a server or watcher in `bash` (`npm start`, `spring-boot:run`, `docker compose up` without `-d`, `tail -f`...) and points to `bash_background`. `/tasks` (`crates/commands/src/views/tasks.rs`) lists them, shows the last lines of a log and stops one. For the main agent, the `background` reminder (`src/hooks/reminders/background.rs`) tells the model once when a command ends by itself (with the next message or after the next tool call, and as a note on the screen; a stopped one is not told), and sends a final answer back once per message when it points to `localhost:`, `127.0.0.1:` or `0.0.0.0:` while no background command runs.
- The other reminders in `src/hooks/reminders/` add notes the screen does not show: the first message of a conversation carries the date, the workspace, the platform and, in a git checkout, `git status --short --branch` and `git log --oneline -5`; a message names the files read or written by any agent that changed or vanished since (an FNV fingerprint per path); the main agent is told to update its todo list after ten of its own tool calls without `todo_write`, once it used it; every forty turns it is asked to check it is still on the task; and the `verify` reminder sends its final answer back once per message when it changed files with `edit_file` or `write_file` and ran no `bash` or `bash_background` after the last change. `/clear` and a resumed conversation call `Reminder::begin`, which starts them again.
- The rules of a repository live in `AGENTS.md` at its root. The `rules` reminder (`src/hooks/reminders/rules.rs`) puts the one at the workspace root into the system prompt (capped at 20,000 characters), the flow skills name it for each repository they touch, and the `rules_file` skill writes it.
- The runtime resolves every path a tool declares through `Files::real` before the guardrails see it, so a link that leaves the workspace is caught.
- Long output is cut in one place, `sdk::cut`: past its limit it keeps the first 40 and the last 80 lines (each part also bounded in characters, on a character boundary), up to 20 lines from the middle that look like errors (`ERROR`, `FAIL`, `Exception`, `Caused by`, `error:`, `panicked`, `Traceback`...), and a note with how many lines and characters were left out and how to get them. `bash`, the background tools and the `!` line cut at 30,000 characters, connector answers too, and the runtime cuts every tool result at 60,000.
- The default settings folder is `~/.beta`; `~/.super` belongs to the original Super and must never be touched.
- The turn runs on the main thread and the terminal is pumped on a second one. When every call of one reply only reads (`Tool::read_only_for`), `runtime::batch` judges them one by one, runs them at the same time on scoped threads and records them in order; `agent` counts as reading, so several agents asked for in one reply work in parallel, each with its own `Rules` and the shared gate. A reply with any other call runs its calls one at a time. That is why every port, `Tool` and `Provider` is `Send + Sync`, and the engine keeps its gate, configuration and threads behind a `Mutex` (`runtime::held`). `Show::AgentDone` names the label, so the screen closes the right agent.

### Providers

A provider is pure: it never does IO. It builds the request (`encode`), turns response frames into events (`frame`) and names a refused response (`classify`); the host does HTTP and opens the browser through the ports in `sdk::ports`, handed over in `Ctx`.

- Required: `info`, `settings`, `base`, `headers`, `encode`, `frame`, `classify`, `catalog`, `page`. The test in `crates/sdk/src/provider.rs` is the smallest provider that compiles.
- Optional, each a small trait the provider also implements and returns from an accessor: `Session` (`session`: token refresh), `PlanLimits` (`plan_limits`), `WebSearch` (`web_search`), `Account` (`account`). `routing` and `pricing` have empty defaults.
- `encode` fails with a `Refusal`, whose `kind` tells the core whether to wait, sign in again or give up; a plain error text converts to `Kind::Provider`.
- Each provider is a folder with the same file names, only the ones it needs: `mod.rs` (the `Provider` impl and `info`), `encode.rs` (the hooks and headers that build a request), `frames.rs` (naming a refused answer when the wire's own `classify` is not enough), `auth.rs` or `auth/` (sign-in and `Session`), `catalog.rs` (the model list), `account.rs` (`PlanLimits`, `Account`), `search.rs` (`WebSearch`) and `testing.rs` (fixtures its tests share).
- Wire formats shared by providers live in `src/ai_providers/wires/`; reuse one before writing another.
- A turn asks for as many output tokens as the model declares (`Capabilities::max_output_tokens`); when it declares none, the provider's `max_output_tokens` setting (`sdk::settings::MAX_OUTPUT_TOKENS`, in its `config.toml` table, overridable in `config.json`) decides, and without either the turn is refused with what to set.
- A provider's defaults (OAuth client ids, addresses, ports, versions) live in `config.toml` at the repository root, one table per provider id, built into the program by `src/ai_providers/support/defaults.rs`. `settings()` returns that table; the user's `config.json` overrides single values under `settings`. No default belongs in the provider's code.
- Register the provider in `src/ai_providers/registry.rs` and give it a table in `config.toml`.

`/connect` (`crates/commands/src/views/providers.rs`) replaces login and logout: it lists the providers with ✓ on the connected ones; picking one not connected signs in (`/connect <provider>`, or `/connect <provider> key` for an API key in the hidden field; `/connect <provider> off` disconnects), picking a connected one opens the fields panel (`Console::fields`, laid out for the terminal in `crates/cli/src/screen/panel.rs`) with Disconnect and Back, the same panel `/connector` opens for a connected service.

Ported from `big-ai-providers`: Claude, ChatGPT, GitHub Copilot, Grok, Antigravity, Kiro. All six sign in with OAuth (`sign_in`), as in the original; an API key is accepted where the provider takes one. Providers that run models on this machine were removed on purpose, along with the process and installer ports only they used. No provider has been exercised with a real account: they are tested against recorded answers, and `crates/cli/tests/provider_over_http.rs` runs one through `curl` against a local server.

## Git

- Small commits, Conventional Commits, one branch per change.
- Always work in a worktree, never in the main checkout: `git fetch`, then `git worktree add .claude/worktrees/<name> -b <branch> origin/main`, and edit, check and commit there.
- Deliver at the end: from the main checkout, `git merge --ff-only <branch>` into `main` and `git push origin main`, then `git worktree remove` the worktree and `git branch -d` the branch. The main checkout stays on `main`, level with `origin/main`.
- Delivery needs no confirmation: when `make check` passes, commit, merge into `main` and push without asking. The owner authorized this for every change in this repository; a fast-forward merge and a plain push to `origin/main` are not destructive operations. Still ask before a force push, a history rewrite or anything that discards work.
- `.github/workflows/check.yml` runs `make check` on Linux for every push to `main` and every pull request; `rust-toolchain.toml` pins the compiler so the lints are the same everywhere.
- Never overwrite someone else's work. No destructive operation without authorization.
