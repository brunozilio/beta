# provider-github-copilot

The GitHub Copilot AI provider for the [terminal agent](../../README.md), as a plugin. Install it and `<name>` offers the models of your Copilot subscription (Claude, GPT, Gemini and the others your plan's picker lists), signed in with your GitHub account, with the plan's premium request quota.

## Install

```sh
<name> plugins install brunozilio/beta/provider-github-copilot
```

That downloads the program for your machine from the latest release and installs it into `~/.<name>/plugins/provider-github-copilot/`. Restart `<name>` to use it. From a checkout of the repository, `make plugin-provider-github-copilot` builds and installs it. Inside `<name>`, `/plugins` lists what is installed and `/plugins remove provider-github-copilot` removes it.

If an older `copilot` plugin is still in `~/.<name>/plugins/copilot/`, remove that folder: both offer the provider `copilot`, and only one is kept.

## Use

In `<name>`, run `/connect copilot`: the browser opens GitHub's device page with the code to type, and the sign-in is kept on your machine. Then choose a model with `/model`, or run once with `<name> -p "your question" --model copilot:<model>`. `/usage` shows what the plan has left.

Without signing in, set `COPILOT_GITHUB_TOKEN` to a GitHub token with Copilot access (a fine-grained token with the Copilot Requests permission; classic `ghp_` tokens do not work with Copilot) and `<name>` connects with it for that session, never storing it. This suits CI.
