# local

The provider of the model that runs on this Mac, for [`<name>`](../../../../../cli/README.md). `<name> model download` brings the model once; the program then serves it on `127.0.0.1:47811` as an OpenAI Chat Completions API, and this provider speaks to it as `compatible` does, with no key and no address to type.

## Use

In `<name>`, run `/provider local`, then choose the model with `/model`, or run once with `<name> -p "your question" --model local:qwen4-35b-a3b`. `config.toml` holds the address and the most output tokens a turn asks for.
