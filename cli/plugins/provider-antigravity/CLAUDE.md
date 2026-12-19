# provider-antigravity

The Antigravity AI provider (id `antigravity`) for the terminal channel, as a plugin: the program `provider-antigravity`, which `<name>` runs from `~/.<name>/plugins/provider-antigravity/` and speaks to in JSON lines over its standard input and output (the plugin protocol, `cli/crates/plugin/PROTOCOL.md`). The provider signs in with a Google account (OAuth in the browser, then finds or onboards the account's Cloud Code project) and talks to the Cloud Code API on the `cloud_code` wire of the toolkit, reads the account's quota as plan limits, and also connects with a Gemini API key (`GEMINI_API_KEY`, the `key_variable` of its `config.toml`), which goes to the Gemini API instead.

The commands, rules, brand and delivery are the repository's (the root `CLAUDE.md` and `cli/CLAUDE.md`, Plugins and Providers); `make plugin-provider-antigravity` builds and installs this plugin alone. Its version lives in `Cargo.toml` and `plugin.toml` together.

## Layout

- `src/main.rs` only calls `plugin::guest::run(Ok(provider_antigravity::offer()))`.
- `src/lib.rs` builds the `Offer`: the provider, its sign-in (`sign_ins`), the model of each tier (`tiers`) and the translations of the texts it writes (`words/<language>.tsv`, one `english<TAB>translation` per line).
- `src/antigravity/`: the provider, with the file names every provider of the CLI uses: `mod.rs` (the `Provider` impl, `info`, `TIERS`), `encode.rs` (the Cloud Code request, thinking levels and Google Search grounding), `auth.rs` (`sign_in`, the project and the email it names, and `Session`), `catalog.rs` (the model list, with `fallback_models` when the account lists none), `account.rs` (`PlanLimits`), `testing.rs` (fixtures its tests share) and `config.toml` (its defaults: the public OAuth client of the Antigravity app, addresses, the callback port, the version it presents). No default belongs in the code; the person's `config.json` overrides single values under `settings`.
- `src/prices/vertex.rs`: the Vertex price tables the provider's `pricing` estimates cost with.
- `src/defaults.rs` reads `config.toml` with the toolkit's `defaults::all` and `defaults::among`.
- `tests/over_stdio.rs` starts the built program the way `<name>` starts a plugin and checks it describes and encodes exactly as the provider does in process.

A provider is pure: it never does IO. It builds the request (`encode`), turns response frames into events (`frame`) and names a refused response (`classify`); `<name>` does HTTP and opens the browser through the ports it lends in `Ctx` for each call.
