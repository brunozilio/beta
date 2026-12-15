# provider-grok

The Grok AI provider of xAI for the [terminal agent](https://github.com/brunozilio/beta-cli), as a plugin. Install it and `<name>` offers Grok's models, signed in with your Grok subscription or an xAI API key, with the subscription's credits and xAI's web search.

## Install

You need Rust (the version in `rust-toolchain.toml`, which `rustup` installs on its own), `git` and `make`.

```sh
git clone https://github.com/brunozilio/beta-provider-grok
cd beta-provider-grok
make compile
```

`make compile` builds the plugin and installs it into `~/.<name>/plugins/provider-grok/` (the program `provider-grok` and its `plugin.toml`). Restart `<name>` to use it. To install somewhere else, `make compile PLUGINS=/path/to/plugins`. Inside `<name>`, `/plugins` lists what is installed and `/plugins remove provider-grok` removes it.

If an older `grok` plugin is still in `~/.<name>/plugins/grok/`, remove that folder: both offer the provider `grok`, and only one is kept.

## Use

In `<name>`, run `/connect grok`: the browser opens xAI's page with a code to approve, and the sign-in is kept on your machine. To use an API key instead, run `/connect grok key`, or set `XAI_API_KEY` before starting `<name>`. Then choose a model with `/model`, or run once with `<name> -p "your question" --model grok:<model>`. `/usage` shows the subscription's credits.

## Develop

`make check` runs the formatter, clippy and the tests; `make hooks` turns on the git hooks. The rules, the layout and how a change is delivered are in [CLAUDE.md](CLAUDE.md).
