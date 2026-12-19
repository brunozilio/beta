# provider-chatgpt

The ChatGPT AI provider (id `openai`) for the terminal channel, as a plugin: the program `provider-chatgpt`, which `<name>` runs from `~/.<name>/plugins/provider-chatgpt/` and speaks to in JSON lines over its standard input and output (the plugin protocol, `cli/crates/plugin/PROTOCOL.md`). The provider signs in with a ChatGPT plan in the browser (OAuth with PKCE, through the public client id of OpenAI's open-source Codex CLI, in `config.toml`) and then talks to the Codex backend (`/codex/responses`, `/codex/models`) and reads the plan's usage windows (`/wham/usage`); or it connects with an OpenAI API key, from `/connect openai key` or the variable `OPENAI_API_KEY` (`key_variable` in `config.toml`), and then talks to the platform API (`/v1/responses`, `/v1/models`). Both use the toolkit's `responses` wire and the toolkit's OpenAI price table.

The commands, rules, brand and delivery are the repository's (the root `CLAUDE.md` and `cli/CLAUDE.md`, Plugins and Providers); `make plugin-provider-chatgpt` builds and installs this plugin alone. Its version lives in `Cargo.toml` and `plugin.toml` together.

## Layout

- `src/main.rs` only calls `plugin::guest::run(Ok(provider_chatgpt::offer()))`.
- `src/lib.rs` builds the `Offer`: the provider, its sign-in (`sign_ins`), the model of each tier (`tiers`) and the translations of the texts it writes (`words/<language>.tsv`, one `english<TAB>translation` per line).
- `src/chatgpt/`: the provider, with the file names every provider of the CLI uses: `mod.rs` (the `Provider` impl, `info`, `TIERS`, `sign_in`), `encode.rs` (the `responses` hooks and the headers of a plan or a key), `auth.rs` (the browser sign-in, the account id read from the tokens' claims, and `Session`), `catalog.rs` (the Codex catalog or the platform's `/models`), `account.rs` (`PlanLimits`), `testing.rs` (fixtures its tests share) and `config.toml` (its defaults: addresses, the client id, the callback port, versions). No default belongs in the code; the person's `config.json` overrides single values under `settings`.
- `src/defaults.rs` reads `config.toml` with the toolkit's `defaults::all` and `defaults::among`.
- `tests/over_stdio.rs` starts the built program the way `<name>` starts a plugin and checks it describes and encodes exactly as the provider does in process, with a plan and with a key.

A provider is pure: it never does IO. It builds the request (`encode`), turns response frames into events (`frame`) and names a refused response (`classify`); `<name>` does HTTP and opens the browser through the ports it lends in `Ctx` for each call.
