# beta-provider-kiro

The Kiro AI provider for [beta](https://github.com/brunozilio/beta-cli), the terminal agent, as a plugin. Install it and `beta` offers Kiro's models, signed in with Google, GitHub, AWS Builder ID or your organization's IAM Identity Center, with the plan's usage and web search.

## Install

You need Rust (the version in `rust-toolchain.toml`, which `rustup` installs on its own), `git` and `make`.

```sh
git clone https://github.com/brunozilio/beta-provider-kiro
cd beta-provider-kiro
make compile
```

`make compile` builds the plugin and installs it into `~/.beta/plugins/provider-kiro/` (the program `provider-kiro` and its `plugin.toml`). Restart `beta` to use it. To install somewhere else, `make compile PLUGINS=/path/to/plugins`. Inside `beta`, `/plugins` lists what is installed and `/plugins remove provider-kiro` removes it.

If an older `kiro` plugin from the beta-cli repository is still in `~/.beta/plugins/kiro/`, remove that folder: both offer the provider `kiro`, and only one is kept.

## Use

In `beta`, run `/connect kiro` and pick how to sign in; the browser opens and the sign-in is kept on your machine. Then choose a model with `/model`, or run once with `beta -p "your question" --model kiro:<model>`. `/usage` shows what the plan has left.

## Develop

`make check` runs the formatter, clippy and the tests; `make hooks` turns on the git hooks. The rules, the layout and how a change is delivered are in [CLAUDE.md](CLAUDE.md).
