# provider-github-copilot

The GitHub Copilot AI provider for the [terminal agent](https://github.com/brunozilio/beta-cli), as a plugin. Install it and `<name>` offers the models of your Copilot subscription (Claude, GPT, Gemini and the others your plan's picker lists), signed in with your GitHub account, with the plan's premium request quota.

## Install

You need Rust (the version in `rust-toolchain.toml`, which `rustup` installs on its own), `git` and `make`.

```sh
git clone https://github.com/brunozilio/beta-provider-github-copilot
cd beta-provider-github-copilot
make compile
```

`make compile` builds the plugin and installs it into `~/.<name>/plugins/provider-github-copilot/` (the program `provider-github-copilot` and its `plugin.toml`). Restart `<name>` to use it. To install somewhere else, `make compile PLUGINS=/path/to/plugins`. Inside `<name>`, `/plugins` lists what is installed and `/plugins remove provider-github-copilot` removes it.

If an older `copilot` plugin is still in `~/.<name>/plugins/copilot/`, remove that folder: both offer the provider `copilot`, and only one is kept.

## Use

In `<name>`, run `/connect copilot`: the browser opens GitHub's device page with the code to type, and the sign-in is kept on your machine. Then choose a model with `/model`, or run once with `<name> -p "your question" --model copilot:<model>`. `/usage` shows what the plan has left.

Without signing in, set `COPILOT_GITHUB_TOKEN` to a GitHub token with Copilot access (a fine-grained token with the Copilot Requests permission; classic `ghp_` tokens do not work with Copilot) and `<name>` connects with it for that session, never storing it. This suits CI.

## Develop

`make check` runs the formatter, clippy and the tests; `make hooks` turns on the git hooks. The rules, the layout and how a change is delivered are in [CLAUDE.md](CLAUDE.md).
