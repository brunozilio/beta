# Server channel

A small agent harness for a workshop, in Rust. Minimum features, nothing coupled to one front end or one machine.

This folder, `cli/`, is the server channel: the program `<name>`, which runs on a server and is used in the browser, built on the core that lives beside it in the same repository and the same cargo workspace.
The core holds the mechanism and none of the implementations:
the contracts (`sdk`), the loop and the session (`runtime`, `harness`), telemetry (`telemetry`), the envelope that carries a provider across a process (`wire`), the small crates they share (`json`, `sys`, `testkit`), the rule helpers (`rules`), the machine adapters of its engine program (`machine`) and the durable workflow engine (the module `workflow` of each crate, its run protocol served by `serve::workflow`).
Everything else is here: the adapters (`crates/local`, `browser`, `remote`, `plugin`), the development workflow compiled into the program (`native/development-workflow/`), the `agency` (`native/agency/`), the bundled language servers (`vendor/lsp/`), the interface texts (`crates/words`) and, in `src/` (the package `builtin`, whose `Cargo.toml` is `cli/Cargo.toml`), the domain:
every implementation of the `sdk` (AI providers, agents, skills, hooks, modes, styles, tools).
The slash commands and the views they open are `crates/commands`, which speaks only to the `Console` port;
the front that speaks JSON lines, the daemon and the program `<name>` are `crates/cli`.
A `mock` provider (`crates/cli/tests/end_to_end/mock/`) exists only in the tests:
it plays scripted answers through the real loop, so the assembly is tested without an account.
The program itself offers only real providers.

The program opens no session of its own: `cli::app::dispatch` takes one of its verbs (`mail`, `workflow`, `plugins`, `access`, `cloud`, `update`, `web`, `server`, `daemon`, `sign-in`), `-p`, or one of the runs the board starts (`accounts`, `title`, `probe` and the like).
With no word, or with `--help`, `-h` or `help`, it prints what it does; `--version` or `-V` prints the version; any other word is refused with that help.

Every core crate is listed once, in `[workspace.dependencies]` of the repository's root `Cargo.toml`, as a path, and each crate here takes it with `{ workspace = true }`;
that root `Cargo.toml` is the one workspace of the repository (`members` hold the core, `engine/*`, `cli`, `cli/crates/*` and `cli/native/*`, so `cargo test`, `clippy` and `fmt` cover them all), with one version for everything.
A change to the core and the change here that it needs are one change, delivered together.
In this file a path that starts with `crates/`, `src/`, `native/`, `tests/` or `vendor/` is relative to `cli/`, unless it names one of the core's crates above, which live in the repository's `core/crates/` and `engine/`;
`make` targets, `scripts/`, `.github/`, `.githooks/`, `.claude/`, `brand.toml` and `.cargo/config.toml` are at the repository's root.
A plugin in a repository of its own takes the crates of `cli/` (`plugin`, `builtin`, `commands`...) and of the core from this repository by git, `{ git = "https://github.com/brunozilio/beta" }` with no tag.

## Commands

