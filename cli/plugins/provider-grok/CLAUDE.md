# provider-grok

The Grok AI provider of xAI (id `grok`) for the terminal channel, as a plugin: the program `provider-grok`, which `<name>` runs from `~/.<name>/plugins/provider-grok/` and speaks to in JSON lines over its standard input and output (the plugin protocol, `cli/crates/plugin/PROTOCOL.md`). The provider signs in to a Grok subscription with the OAuth device flow (the browser opens xAI's page with the code), or takes an xAI API key from `XAI_API_KEY` (`key_variable` in its `config.toml`) or `/connect grok key`; it talks to xAI's Responses API (`https://api.x.ai/v1/responses`), reads the subscription's credits as its plan limits (none with a key) and asks xAI's own `web_search` tool.

The commands, rules, brand and delivery are the repository's (the root `CLAUDE.md` and `cli/CLAUDE.md`, Plugins and Providers); `make plugin-provider-grok` builds and installs this plugin alone. Its version lives in `Cargo.toml` and `plugin.toml` together.

## Layout

- `src/main.rs` only calls `plugin::guest::run(Ok(provider_grok::offer()))`.
- `src/lib.rs` builds the `Offer`: the provider, its sign-in (`sign_ins`) and the model of each tier (`tiers`). The texts it writes reach the screen in English; a translation would go in `words/<language>.tsv` and the `Offer`'s `words`, as the Kiro plugin does.
- `src/grok/`: the provider, with the file names every provider of the CLI uses: `mod.rs` (the `Provider` impl, `info`, `TIERS`), `encode.rs` (the Responses wire hooks: the effort each family takes, the cache key, web search), `auth.rs` (the device-code sign-in, `sign_in`, and `Session`), `catalog.rs` (the model list from `/models`), `account.rs` (`PlanLimits` from the billing answer), `testing.rs` (fixtures its tests share) and `config.toml` (its defaults: the OAuth client id of xAI's public Grok CLI, addresses, scopes, `key_variable`). No default belongs in the code; the person's `config.json` overrides single values under `settings`.
- `src/prices/xai.rs`: xAI's price table, which the estimated cost of a call reads.
- `src/defaults.rs` reads `config.toml` with the toolkit's `defaults::all` and `defaults::among`.
- `tests/over_stdio.rs` starts the built program the way `<name>` starts a plugin and checks it describes and encodes exactly as the provider does in process.

A provider is pure: it never does IO. It builds the request (`encode`), turns response frames into events (`frame`) and names a refused response (`classify`); `<name>` does HTTP and opens the browser through the ports it lends in `Ctx` for each call.
