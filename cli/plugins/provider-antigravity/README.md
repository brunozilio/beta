# provider-antigravity

The Antigravity AI provider for the [terminal agent](../../README.md), as a plugin. Install it and `<name>` offers the models of your Antigravity plan (Gemini, and the partner models it serves), signed in with your Google account, with the plan's quota; or the Gemini API with a key.

## Install

```sh
<name> plugins install brunozilio/beta/provider-antigravity
```

That downloads the program for your machine from the latest release and installs it into `~/.<name>/plugins/provider-antigravity/`. Restart `<name>` to use it. From a checkout of the repository, `make plugin-provider-antigravity` builds and installs it. Inside `<name>`, `/plugins` lists what is installed and `/plugins remove provider-antigravity` removes it.

If an older `antigravity` plugin is still in `~/.<name>/plugins/antigravity/`, remove that folder: both offer the provider `antigravity`, and only one is kept.

## Use

In `<name>`, run `/connect antigravity`; the browser opens for Google's sign-in, and the sign-in is kept on your machine. Then choose a model with `/model`, or run once with `<name> -p "your question" --model antigravity:<model>`. `/usage` shows what the plan has left.

Without signing in, set `GEMINI_API_KEY` and the provider talks to the Gemini API with that key instead.
