# provider-github-copilot

The GitHub Copilot AI provider (id `copilot`) for the terminal channel, as a plugin: the program `provider-github-copilot`, which `<name>` runs from `~/.<name>/plugins/provider-github-copilot/` and speaks to in JSON lines over its standard input and output (the plugin protocol, `cli/crates/plugin/PROTOCOL.md`). The provider signs in with GitHub's device flow (the public OAuth client id of GitHub's own Copilot CLI, in `config.toml`), or takes a token lent by the `COPILOT_GITHUB_TOKEN` variable (`token_variable`: a sign-in token or a fine-grained token with the Copilot Requests permission; classic `ghp_` tokens are refused), finds the account's API from the Copilot user, lists the models the account's picker offers and reads the plan's premium, chat and completion quotas.

The commands, rules, brand and delivery are the repository's (the root `CLAUDE.md` and `cli/CLAUDE.md`, Plugins and Providers); `make plugin-provider-github-copilot` builds and installs this plugin alone. Its version lives in `Cargo.toml` and `plugin.toml` together.

## Layout

- `src/main.rs` only calls `plugin::guest::run(Ok(provider_github_copilot::offer()))`.
- `src/lib.rs` builds the `Offer`: the provider, its sign-in (`sign_ins`), the model of each tier (`tiers`) and the translations of the texts it writes (`words/<language>.tsv`, one `english<TAB>translation` per line).
- `src/copilot/`: the provider, with the file names every provider of the CLI uses: `mod.rs` (the `Provider` impl, `info`, `TIERS`, `sign_in`, the pricing), `encode.rs` (the headers Copilot's CLI sends and the request shape of each wire: a `claude-*` model goes to `/v1/messages`, a `gpt-5*`, `gpt-6*` or codex model to `/responses`, any other to `/chat/completions`), `frames.rs` (naming a refused answer), `auth.rs` (the device flow and the account's API), `catalog.rs` (the model list), `account.rs` (`PlanLimits`), `testing.rs` (fixtures its tests share) and `config.toml` (its defaults: the client id, addresses, versions, `token_variable`). No default belongs in the code; the person's `config.json` overrides single values under `settings`.
- `src/prices/`: the price tables this provider adds to the toolkit's (`anthropic`, `vertex`), for the estimated cost of a call.
- `src/defaults.rs` reads `config.toml` with the toolkit's `defaults::all` and `defaults::among`.
- `tests/over_stdio.rs` starts the built program the way `<name>` starts a plugin and checks it describes and encodes exactly as the provider does in process.

A provider is pure: it never does IO. It builds the request (`encode`), turns response frames into events (`frame`) and names a refused response (`classify`); `<name>` does HTTP and opens the browser through the ports it lends in `Ctx` for each call.
