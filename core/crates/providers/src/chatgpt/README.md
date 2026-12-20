# chatgpt

The ChatGPT AI provider for the [terminal agent](../../../../../cli/README.md). It comes with the program, which offers OpenAI's models, either through your ChatGPT plan (signed in with the browser, with the plan's usage) or through an OpenAI API key.

## Use

In `<name>`, run `/provider openai` to sign in with your ChatGPT plan; the browser opens and the sign-in is kept on your machine. `/usage` shows what the plan has left. To use an API key instead, run `/provider openai key`, or set `OPENAI_API_KEY` in the environment, which connects without storing anything. Then choose a model with `/model`, or run once with `<name> -p "your question" --model openai:<model>`.
