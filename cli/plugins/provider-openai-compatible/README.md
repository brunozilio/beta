# beta-provider-openai-compatible

The OpenAI-compatible AI provider for [beta](https://github.com/brunozilio/beta-cli), the terminal agent, as a plugin. Install it and `beta` talks to any server that speaks OpenAI's Chat Completions, such as OpenRouter, Ollama, LM Studio, vLLM or OpenAI itself, by its address and an API key.

## Install

```sh
beta plugins install brunozilio/beta-provider-openai-compatible
```

That downloads the program for your machine from the latest release and installs it into `~/.beta/plugins/provider-openai-compatible/`. Restart `beta` to use it.

To build it yourself instead, you need Rust (the version in `rust-toolchain.toml`, which `rustup` installs on its own), `git` and `make`:

```sh
git clone https://github.com/brunozilio/beta-provider-openai-compatible
cd beta-provider-openai-compatible
make compile
```

## Use

In `beta`, run `/connect compatible <address>` (such as `/connect compatible http://localhost:11434/v1` for Ollama) or `/connect compatible key` for an API key, or set `COMPATIBLE_API_KEY` and `COMPATIBLE_BASE_URL` before starting `beta`. A local server without a key needs only the address. Then choose a model with `/model`, or run once with `beta -p "your question" --model compatible:<model>`.

## Develop

`make check` runs the formatter, clippy and the tests; `make hooks` turns on the git hooks. The rules, the layout and how a change is delivered are in [CLAUDE.md](CLAUDE.md).
