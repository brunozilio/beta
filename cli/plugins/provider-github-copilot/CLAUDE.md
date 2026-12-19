# provider-github-copilot

The GitHub Copilot AI provider (id `copilot`) for the terminal channel, as a plugin: the program `provider-github-copilot`, which `<name>` runs from `~/.<name>/plugins/provider-github-copilot/` and speaks to in JSON lines over its standard input and output (the plugin protocol, `crates/plugin/PROTOCOL.md` in https://github.com/brunozilio/beta-cli). The provider signs in with GitHub's device flow (the public OAuth client id of GitHub's own Copilot CLI, in `config.toml`), or takes a token lent by the `COPILOT_GITHUB_TOKEN` variable (`token_variable`: a sign-in token or a fine-grained token with the Copilot Requests permission; classic `ghp_` tokens are refused), finds the account's API from the Copilot user, lists the models the account's picker offers and reads the plan's premium, chat and completion quotas.

It builds on two repositories, taken by git tag, the same tag for every crate of one repository:

- the core, https://github.com/brunozilio/beta (`sdk`, `json`; `testkit` and `rules` in the tests), whose `CLAUDE.md` holds the provider contract;
- the terminal channel, https://github.com/brunozilio/beta-cli (`plugin`, the guest side of the plugin protocol, and `builtin`, its public provider toolkit: the wire formats, `support` for OAuth, device code, plan limits and defaults, `jv` with `obj!`, the price helpers and the OpenAI table; `commands` and `local` in the tests).

Every tag lives once, in `[workspace.dependencies]` of `Cargo.toml`. To move onto a newer channel or core, bump the tag of every crate of that repository together (the channel's own `Cargo.toml` names the core tag it needs; take the same), run `cargo update`, fix what broke and deliver it like any other change.

## Layout

- `src/main.rs` only calls `plugin::guest::run(Ok(provider_github_copilot::offer()))`.
- `src/lib.rs` builds the `Offer`: the provider, its sign-in (`sign_ins`), the model of each tier (`tiers`) and the translations of the texts it writes (`words/<language>.tsv`, one `english<TAB>translation` per line).
- `src/copilot/`: the provider, with the file names every provider of the CLI uses: `mod.rs` (the `Provider` impl, `info`, `TIERS`, `sign_in`, the pricing), `encode.rs` (the headers Copilot's CLI sends and the request shape of each wire: a `claude-*` model goes to `/v1/messages`, a `gpt-5*`, `gpt-6*` or codex model to `/responses`, any other to `/chat/completions`), `frames.rs` (naming a refused answer), `auth.rs` (the device flow and the account's API), `catalog.rs` (the model list), `account.rs` (`PlanLimits`), `testing.rs` (fixtures its tests share) and `config.toml` (its defaults: the client id, addresses, versions, `token_variable`). No default belongs in the code; the person's `config.json` overrides single values under `settings`.
- `src/prices/`: the price tables this provider adds to the toolkit's (`anthropic`, `vertex`), for the estimated cost of a call.
- `src/defaults.rs` reads `config.toml` with the toolkit's `defaults::all` and `defaults::among`.
- `tests/over_stdio.rs` starts the built program the way `<name>` starts a plugin and checks it describes and encodes exactly as the provider does in process; `tests/architecture.rs` holds the rules below; `tests/versioning.rs` the version `make deliver` computes.

A provider is pure: it never does IO. It builds the request (`encode`), turns response frames into events (`frame`) and names a refused response (`classify`); `<name>` does HTTP and opens the browser through the ports it lends in `Ctx` for each call.

## Commands

- `make check` runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`. All of them must pass before a change is done.
- `make compile` builds in release and installs `plugin.toml` and the program into `~/.<name>/plugins/provider-github-copilot/` (`PLUGINS` overrides the parent folder; the name comes from `brand.toml`), each copied through a temporary name so a running one is not overwritten in place. The installed `plugin.toml` takes its `version` from `Cargo.toml`. It takes effect at the next start of `<name>`.
- `make dist-<platform>` (`linux-x64`, `linux-arm64`, `darwin-x64`, `darwin-arm64`; `make dist` all four) builds the program in release for that platform (the Linux ones static on musl, linked by the `rust-lld` shipped with Rust, no cross toolchain) and packs `dist/<plugin>-<platform>.tar.gz` (gitignored): `plugin.toml` with the package's version and the program, mode 755, at the archive's root. `.github/workflows/release.yml` runs on every tag `v*.*.*` (or by hand with an existing tag): it checks the tag is `v` + the package's version, runs `check`, builds the four archives, writes `checksums.txt` (`sha256sum`) and uploads all five to the tag's GitHub release, which the terminal channel's `plugins install` downloads.
- `make hooks` turns on the git hooks: `pre-commit` runs `make check`, `commit-msg` requires Conventional Commits and refuses a vendor or a session trailer, `pre-push` refuses any push to `main`.
- `make deliver`, in a worktree, bumps the version, opens a pull request that merges itself once the required checks pass, then tags and cleans up (see Git).

## Brand

`brand.toml` holds the name, `name = "<name>"`, and the coauthor line, as in the terminal channel; `.cargo/config.toml` hands it to the core's `sys::brand` at compile time (`BRAND_TOML`), so the crates taken by git carry this repository's brand. A company that renames the channel renames it here too, and `make compile` installs into `~/.<name>/plugins/`.

## Code rules

Enforced by the tools:

| Rule | Where |
|---|---|
| Formatting | `rustfmt.toml` |
| No `unwrap`, `expect`, `panic!`, `todo!`, `dbg!`, `println!`, `eprintln!`, `process::exit` outside tests; no `unsafe` | `[workspace.lints]` in `Cargo.toml` |
| Functions up to 60 lines, 7 arguments, 5 levels of nesting, cognitive complexity 15 | `clippy.toml` |
| Files up to 300 lines, one responsibility each; `tests.rs`, `*_tests.rs`, `testing.rs` and `tests/` are exempt | `tests/architecture.rs` |
| Tests in their own file: `foo.rs` declares `#[cfg(test)] mod tests;` and the tests live in `foo/tests.rs`, never inline | `tests/architecture.rs` |
| No external crates of its own: every dependency comes from `[workspace.dependencies]`, a crate of the core or of the terminal channel by git tag, one tag per repository, and `Cargo.lock` has no other source; the one exception is what the terminal channel's `local` brings, `rustix` and what it pulls in: the lock may hold those seven registry packages at exactly the versions of `EXTERNAL`, the channel's own list, and `Cargo.toml` still names no registry crate | `tests/architecture.rs` |
| The provider never uses `std::fs`, `std::process`, `std::net`, `std::env`, stdin, stdout or stderr (`src/main.rs` aside) | `tests/architecture.rs` |
| No `#[allow]` or `#[expect]`: fix the code | `tests/architecture.rs` |
| No comments in code, manifests, `plugin.toml`, `config.toml`, the Makefile, scripts, git hooks or workflows | `tests/architecture.rs` |
| The package, the program and `plugin.toml`'s `name` and `command` share one name | `tests/architecture.rs` |
| Every text in `words/` has a line in every language | `src/tests.rs` |
| The version `make deliver` computes follows Conventional Commits | `tests/versioning.rs` |
| Conventional Commits, no vendor or model in a commit message | `.githooks/commit-msg` |
| `main` changes only through a pull request with `check` and `version` passing | the `main only through pull requests` ruleset on GitHub, `.githooks/pre-push` |
| A new SemVer version in every pull request | `version` in `.github/workflows/check.yml` (`scripts/versioned.sh`), `make deliver` |

Not enforced by a tool, still required:

- SOLID, DRY, KISS, YAGNI. No overengineering.
- Security from the start: validate every answer that crosses the network, no credentials in code, tests or logs. A fixture uses made-up values (`ana@example.com`, the documentation account `111122223333`).
- English only. A text the provider writes that reaches the screen gets a line in every `words/<language>.tsv`.
- Errors are `Result<T, String>` with text that says what to do next.
- Tests live beside the code, and a test name is a sentence about behaviour.
- No dead code.

## Git

- Small commits, Conventional Commits, one branch per change.
- Work in a worktree, never in the main checkout: `git fetch`, then `git worktree add .claude/worktrees/<name> -b <branch> origin/main`.
- Deliver with `make deliver` from the worktree once everything is committed (`scripts/deliver.sh`, the same as the terminal channel's): it bumps `[workspace.package]`'s `version` by the branch's commits (`scripts/version.sh`: a `!` or `BREAKING CHANGE:` bumps the major, or the minor while the major is 0; any `feat` the minor; anything else the patch), commits `chore(release): v<version>`, opens a pull request with `gh pr merge --auto --merge`, waits for it to merge, tags the merge commit `v<version>`, moves the main checkout's `main` forward and removes the worktree and the branch. `make deliver BUMP=major|minor|patch` forces the level; `make deliver DELIVER_MERGE=no` leaves the pull request for a person to merge.
- `.github/workflows/check.yml` runs `make check` on Linux (`check`) and, on a pull request, `version`, which refuses one whose version is not above main's or reuses a tag; the ruleset requires both and the branch up to date with `main`. `rust-toolchain.toml` pins the compiler.
- Delivery needs no confirmation once `make check` passes. Still ask before a force push, a history rewrite or anything that discards work.
