# provider-kiro

The Kiro AI provider (id `kiro`) for the terminal channel, as a plugin: the program `provider-kiro`, which `<name>` runs from `~/.<name>/plugins/provider-kiro/` and speaks to in JSON lines over its standard input and output (the plugin protocol, `cli/crates/plugin/PROTOCOL.md`). The provider signs in with Google, GitHub, AWS Builder ID or an organization's IAM Identity Center, reads the account's plan limits and searches the web.

The commands, rules, brand and delivery are the repository's (the root `CLAUDE.md` and `cli/CLAUDE.md`, Plugins and Providers); `make plugin-provider-kiro` builds and installs this plugin alone. Its version lives in `Cargo.toml` and `plugin.toml` together.

## Layout

- `src/main.rs` only calls `plugin::guest::run(Ok(provider_kiro::offer()))`.
- `src/lib.rs` builds the `Offer`: the provider, its sign-in (`sign_ins`), the model of each tier (`tiers`) and the translations of the texts it writes (`words/<language>.tsv`, one `english<TAB>translation` per line).
- `src/kiro/`: the provider, with the file names every provider of the CLI uses: `mod.rs` (the `Provider` impl, `info`, `TIERS`, `sign_in`), `encode.rs`, `auth/` (sign-in and `Session`; `center.rs` holds which addresses are an IAM Identity Center, the region a start URL names, and the organization fixed by the settings `idc_start_url` and `idc_region`, which a portal answer cannot change), `catalog.rs`, `account.rs` (`PlanLimits` and the person a sign-in names), `search.rs` (`WebSearch`), `testing.rs` (fixtures its tests share) and `config.toml` (its defaults: addresses, ports, versions). No default belongs in the code; the person's `config.json` overrides single values under `settings`.
- `src/defaults.rs` reads `config.toml` with the toolkit's `defaults::all` and `defaults::among`.
- `tests/over_stdio.rs` starts the built program the way `<name>` starts a plugin and checks it describes and encodes exactly as the provider does in process; `tests/caching.rs` checks the cache points.

A provider is pure: it never does IO. It builds the request (`encode`), turns response frames into events (`frame`) and names a refused response (`classify`); `<name>` does HTTP and opens the browser through the ports it lends in `Ctx` for each call.
