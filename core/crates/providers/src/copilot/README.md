# github-copilot

The GitHub Copilot AI provider for the [terminal agent](../../../../../cli/README.md). It comes with the program, which offers the models of your Copilot subscription (Claude, GPT, Gemini and the others your plan's picker lists), signed in with your GitHub account, with the plan's premium request quota.

## Use

In `<name>`, run `/provider copilot`: the browser opens GitHub's device page with the code to type, and the sign-in is kept on your machine. Then choose a model with `/model`, or run once with `<name> -p "your question" --model copilot:<model>`. `/usage` shows what the plan has left.

Without signing in, set `COPILOT_GITHUB_TOKEN` to a GitHub token with Copilot access (a fine-grained token with the Copilot Requests permission; classic `ghp_` tokens do not work with Copilot) and `<name>` connects with it for that session, never storing it. This suits CI.
