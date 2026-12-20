# openai-compatible

The OpenAI-compatible AI provider for [`<name>`](../../../../../cli/README.md), the terminal agent. It comes with the program, which talks to any server that speaks OpenAI's Chat Completions, such as OpenRouter, Ollama, LM Studio, vLLM or OpenAI itself, by its address and an API key.

## Use

In `<name>`, run `/provider compatible <address>` (such as `/provider compatible http://localhost:11434/v1` for Ollama) or `/provider compatible key` for an API key, or set `COMPATIBLE_API_KEY` and `COMPATIBLE_BASE_URL` before starting `<name>`. A local server without a key needs only the address. Then choose a model with `/model`, or run once with `<name> -p "your question" --model compatible:<model>`.
