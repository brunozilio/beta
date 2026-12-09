# Super UI

A small agent harness for a workshop, in Rust. Minimum features, nothing coupled to one front end or one machine.

Today the repository holds the terminal screen (`crates/ui`) driven by a mock session (`src/`), the provider contract (`crates/sdk`) and eight AI providers (`crates/llm`). Nothing calls the providers yet: the core crates and the adapter that does real HTTP are planned.

## Commands

- `make check` runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`. All three must pass before a change is done.
- `make hooks` turns on the git hooks: `pre-commit` runs `make check`, `commit-msg` requires Conventional Commits.
- `make run` opens the screen.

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
| No external crates | `tests/architecture.rs` |
| A crate depends only on what its layer allows | `tests/architecture.rs` (`LAYERS`) |
| The core never uses `std::fs`, `std::process`, `std::net`, `std::env`, stdin, stdout or stderr | `tests/architecture.rs` (`CORE`) |
| `unsafe` only in `crates/ui/src/tty.rs` | `tests/architecture.rs` |
| No `#[allow]` or `#[expect]`: fix the code | `tests/architecture.rs` |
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
| Leaves | `json`, `encoding`, `sys` | nothing |
| Contracts | `sdk` | `json` |
| Core | `runtime`, `guardrails`, `harness` (planned) | `sdk`, `json`, and `harness` on the other two |
| Adapters | `ui`, `llm`, `local` (`local` planned) | `sdk` and leaves |
| Assembly | `src/` | everything |

Adding a crate means adding it to `LAYERS` in `tests/architecture.rs` first.

Extension points, each one file implementing one trait plus one line in the registry:

| To add | Implement | In |
|---|---|---|
| Tool | `sdk::Tool` | `src/tools/` |
| Agent | `sdk::Agent` | `src/agents/` |
| Skill | `sdk::Skill` | `src/skills/` |
| Permission mode | `sdk::Mode` | `src/modes/` |
| AI provider | `sdk::Provider` | `crates/llm/src/` |

Only `sdk::Provider` exists so far; the other four contracts are planned.

### Providers

A provider is pure: it never does IO. It builds the request (`encode`), turns response frames into events (`frame`) and names a refused response (`classify`); the host does HTTP, opens the browser and starts processes through the ports in `sdk::ports`, handed over in `Ctx`.

- Required: `info`, `settings`, `base`, `headers`, `encode`, `frame`, `classify`, `catalog`, `page`. The test in `crates/sdk/src/provider.rs` is the smallest provider that compiles.
- Optional, each a small trait the provider also implements and returns from an accessor: `Session` (`session`: token refresh), `PlanLimits` (`plan_limits`), `WebSearch` (`web_search`), `LocalModels` (`local_models`: models on this machine), `Account` (`account`). `routing` and `pricing` have empty defaults.
- `encode` fails with a `Refusal`, whose `kind` tells the core whether to wait, sign in again or give up; a plain error text converts to `Kind::Provider`.
- Wire formats shared by providers live in `crates/llm/src/wires/`; reuse one before writing another.
- Register the provider in `crates/llm/src/registry.rs`.

Ported from `big-ai-providers`: Claude, ChatGPT, GitHub Copilot, Grok, Antigravity, Kiro, llama.cpp, MLX. Antigravity cannot sign in until the host supplies its `client_secret` setting. The `mock` session in `src/` stays for tests and demos until the core exists.

## Git

- Small commits, Conventional Commits, one branch per change, merged through a pull request with review.
- Never overwrite someone else's work. No destructive operation without authorization.
