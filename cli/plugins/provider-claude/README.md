# provider-claude

The Claude AI provider for the [terminal agent](../../README.md), as a plugin. Install it and `<name>` offers Claude's models, signed in with your Claude account in the browser, with an API key or with a token lent by an environment variable, with the plan's usage and web search.

## Install

```sh
<name> plugins install brunozilio/beta/provider-claude
```

That downloads the program for your machine from the latest release and installs it into `~/.<name>/plugins/provider-claude/`. Restart `<name>` to use it. From a checkout of the repository, `make plugin-provider-claude` builds and installs it. Inside `<name>`, `/plugins` lists what is installed and `/plugins remove provider-claude` removes it.

If an older `claude` plugin is still in `~/.<name>/plugins/claude/`, remove that folder: both offer the provider `claude`, and only one is kept.

## Use

In `<name>`, run `/connect claude` to sign in with your Claude account (the browser opens and the sign-in is kept on your machine), or `/connect claude key` to paste an API key. Then choose a model with `/model`, or run once with `<name> -p "your question" --model claude:<model>`. `/usage` shows what a subscription has left.

Without signing in, two environment variables connect it too: `ANTHROPIC_API_KEY` (an API key) and `CLAUDE_CODE_OAUTH_TOKEN` (the long-lived token of `claude setup-token`). Neither is ever stored.
