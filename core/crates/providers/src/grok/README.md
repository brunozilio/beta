# grok

The Grok AI provider of xAI for the [terminal agent](../../../../../cli/README.md). It comes with the program, which offers Grok's models, signed in with your Grok subscription or an xAI API key, with the subscription's credits and xAI's web search.

## Use

In `<name>`, run `/provider grok`: the browser opens xAI's page with a code to approve, and the sign-in is kept on your machine. To use an API key instead, run `/provider grok key`, or set `XAI_API_KEY` before starting `<name>`. Then choose a model with `/model`, or run once with `<name> -p "your question" --model grok:<model>`. `/usage` shows the subscription's credits.
