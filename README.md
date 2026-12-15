# provider-chatgpt

The ChatGPT AI provider for the [terminal agent](https://github.com/brunozilio/beta-cli), as a plugin. Install it and `<name>` offers OpenAI's models, either through your ChatGPT plan (signed in with the browser, with the plan's usage) or through an OpenAI API key.

## Install

You need Rust (the version in `rust-toolchain.toml`, which `rustup` installs on its own), `git` and `make`.

```sh
git clone https://github.com/brunozilio/beta-provider-chatgpt
cd beta-provider-chatgpt
make compile
```

`make compile` builds the plugin and installs it into `~/.<name>/plugins/provider-chatgpt/` (the program `provider-chatgpt` and its `plugin.toml`). Restart `<name>` to use it. To install somewhere else, `make compile PLUGINS=/path/to/plugins`. Inside `<name>`, `/plugins` lists what is installed and `/plugins remove provider-chatgpt` removes it.

If an older `chatgpt` plugin is still in `~/.<name>/plugins/chatgpt/`, remove that folder: both offer the provider `openai`, and only one is kept.

## Use

In `<name>`, run `/connect openai` to sign in with your ChatGPT plan; the browser opens and the sign-in is kept on your machine. `/usage` shows what the plan has left. To use an API key instead, run `/connect openai key`, or set `OPENAI_API_KEY` in the environment, which connects without storing anything. Then choose a model with `/model`, or run once with `<name> -p "your question" --model openai:<model>`.

## Develop

`make check` runs the formatter, clippy and the tests; `make hooks` turns on the git hooks. The rules, the layout and how a change is delivered are in [CLAUDE.md](CLAUDE.md).
