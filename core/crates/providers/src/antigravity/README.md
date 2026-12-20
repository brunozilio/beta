# antigravity

The Antigravity AI provider for the [terminal agent](../../../../../cli/README.md). It comes with the program, which offers the models of your Antigravity plan (Gemini, and the partner models it serves), signed in with your Google account, with the plan's quota; or the Gemini API with a key.

## Use

In `<name>`, run `/provider antigravity`; the browser opens for Google's sign-in, and the sign-in is kept on your machine. Then choose a model with `/model`, or run once with `<name> -p "your question" --model antigravity:<model>`. `/usage` shows what the plan has left.

Without signing in, set `GEMINI_API_KEY` and the provider talks to the Gemini API with that key instead.
