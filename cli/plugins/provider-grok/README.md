# provider-grok

The Grok AI provider of xAI for the [terminal agent](../../README.md), as a plugin. Install it and `<name>` offers Grok's models, signed in with your Grok subscription or an xAI API key, with the subscription's credits and xAI's web search.

## Install

```sh
<name> plugins install brunozilio/beta/provider-grok
```

That downloads the program for your machine from the latest release and installs it into `~/.<name>/plugins/provider-grok/`. Restart `<name>` to use it. From a checkout of the repository, `make plugin-provider-grok` builds and installs it. Inside `<name>`, `/plugins` lists what is installed and `/plugins remove provider-grok` removes it.

If an older `grok` plugin is still in `~/.<name>/plugins/grok/`, remove that folder: both offer the provider `grok`, and only one is kept.

## Use

In `<name>`, run `/connect grok`: the browser opens xAI's page with a code to approve, and the sign-in is kept on your machine. To use an API key instead, run `/connect grok key`, or set `XAI_API_KEY` before starting `<name>`. Then choose a model with `/model`, or run once with `<name> -p "your question" --model grok:<model>`. `/usage` shows the subscription's credits.
