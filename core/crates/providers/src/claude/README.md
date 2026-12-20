# claude

The Claude AI provider for the [terminal agent](../../../../../cli/README.md). It comes with the program, which offers Claude's models, signed in with your Claude account in the browser, with an API key or with a token lent by an environment variable, with the plan's usage and web search.

## Use

In `<name>`, run `/provider claude` to sign in with your Claude account (the browser opens and the sign-in is kept on your machine), or `/provider claude key` to paste an API key. Then choose a model with `/model`, or run once with `<name> -p "your question" --model claude:<model>`. `/usage` shows what a subscription has left.

Without signing in, two environment variables connect it too: `ANTHROPIC_API_KEY` (an API key) and `CLAUDE_CODE_OAUTH_TOKEN` (the long-lived token of `claude setup-token`). Neither is ever stored.
