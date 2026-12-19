# provider-openai-compatible

The OpenAI-compatible AI provider (id `compatible`) for the terminal channel, as a plugin: the program `provider-openai-compatible`, which `<name>` runs from `~/.<name>/plugins/provider-openai-compatible/` and speaks to in JSON lines over its standard input and output (the plugin protocol, `cli/crates/plugin/PROTOCOL.md`). The provider connects by key only (`Access::Key`): an API key from `COMPATIBLE_API_KEY` (`key_variable` in its `config.toml`) or `/connect compatible key`, and an address from `COMPATIBLE_BASE_URL` (`address_variable`) or `/connect compatible <address>`; an address alone is enough for a local server without a key. It talks to the Chat Completions wire (`<address>/chat/completions`) and lists models from `<address>/models`, leaving out embedding, moderation, speech and image models. It has no OAuth sign-in, no tiers and no price table.

The commands, rules, brand and delivery are the repository's (the root `CLAUDE.md` and `cli/CLAUDE.md`, Plugins and Providers); `make plugin-provider-openai-compatible` builds and installs this plugin alone. Its version lives in `Cargo.toml` and `plugin.toml` together.

## Layout

- `src/main.rs` only calls `plugin::guest::run(Ok(provider_openai_compatible::offer()))`.
- `src/lib.rs` builds the `Offer`: the provider alone.
- `src/compatible/`: the provider, with the file names every provider of the CLI uses: `mod.rs` (the `Provider` impl, `info`), `encode.rs` (the Chat Completions wire hooks), `catalog.rs` (the model list from `/models`) and `config.toml` (its defaults: the address used when none is given, `key_variable`, `address_variable` and the `addresses` offered on `/connect`). No default belongs in the code; the person's `config.json` overrides single values under `settings`.
- `src/defaults.rs` reads `config.toml` with the toolkit's `defaults::all` and `defaults::among`.
- `tests/over_stdio.rs` starts the built program the way `<name>` starts a plugin and checks it describes and encodes exactly as the provider does in process.

A provider is pure: it never does IO. It builds the request (`encode`), turns response frames into events (`frame`) and names a refused response (`classify`); `<name>` does HTTP through the ports it lends in `Ctx` for each call.
