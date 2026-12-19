# provider-claude

The Claude AI provider (id `claude`) for the terminal channel, as a plugin: the program `provider-claude`, which `<name>` runs from `~/.<name>/plugins/provider-claude/` and speaks to in JSON lines over its standard input and output (the plugin protocol, `cli/crates/plugin/PROTOCOL.md`). The provider signs in with a Claude account in the browser (OAuth with PKCE, the public client id of Claude Code in `config.toml`), or takes an API key from `ANTHROPIC_API_KEY` or the long-lived token of `claude setup-token` from `CLAUDE_CODE_OAUTH_TOKEN` (`key_variable` and `token_variable`); it reads a subscription's plan limits and lets the model search the web with Anthropic's server tool.

The commands, rules, brand and delivery are the repository's (the root `CLAUDE.md` and `cli/CLAUDE.md`, Plugins and Providers); `make plugin-provider-claude` builds and installs this plugin alone. Its version lives in `Cargo.toml` and `plugin.toml` together.

## Layout

- `src/main.rs` only calls `plugin::guest::run(Ok(provider_claude::offer()))`.
- `src/lib.rs` builds the `Offer`: the provider, its sign-in (`sign_ins`), the model of each tier (`tiers`) and the translations of the texts it writes (`words/<language>.tsv`, one `english<TAB>translation` per line).
- `src/claude/`: the provider, with the file names every provider of the CLI uses: `mod.rs` (the `Provider` impl, `info`, `TIERS`, `sign_in`), `encode.rs` (the Messages wire's hooks, headers, thinking, cache marks and the web search tool), `frames.rs` (naming a refused answer), `auth.rs` (sign-in and `Session`), `catalog.rs` (the model list and the `fallback_models` when the account lists none), `account.rs` (`PlanLimits`), `testing.rs` (fixtures its tests share) and `config.toml` (its defaults: addresses, the client id, versions, the cache lifetimes). No default belongs in the code; the person's `config.json` overrides single values under `settings`.
- `src/prices/anthropic.rs`: the vendor's price table, for the estimated cost of each call.
- `src/defaults.rs` reads `config.toml` with the toolkit's `defaults::all` and `defaults::among`.
- `tests/over_stdio.rs` starts the built program the way `<name>` starts a plugin and checks it describes, encodes and reads a stream exactly as the provider does in process.

A provider is pure: it never does IO. It builds the request (`encode`), turns response frames into events (`frame`) and names a refused response (`classify`); `<name>` does HTTP and opens the browser through the ports it lends in `Ctx` for each call.