- `make check` (at the repository's root) runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` over the whole workspace, the core included, then the board's and the SDK's checks.
  All of them must pass before a change is done.
- The git hooks are turned on with `git config core.hooksPath .githooks` (a Claude Code session does it when it starts):
  `pre-commit` runs `make check`, `commit-msg` requires Conventional Commits, `pre-push` refuses any push to `main`, which takes changes only through a pull request.
- `make deliver`, in a worktree, bumps the version, opens a pull request, merges it, then tags and cleans up (see Git).
- `.claude/settings.json` wires the Claude Code hooks in `.claude/hooks/`:
  `start.sh` turns on the git hooks when a session starts, `guard.sh` refuses an edit to the main checkout, `format.sh` runs `rustfmt` on a Rust file after each edit and notes the session in `sessions`, in the git folder of the worktree it edited, and `check.sh` runs `make check` before a turn ends in every worktree with uncommitted changes that the session edited or is working in, never in one only another session changed, skipping one whose files are the same as when it last passed (the hash of its files is kept in `checked`, in the git folder of the worktree).
- `make compile` installs the engine program as `<name>-engine`, beside the program, builds the program in release with the `bundled` feature (the language servers of `vendor/lsp/` embedded) and installs or replaces the binary, built by cargo as `program`, at `~/.local/bin/<name>` (`BINDIR` overrides the folder), copying to a temporary name and renaming so a running one is not overwritten in place.
  The board and the SDK come last (the root `CLAUDE.md`). The static Linux build is made by `release.yml`, linked by the `rust-lld` shipped with Rust (musl's own crt and libc, no cross toolchain);
  the embedded servers are the Linux archives of `vendor/lsp/` (ty is a musl build, TypeScript a static Go binary, jdtls a Java archive), so the binary needs nothing at run time but `curl`, which `local` uses for HTTP.
- `<NAME>_HOME` chooses where settings, sign-ins and conversations live (default `~/.<name>`).
- `<NAME>_LOG_LEVEL` (`off` by default, `error`, `info` or `debug`) logs every HTTP exchange the program makes, plugins' included, to `~/.<name>/logs/<name>.log` (mode 0600, moved to `<name>.log.1` past 10 MB; the core's `machine::log`, which `local` re-exports as `local::log`, started by `cli::app::run`, refusing any other value):
  `error` the refused and failed ones with what came back, `info` one line per exchange (method, address, status, time), `debug` also the headers and the first 4 KB of each answer.
  Values of credential headers, cookies, secret query and form fields and secret JSON keys are written `[hidden]`;
  a `debug` log still holds what the model answered, so delete it when done.
- `.github/workflows/release.yml` (the repository's) builds, for a tag, this program for Linux musl `x86_64` alone and attaches its `.tar.gz`, with `cli/README.md`, to the GitHub release;
  it runs no check. The browser tests that run the extension as installed against the hub (`crates/browser/src/host/serve/tests/extension.rs`) need Node 22 and are skipped without it.

## Brand

The program's name comes from one line in `brand.toml` at the root, `name = "<name>"`, and nowhere else:
each company builds its own by changing that line. A second line, `coauthor = "<Name> <<name>@agent.invalid>"`, is who the agent signs its commits as (`coauthor()`, `email()` the part between `<` and `>`, `trailer()` the `Co-authored-by:` line);
the build refuses one that is not a name, a space and an email between `<` and `>`, 120 characters at most, without quotes, backslashes, `$` or backticks, since the git hook writes it inside single quotes.
The core's `sys::brand` reads it at compile time from the file the variable `BRAND_TOML` names (`include_str!(env!("BRAND_TOML"))` and a `const fn`), which `.cargo/config.toml` sets for this workspace (`[env] BRAND_TOML = { value = "brand.toml", relative = true, force = true }`);
since `sys` is compiled inside the workspace that builds it, the core crates this repository takes by git tag carry this repository's brand, not the core's.
It refuses to compile a name that is not a lowercase letter followed by lowercase letters, digits or hyphens, 32 at most.
Everything else comes from it: `name()` (the program, the binary `make compile` installs, the MCP and OAuth client name, the telemetry service and scope, temporary files), `toolbox::brand::title()` (the browser extension), `home()` (`~/.<name>`: the person's settings, sign-ins and conversations) and `variable(suffix)` (`<NAME>_HOME`, `_HOOK_EVENT`, `_PERSON`, `_TASK`, `_WITHIN`, `_LOG_LEVEL`, hyphens as underscores).
Each repository's own folder is not branded: `toolbox::brand::folder()` is `.agents` (`FOLDER`), the folder the open Agent Skills format shares between tools, holding settings, hooks, skills, agents, worktrees, memory, pasted images and screenshots.
A text written for a model, such as a skill or an agent, says `{folder}` and `{name}`, filled once with `toolbox::brand::filled`;
a test does the same with `toolbox::brand::fill`, so the whole suite passes under any name.
In this file and the README, `<name>` stands for the name in `brand.toml`, `~/.<name>` for its home folder and `<NAME>_*` for its variables.

## Principles

- SOLID, DRY, KISS, YAGNI, Separation of Concerns, Clean Architecture. No overengineering.
- Never couple. The front end is a web page and may be another program, the filesystem may be cloud or SFTP, commands may run in a VM, a sandbox or over SSH. The core speaks only to ports.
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
| Files up to 300 lines, one responsibility each; `tests.rs`, `*_tests.rs`, `testing.rs` and `testkit` are exempt | `tests/architecture.rs` |
| Tests in their own file: `foo.rs` declares `#[cfg(test)] mod tests;` and the tests live in `foo/tests.rs`, never inline | `tests/architecture.rs` |
| No external crates except the listed ones: every dependency is a path in this workspace, the core's crates taken with `{ workspace = true }` from the root `Cargo.toml`, whose `[workspace.dependencies]` are paths too, and the repository's one `Cargo.lock` has no other source; the one exception is `rustix`, which only `crates/local` names, pinned with `=`, for the folder handles std lacks (`openat`, `mkdirat`, `renameat`, through its safe API alone), with what it pulls in: `EXTERNAL` lists those seven registry packages, each at one exact version, and any other package or version fails | `tests/architecture.rs` |
| A crate depends only on what its layer allows | `tests/architecture.rs` (`LAYERS`) |
| The domain (`src/prompts`, `store`, `watches`, `workflows`, `hooks`, `tools`, `agents`, `skills`, `modes`) and `native/` never use `std::fs`, `std::process`, `std::net`, `std::env`, stdin, stdout or stderr | `tests/architecture.rs` (`DOMAIN_RULES`) |
| No `unsafe` anywhere in `cli/` | `tests/architecture.rs` |
| No `#[allow]` or `#[expect]`: fix the code | `tests/architecture.rs` |
| No comments in code, the providers' `config.toml`, manifests, `.cargo/config.toml`, scripts or workflows | `tests/architecture.rs` |
| A plugin's package, program and folder share its name, it uses only the crates and nothing uses it | `tests/architecture.rs` |
| Every interface text, those of the board's page (`t`, `many` and `around` in `crates/board/page`) included, has a line in every language, every sentence the board says has one in `core_board`, and every `core_*` line is a literal the sources still write | `tests/words.rs` |
| The version `make deliver` computes follows Conventional Commits | `core/crates/rules/tests/versioning.rs` at the root |
| Conventional Commits | `.githooks/commit-msg` |
| No vendor or model in a commit message: no `Co-authored-by` naming one, no session trailer | `.githooks/commit-msg` |
| `main` changes only through a pull request with `check` and `version` passing | the `main only through pull requests` ruleset on GitHub, `.githooks/pre-push` |

The two rule files read the code with the core's `rules` crate (a dev-dependency: `files`, `manifests`, `comments`, `machine`, `placement`), the same helpers the core's own rules use;
`tests/words.rs` also reads the core's sources through `rules::root()`, the repository's root, for the `core_*` catalogs, and `tests/architecture.rs` reads the root `Cargo.toml` and `Cargo.lock` through it.
The core keeps its own crates to its own rules (no machine access in its mechanism, no `unsafe` at all) in `core/crates/rules/tests/architecture.rs` at the root, which also holds the version rules (`versioning.rs`) for the whole repository.

Not enforced by a tool, still required:

- English only: identifiers, strings, tests, commit messages. A text the person reads on screen (in `commands`, `cli`, `web` and `src/modes`) is written in English inside `words::tr!` and gets a line in every language of `crates/words/src/` (enforced by `tests/words.rs`);
  a text the core or the domain writes stays English and is translated where the screen shows it, with `words::translate`.
- A screen carries no explanatory prose: no paragraph, subtitle or note that says what a button does, what happens next or why.
  The title and the buttons say it; only an error, a state or a fact the person needs to choose gets text.
  This holds for the setup of a tool (a field is named, and where to get its value is in `README.md`), a slash command's description, a placeholder, a tooltip, an empty state, the note under a table and the message after a change.
  `tests/words.rs` refuses a text of the board's page over 8 words or with two sentences (what a destructive act loses is listed there), and a command's description or a label of the native `catalog.json` over 6.
- Errors are `Result<T, String>` with text that says what to do next.
- A trait only when it is a port or an extension point.
- Tests live beside the code, in `foo/tests.rs` for `foo.rs` (`mod.rs`, `lib.rs` and `main.rs` take `tests.rs` in their own folder), declared as `#[cfg(test)] mod tests;`;
  a test name is a sentence about behaviour.
- No dead code.
- A text written for a model (a skill, an agent, a prompt, a reminder, a style) names no author, person, company, model or product:
  no credits, no "adapted from", no vendor or model names. What was learned from elsewhere is written in our own words and owned here.
  Enforced for skills and agents by `prompts_name_no_author_or_brand` in `src/skills/mod.rs`.

## Architecture

Dependencies point inward: adapters and the core depend on the contracts, never on each other.

| Layer | Crates | May depend on |
|---|---|---|
| Core (the repository's `core/crates/` and `engine/`) | `json`, `sys`, `sdk`, `runtime`, `harness`, `telemetry`, `wire`, `machine`, `testkit`, `rules`, `serve` | the core's own layers |
| Leaves | `encoding`, `regex`, `signing`, `words`, `httpd`, `ws`, `toml`, `toolbox` | nothing; `ws` on `encoding`, `toml` on `json`, `toolbox` on `json` and `sys` |
| Workers | `worker` | `encoding`, `json`, `local`, `sdk`, `sys`, `toolbox` |
| Adapters | `local`, `browser`, `remote`, `plugin` | `sdk`, `sys`, `json` and leaves (`browser` also `toolbox`): `local` also on `machine`, `toolbox` and `words`, `plugin` also on `signing`, `toml`, `wire` and `testkit`, `remote` on `access` and `telemetry` (its audit records are the core's log records) |
| Domain | `src/` (`builtin`) | `sdk`, `json`, `sys`, `encoding`, `regex`, `signing`, `toml`, `toolbox`, `words`; `rules` and `testkit` only in its tests |
| Commands | `commands` | `builtin`, `harness`, `sdk`, `json`, `sys`, `encoding`, `toolbox`, `words`; never an adapter |
| Native | `development-workflow` (`native/development-workflow/`) | `builtin`, `plugin`, `signing`, `encoding`, `toolbox`, `json`, `sdk`; `commands`, `local`, `testkit` and `words` only in its tests |
| Web | `web` | `access`, `httpd`, `json`, `encoding`, `scim`, `sys`, `words` |
| Board | `board` | `access`, `encoding`, `json`, `sdk`, `sys`, `telemetry` (reading the audit's log records), `toolbox`, `words`; `testkit` only in its tests |
| Front and program | `cli` | everything, `builtin`, `commands`, `development-workflow`, `runtime` and `telemetry` included |

Adding a crate means adding it to `LAYERS` in `tests/architecture.rs` first.

The core's engine program (`<name>-engine`), its protocols and the TypeScript SDK serve channels written apart;
this channel links the core crates directly and does not use the program.
The plugin protocol here is built on the core's `wire` (`core/crates/wire/PROTOCOL.md` at the repository's root: the envelope and how a provider is called across it).

### Where each rule is

Each part of the server has its rules in one file of `cli/docs/`. Before you change a part, read its file whole, and the file of any other part the change reaches; a change to how it works changes that file in the same commit. This file holds only what is true of every part.

| File | What it holds |
|---|---|
| `docs/plugins.md` | `crates/plugin` and what a plugin brings |
| `docs/session.md` | The loop, the session, compaction, what a call costs, `/metrics`, telemetry, cut output |
| `docs/hooks.md` | `src/hooks/`, `src/veil/`, skills that allow tools, modes, reminders, guardrails, what never reaches the model |
| `docs/worktrees.md` | Any code that opens, moves or removes a git checkout or worktree |
| `docs/connectors.md` | `src/tools/connector/` and the services a company connects |
| `docs/browser.md` | `crates/browser`, the station, opening a page |
| `docs/server.md` | `crates/remote`, `web`, `access`, `saml`, `scim`, `cli/src/cloud`, `updating`: the daemon, who enters, connected apps, keys, containers, the audit, updates |
| `docs/board.md` | `crates/board`: the server side of the board and its program per card |
| `docs/tasks.md` | `crates/board`: stages, pieces, languages, workers, accounts, issues, images, GitHub, commit authors |
| `docs/prototypes.md` | `crates/cli/src/prototype*`, `local/src/capture.rs`, `board/src/drawing/prototyped.rs` and `grafting.rs`: a screen shown on the real front end while planning, and the build that begins from it |
| `docs/page.md` | `crates/board/page/`: the sidebar, the phone, the Dashboard, Settings |
| `docs/review.md` | `crates/board/src/opinion*`, `risk.rs`, `autonomy*`: the review a model does and what it lets through |
| `docs/supervising.md` | `crates/board/src/supervising*` |
| `docs/watches.md` | `src/watches/`, `crates/cli/src/flows` |
| `docs/tools.md` | `src/tools/`, `crates/toolbox`, `vendor/lsp/`: background commands, LSP, code mode, repository rules and memory |
| `docs/program.md` | `crates/cli`: `-p`, `sign-in`, the settings files, the engine program |

### Providers

A provider is pure: it never does IO. It builds the request (`encode`), turns response frames into events (`frame`) and names a refused response (`classify`);
the host does HTTP and opens the browser through the ports in `sdk::ports`, handed over in `Ctx`.

- Required: `info`, `settings`, `base`, `headers`, `encode`, `frame`, `classify`, `catalog`, `page`. The test of the core's `sdk::provider` is the smallest provider that compiles.
- Optional, each a small trait the provider also implements and returns from an accessor:
  `Session` (`session`: token refresh), `PlanLimits` (`plan_limits`, its windows named in the language `words::code()` gives), `WebSearch` (`web_search`).
  `pricing` has an empty default. A provider's sign-in and its tier models are not the core's:
  a plugin offers them beside the provider (`sign_ins`, `tiers`).
- `encode` fails with a `Refusal`, whose `kind` tells the core whether to wait, sign in again or give up; a plain error text converts to `Kind::Provider`.
- Each provider is a folder with the same file names, only the ones it needs:
  `mod.rs` (the `Provider` impl and `info`), `encode.rs` (the hooks and headers that build a request), `frames.rs` (naming a refused answer when the wire's own `classify` is not enough), `auth.rs` or `auth/` (sign-in and `Session`), `catalog.rs` (the model list), `account.rs` (`PlanLimits` and the account a sign-in names), `search.rs` (`WebSearch`) and `testing.rs` (fixtures its tests share).
- Wire formats shared by providers live in `core/crates/providers/src/wires/`; reuse one before writing another.
- A turn asks for as many output tokens as the model declares (`Capabilities::max_output_tokens`);
  when it declares none, the provider's `max_output_tokens` setting (`sdk::settings::MAX_OUTPUT_TOKENS`, in its `config.toml` table, overridable in `config.json`) decides, and without either the turn is refused with what to set.
- A provider's defaults (OAuth client ids, addresses, ports, versions) live in `config.toml` in its own folder of `core/crates/providers/src/`, one table named by the provider id, read with `defaults::all` and `defaults::among` (`core/crates/providers/src/support/defaults.rs`), so a build without the plugin carries none of its values.
  `settings()` returns that table; the user's `config.json` overrides single values under `settings`.
  No default belongs in the provider's code.
- A provider may name environment variables that lend it a sign-in, in its `config.toml`:
  `key_variable` (`builtin::signin::KEY_VARIABLE`) an API key, as the plugins' `COMPATIBLE_API_KEY`, `ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `XAI_API_KEY` and `GEMINI_API_KEY`;
  `token_variable` (`TOKEN_VARIABLE`) a sign-in's access token, as Claude's `CLAUDE_CODE_OAUTH_TOKEN`, the long-lived token of `claude setup-token`, and Copilot's `COPILOT_GITHUB_TOKEN`;
  and `address_variable` (`ADDRESS_VARIABLE`) where the API is, as `COMPATIBLE_BASE_URL`.
  When the session opens (`builtin::signin::Signins::instance`, `src/signin/lent.rs`, through the `Environment` port), a non-empty key or token becomes a `Config` whose `api_key` holds the key and whose `auth` holds only the access token, with the address as `base_url`, so the provider sends it exactly as a stored sign-in (a provider that takes a key prefers it when both are set).
  It is held apart in `Saved` (`lend`, `lent`): a stored sign-in for the same provider wins (it renews itself; the lent token has no refresh token and never renews), `Saved::keep` updates a lent one in memory instead of storing it, `disconnect` drops it for the session, and it never reaches `config.json`, the vault or the logs.
  The provider counts as connected without `check`, and a model of an unconnected provider is refused naming the variable.
  `cli::app::workspace::lent` adds every provider's key and token variables (their defaults and any override in `settings`) to what commands never receive, even when `environment` lists it, so a print run in an empty `<NAME>_HOME` needs only the variable and `--model claude:<id>`.
- Every provider is built in: the program has the seven of `core/crates/providers` and needs no plugin to talk to a model. A plugin may still bring another one.
- `cli::app::plugins::added` joins them (`native::provided`) to the list it is given, empty in every command, and then the ones the installed plugins bring.
- `compatible` is any OpenAI-compatible API by key: `chat/completions` on the `chat` wire and `/models` for the catalog, at the address saved with the connection (`Config::base_url`), else the `api` setting.
  A provider whose access is `Key` and whose settings carry `addresses` (`Label address, Label address`, in its `config.toml`, overridable in `config.json`) is connected by `/provider <provider>` through a form (`crates/commands/src/views/addressed.rs`):
  Address, a text field with those addresses as suggestions (`Step::fills`), and Key, hidden;
  a step whose value is already known is left out (`/provider compatible <address>`, the key from `COMPATIBLE_API_KEY`), and a run that is not interactive must be given both that way.
  `commands::signing::connect` with an `address` field lists the models at that address (`Session::relist`) and puts back the sign-in it replaced when that fails.
  Another provider whose access is `Key` asks only for the key in the hidden field when picked without one.

`/provider` (`crates/commands/src/views/providers.rs`) replaces login and logout:
it lists the providers with ✓ on the connected ones; picking one not connected signs in (`/provider <provider>`, or `/provider <provider> key` for an API key in the hidden field; `/provider <provider> off` disconnects), picking a connected one opens the fields panel (`Console::fields`) with Disconnect and Back, the same panel `/tools` opens for a connected service.

The Kiro provider takes the `cachePoint` of the CodeWhisperer streaming API model (published in the open-source Amazon Q Developer CLI):
a cached turn marks the end of the tools and the current message with the type in the `cache_point` setting (`default`; empty turns the marks off).

Claude, ChatGPT, GitHub Copilot, Grok, Antigravity and Kiro sign in with OAuth (each provider's own sign-in, `Built`); an API key is accepted where the provider takes one.
`compatible` connects only by key.
No provider has been exercised with a real account:
they are tested against recorded answers, and `crates/cli/tests/provider_over_http.rs` runs `gateway`, a keyed Chat Completions double shared with the end-to-end tests (`crates/cli/tests/doubles/gateway.rs`), through `curl` against a local server.

## Git

Git, worktrees, delivery, versions and CI are the repository's, described once in the root `CLAUDE.md` (Git):
`make deliver` from a worktree of the repository delivers a change here, in the core or in both together, under one version and one tag.
