# provider-antigravity

The Antigravity AI provider for the [terminal agent](https://github.com/brunozilio/beta-cli), as a plugin. Install it and `<name>` offers the models of your Antigravity plan (Gemini, and the partner models it serves), signed in with your Google account, with the plan's quota; or the Gemini API with a key.

## Install

You need Rust (the version in `rust-toolchain.toml`, which `rustup` installs on its own), `git` and `make`.

```sh
git clone https://github.com/brunozilio/beta-provider-antigravity
cd beta-provider-antigravity
make compile
```

`make compile` builds the plugin and installs it into `~/.<name>/plugins/provider-antigravity/` (the program `provider-antigravity` and its `plugin.toml`). Restart `<name>` to use it. To install somewhere else, `make compile PLUGINS=/path/to/plugins`. Inside `<name>`, `/plugins` lists what is installed and `/plugins remove provider-antigravity` removes it.

If an older `antigravity` plugin is still in `~/.<name>/plugins/antigravity/`, remove that folder: both offer the provider `antigravity`, and only one is kept.

## Use

In `<name>`, run `/connect antigravity`; the browser opens for Google's sign-in, and the sign-in is kept on your machine. Then choose a model with `/model`, or run once with `<name> -p "your question" --model antigravity:<model>`. `/usage` shows what the plan has left.

Without signing in, set `GEMINI_API_KEY` and the provider talks to the Gemini API with that key instead.

## Develop

`make check` runs the formatter, clippy and the tests; `make hooks` turns on the git hooks. The rules, the layout and how a change is delivered are in [CLAUDE.md](CLAUDE.md).
