# provider-openai-compatible

The OpenAI-compatible AI provider for [`<name>`](../../README.md), the terminal agent, as a plugin. Install it and `<name>` talks to any server that speaks OpenAI's Chat Completions, such as OpenRouter, Ollama, LM Studio, vLLM or OpenAI itself, by its address and an API key.

## Install

```sh
<name> plugins install brunozilio/beta/provider-openai-compatible
```

That downloads the program for your machine from the latest release and installs it into `~/.<name>/plugins/provider-openai-compatible/`. Restart `<name>` to use it. From a checkout of the repository, `make plugin-provider-openai-compatible` builds and installs it. Inside `<name>`, `/plugins` lists what is installed and `/plugins remove provider-openai-compatible` removes it.

## Use

In `<name>`, run `/connect compatible <address>` (such as `/connect compatible http://localhost:11434/v1` for Ollama) or `/connect compatible key` for an API key, or set `COMPATIBLE_API_KEY` and `COMPATIBLE_BASE_URL` before starting `<name>`. A local server without a key needs only the address. Then choose a model with `/model`, or run once with `<name> -p "your question" --model compatible:<model>`.
