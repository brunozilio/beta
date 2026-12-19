# provider-kiro

The Kiro AI provider for the [terminal agent](https://github.com/brunozilio/beta-cli), as a plugin. Install it and `<name>` offers Kiro's models, signed in with Google, GitHub, AWS Builder ID or your organization's IAM Identity Center, with the plan's usage and web search.

## Install

You need Rust (the version in `rust-toolchain.toml`, which `rustup` installs on its own), `git` and `make`.

```sh
git clone https://github.com/brunozilio/beta-provider-kiro
cd beta-provider-kiro
make compile
```

`make compile` builds the plugin and installs it into `~/.<name>/plugins/provider-kiro/` (the program `provider-kiro` and its `plugin.toml`). Restart `<name>` to use it. To install somewhere else, `make compile PLUGINS=/path/to/plugins`. Inside `<name>`, `/plugins` lists what is installed and `/plugins remove provider-kiro` removes it.

If an older `kiro` plugin from the terminal channel's repository is still in `~/.<name>/plugins/kiro/`, remove that folder: both offer the provider `kiro`, and only one is kept.

## Use

In `<name>`, run `/connect kiro` and pick how to sign in; the browser opens and the sign-in is kept on your machine. Then choose a model with `/model`, or run once with `<name> -p "your question" --model kiro:<model>`. `/usage` shows what the plan has left.

An organization's sign-in is followed only to an AWS IAM Identity Center address AWS documents (`https://<name>.awsapps.com/start`, `https://ssoins-<id>.portal.<region>.app.aws`, `https://ssoins-<id>.<region>.portal.amazonaws.com`, the AWS GovCloud (US) `https://start.us-gov-home.awsapps.com/directory/<id>`), and a start URL that names its region only in that region. To fix the organization, so that nothing the browser brings back can point the sign-in at another one, set both values in `~/.<name>/config.json`:

```json
{ "settings": { "kiro": { "idc_start_url": "https://<name>.awsapps.com/start", "idc_region": "us-east-1" } } }
```

Kiro's page then opens with them filled in, and "Your organization" signs in there whatever the answer names.

Without those settings, when the browser comes back naming an organization, the tab shows its address and AWS region and asks you to continue or cancel before anything is sent there: continue only if that is your organization. Cancelling, closing the tab or not answering in time ends the sign-in. This needs a `<name>` recent enough to ask in the browser; an older one refuses the organization sign-in until it is updated or the two settings are set.

## Develop

`make check` runs the formatter, clippy and the tests; `make hooks` turns on the git hooks. The rules, the layout and how a change is delivered are in [CLAUDE.md](CLAUDE.md).
