# provider-chatgpt

The ChatGPT AI provider for the [terminal agent](../../README.md), as a plugin. Install it and `<name>` offers OpenAI's models, either through your ChatGPT plan (signed in with the browser, with the plan's usage) or through an OpenAI API key.

## Install

```sh
<name> plugins install brunozilio/beta/provider-chatgpt
```

That downloads the program for your machine from the latest release and installs it into `~/.<name>/plugins/provider-chatgpt/`. Restart `<name>` to use it. From a checkout of the repository, `make plugin-provider-chatgpt` builds and installs it. Inside `<name>`, `/plugins` lists what is installed and `/plugins remove provider-chatgpt` removes it.

If an older `chatgpt` plugin is still in `~/.<name>/plugins/chatgpt/`, remove that folder: both offer the provider `openai`, and only one is kept.

## Use

In `<name>`, run `/connect openai` to sign in with your ChatGPT plan; the browser opens and the sign-in is kept on your machine. `/usage` shows what the plan has left. To use an API key instead, run `/connect openai key`, or set `OPENAI_API_KEY` in the environment, which connects without storing anything. Then choose a model with `/model`, or run once with `<name> -p "your question" --model openai:<model>`.
