# Plugin protocol

What the program speaks to a plugin. A plugin is a program of its own, kept in its own repository, that adds to this one what is not built in: AI providers, the services `/tools` connects, the watches it offers, the signatures some services need, the gateways a long-running daemon opens to the network, the skills and agents it brings, the tools and hooks it lends every session, the model roles the person picks a model for, and the texts to show them in other languages. This file is the contract both sides follow; `crates/plugin` implements both sides, so a plugin written in Rust links it and calls `plugin::guest::serve` with an `Offer` of what it brings.

## Installing

A plugin is a folder holding `plugin.toml` and the program it names:

```toml
name = "providers"
version = "1.0.0"
description = "Claude, ChatGPT, Copilot, Grok and Antigravity"
command = "providers"
```

`name` is a lowercase letter followed by lowercase letters, digits or hyphens, 32 at most; `command` is a file name in the same folder, with no path. `/plugins install <folder>` copies the folder's files into `<home>/plugins/<name>/` (`<home>` being the program's home folder, `~/.` followed by its name), replacing an older copy; `/plugins remove <name>` deletes it. Changes take effect at the next start.

`/plugins install <owner/repo>[/plugin][@tag]` (or the program's `plugins install` subcommand, also with `https://github.com/<owner>/<repo>` or another `https://` git address) installs a plugin from its repository. On GitHub it reads the release of that tag, or the latest, and takes the archive built for this machine, `<name>-<platform>.tar.gz` with `<platform>` one of `linux-x64`, `linux-arm64`, `darwin-x64` and `darwin-arm64`, together with `checksums.txt` (lines of `<sha256>  <file>`), both from that repository's own release downloads over HTTPS. The archive is refused unless its SHA-256 is the one `checksums.txt` lists and it holds only plain files at its root, each once (its `plugin.toml` and the program it names); it is unpacked into a temporary folder and moved into `<home>/plugins/<name>/` once whole. A plugin publishes those five files with every release tag for the one-command install to find them; a repository that holds several publishes each one's archives with one `checksums.txt`, and the source names which (`owner/repo/plugin`), built without an archive by `make plugin-<plugin>` at its root. Without a release or an archive for this machine, the program clones the repository at the tag (`git clone --depth 1`) into `<home>/cache/plugins/` and runs `make compile PLUGINS=<home>/plugins` there, which needs `cargo`; without it, it says what to install. The source is kept in the plugin's folder (`source`, `owner/repo@tag`), so `/plugins update <name>` installs the latest release of the same repository. Every name, tag and address is checked before use (no `..`, no spaces, HTTPS only) and no command is ever built from a shell string.

At start the program runs every installed plugin's command in its own folder, with no environment variables, its standard error written to `plugin.log` there. A plugin that fails to start or to describe itself is named in the welcome and left out; the program goes on.

## Pages

A plugin may also serve a web page: `page = "<file>"` in `plugin.toml` names, like `command`, a program in the plugin's own folder, which the archive of a release carries beside the plugin's program. `/web` has the program's daemon start it (`/web <plugin>` when several plugins have one), detached in its own process group, in the session's folder, with the session's environment plus `PAGE_NAME` (the program's name), `PAGE_PROGRAM` (the running program's absolute path), `PAGE_HOME` (its home folder) and `PAGE_WORKSPACE` (the session's folder); its standard output and error go to `page.log` in the plugin's folder. The page says where it listens by printing an address on `127.0.0.1` or `localhost` (`http://127.0.0.1:<port>`), the first one the log holds, within 20 seconds; the daemon keeps it with the page's process id in `page.json` and the program opens it in the browser. The daemon asks that address (`GET`, every 10 seconds) while the page runs: any status below 500 means it works, and a page that exits or fails three times in a row is started again, up to three times. While it works, `/web` opens the same address again instead of starting another, unless the page's program changed and it has no process of its own running; `/web stop` ends it with SIGTERM, and SIGKILL 5 seconds later. A page that exits before printing its address is told with the last lines of its log. The page runs outside the plugin protocol: it is the person's own program, reachable only from this computer, and the program lends it nothing.

## Messages

The envelope is the core's wire protocol (`core/crates/wire/PROTOCOL.md` at the root of this repository), implemented by its `wire` crate: one JSON object per line on the plugin's standard input and output, in both directions, requests, answers, notifications and `within` for a request made while answering one. Nothing else may be written to standard output: a line that is not JSON stops the plugin.

## Starting

The program sends `describe` with `{"protocol": 1, "program": "<name>"}` and waits ten seconds at most. The plugin answers `{"protocol": 1, "providers": [...], "connectors": [...], "watches": [...], "signers": [...], "gateways": [...], "skills": [...], "agents": [...], "workflows": [...], "tools": [...], "hooks": [...], "models": [...], "words": {...}}`, every field but `protocol` optional; a plugin speaking another protocol is left out. What another plugin or the program already offers under the same name is left out and named in the welcome.

Each provider is declared as the wire protocol declares one (`core/crates/wire/PROTOCOL.md`, Providers).

## Providers

The program calls a plugin's providers as the wire protocol calls a provider (`core/crates/wire/PROTOCOL.md`, Providers): the methods of `sdk::Provider` by name, `encode` answering a `state` the plugin keeps until `provider.release`, a refusal as the error's `data`. The plugin does no input or output of its own: inside a call that has a context it asks the program, with `within`, for the ports that protocol lists (`http.*`, `clock.*`, `random.*`, `browser.open` and `callback.*`), and the program streams the turn itself. `callback.confirm` (`{"answer", "text"}`) is how a sign-in asks the person before it follows an answer that names where to sign in: the program's listener answers the tab that reached the callback with a page showing the text, translated and escaped, with Continue and Cancel, and answers `true` only for a same-origin `POST` carrying the single-use token it put in that page; Cancel, no answer in time or a program too old to know the method is a refusal.

## Connectors and watches

Each entry of `connectors` is a service `/tools` offers to connect: data, never code. `name` (lowercase letters, digits and `_`), `label`, `mark` (optional: the `d` of one SVG path in a 24 by 24 box, at most 4000 characters, the mark the board shows beside the label), either a fixed `url` or an `example` address, `token` and `user` (the variables, in capitals, its secrets are kept under), `header`, `scheme`, `headers` (an object; a value starting with `$` names a variable), `places` (`label` and `url`, an empty `url` meaning the person types it), `site` and `browser` (reaching it through the person's browser), `asks` (`key`, `header`, `title`, `secret`: one field of the form each), `signin` with its `signin_label` and `token_label`, `gateway`, `probes` (`path` and what its refusal means, `refused`) and `about`, the text that tells the agent how to call it. `signin` is one of `{"kind": "mcp", "servers": [{"api", "mcp"}]}`, `{"kind": "handed", "ports", "opens", "query", "status", "told", "path", "field"}` or `{"kind": "session", "site", "start", "asked", "grant", "caught", "redeem", "state", "user", "renames", "key", "headers"}`, or `{"kind": "gh"}`, which takes the token `gh` is signed in with. A service with an `mcp` sign-in and no `token` only signs in: it gives its `name`, `label`, `mark`, `url`, `places` and `signin`, whose servers include its `url`, and nothing else. An entry is refused, and named, when an address is not `https://`, when a secret it sends is not asked in a hidden field, or when a probe is not a path. Every variable an entry names is withheld from the commands the agent runs.

Each entry of `watches` is a preset `/watch` offers once its service is connected: `service`, `name`, `label`, the `path` it polls, the `items` list in the answer, the `key` that tells one from another and the field that gives its `title`.

## Skills and agents

`skills` and `agents` list documents, each `{"name", "document"}`: the whole text of a skill's `SKILL.md` or of an agent's file, in the format a repository keeps under `.agents/skills/<name>/SKILL.md` and `.agents/agents/<name>.md` (frontmatter, then the instructions), 256 KB at most. A skill's `name` in its frontmatter must be the one offered. They join the program's own after the built-in ones: a name the program or an earlier plugin already has is left out and named in the welcome, and a skill or agent of the same name in a repository's `.agents/` or the person's `~/.agents/skills/` replaces the plugin's, so a team adapts one without forking the plugin. A document carries no other files: what a skill needs to say is in its text.

`workflows` lists workflows, each `{"name", "document", "flow"}`: the whole text of its `WORKFLOW.md` and of its `flow.json`, in the format a repository keeps under `.agents/workflows/<name>/`, 256 KB each at most. The program keeps them in `<home>/workflows/plugins/<plugin>.json` each time it loads the plugin, so a workflow run, which starts no plugin, finds them while the plugin stays installed; a workflow of the same name in a repository or the person's `~/.agents/workflows/` replaces the plugin's. Its `run` steps run in the run's workspace, like any workflow's.

## Tools

Each entry of `tools` is a tool every session offers the agent: `{"name", "description", "schema", "read_only", "edits", "skill", "main_only"}`. `name` starts with a letter and holds only letters, digits and `_`, 64 at most; `schema` is the JSON Schema object of its arguments, which the program checks a call against before sending it; `read_only` and `edits` tell the gate whether the call only reads or changes files; `skill` names the skill the tool belongs to, refused while that skill is not loaded; `main_only` keeps it to the main agent. A name the program or an earlier plugin already has is left out and named in the welcome. The gate and every hook judge a call before it reaches the plugin.

The program runs a call with `tool.run`, `{"tool", "args", "root", "agent"}` (the workspace root and the agent's thread), and the answer is the text the model reads, or `{"text"}`; an error answer is a failed call whose message the model reads. While answering, the plugin may ask the program, with `within`, for what it lends (below).

## Hooks

Each entry of `hooks` is a hook every session runs: `{"name", "event", "tools", "agents"}`, as the core's hooks are declared (`tools` a list of tool names or null for every tool, `agents` one of `all`, `main` or `subagents`). A plugin's hook listens to `SessionStart`, `SessionEnd`, `PreToolUse`, `PostToolUse`, `Stop` or an event of the program's or a hook's own (any name the core does not fire); another event is refused when the plugin describes itself. A name another plugin already took is left out and named. The program's own guardrails run first; a `block` wins wherever it comes from.

When the event fires the program sends `hook.run`, `{"hook", "event", "input", "ctx": {"session", "root", "thread", "main"}}`, `input` being the event's as the core's session protocol writes it: `SessionStart` `{"resumed"}`, `SessionEnd` `{}`, `PreToolUse` `{"attempt": {"tool", "args", "read_only", "edits", "paths", "root", "skill"}, "past": [{"tool", "args", "ok"}]}` (the paths already resolved to absolute ones), `PostToolUse` `{"past", "text"}`, `Stop` `{"answer"}`, an event of its own the input it was fired with. The answer is `{"context", "show", "block", "confirm", "allow", "run"}`, each optional, or null for nothing to say: `context` the model reads with what it gets next, `show` a note on screen, `block` refuses the call or the step with that reason, `confirm` asks the person with that question, `allow` lifts the gate's question but never another hook's `block`, `run` work for the program to do (below). That is the whole list: the core's `messages` and `update` do not cross, and a field the program does not know is ignored. An error answer blocks at `PreToolUse` and is a note elsewhere.

`run` is a list of at most 8 entries, written as the core's session protocol writes a hook's work: `{"kind": "message", "text"}` or `{"kind": "tool", "tool", "args"}`, the text and the tool's name not empty and `args` an object. A message is queued and becomes the next turn once the session is idle. A tool is a call to one of the session's tools by name, such as `{"kind": "tool", "tool": "Bash", "args": {"command": "git -C /work checkout -- tests/a.rs"}}`: asked for during a turn (`PreToolUse`, `PostToolUse`, `Stop`) the program runs it at once, in the thread of the agent whose call fired the event, and shows a note when it fails or is refused; asked for outside a turn (`SessionStart`, `SessionEnd`, an event of its own fired there) it is dropped with a note. Its result is not sent back: the hook sees what it did at the next event it hears. `{"kind": "agent"}`, which the core has, is refused on both sides: a plugin that wants an agent started says so in a message. An answer whose `run` is malformed or longer is refused whole, as an error answer is.

A plugin's hook can therefore make the program call a tool nobody typed and no model chose, and the control is the same one every call meets. The call is judged as the model's own would be: its arguments are checked against the tool's schema, every `PreToolUse` hook hears it (the program's guardrails, the hook of the permission mode and the other plugins' hooks, any of which may `block` it), an agent that only reads still cannot write through it, and where the mode asks, the person is asked as for any call, after the hook's `show` note is on screen; with nobody there to answer it is refused. Nothing allows it for being a hook's: only what would allow the same call from the model does (the mode, what the person chose to always allow, a loaded skill, or another hook answering `allow`, which a plugin's hook may already do for any call). Two limits keep it from running away: the hook that asked never hears the events of its own work, nor of work that work's hooks ask for in turn, so a chain ends once every hook has asked; and its `PostToolUse` is still heard by the others.

The protocol number stays 1: `run` is one more optional field, a plugin that does not send it is answered as before, and a program older than this field ignores it, so a plugin that asks for work must still say in `context` or `show` what it asked for and find out at a later event whether it was done.

## What a tool or a hook reaches

A plugin does no input or output of its own. While answering `tool.run` or `hook.run` it may ask the program, with `within` that call's id:

| Method | Params | Result |
|---|---|---|
| `files.read` | `path` | the file's text |
| `files.exists` | `path` | true or false |
| `files.list` | `folder` | `[{"path", "folder"}]` |
| `front.ask` | `questions`: `[{"header", "text", "choices": [[label, description]], "multi"}]`, 1 to 40 | `[[picked]]`, or null when the person closed it |
| `front.attended` | | whether a person is there to answer |
| `clock.now_ms` | | the time in milliseconds |
| `random.uuid` | | a random UUID |

Every path is absolute and inside the call's `root`, without `.` or `..`; another is refused. Nothing else is lent: a plugin never writes a file, runs a command or reads a secret through the program. A write the agent should make is handed back to it in the answer, and one that must happen whatever the agent does is asked of the program as a hook's `run` (Hooks), where the gate judges it.

## Model roles

Each entry of `models` is a role the person picks a model for, `{"name", "about"}`: `name` a lowercase letter followed by lowercase letters, digits or `_`, 32 at most, and `about` what the role runs, 200 characters at most, shown in `/model`. The person chooses it with `/model <name> <provider:model>` (`off` for the default), kept as the setting `<name>_model`; an agent that says `tier: <name>` (or `model: <name>`) runs on it, then on the model a provider's `tiers` names for it, then on the main model. A role the program has (`main`, `small`, `explore`, `execute`, `plan` and the agent tool's names) or an earlier plugin took is left out and named. In print mode `--setting <name>_model=<id>` sets it for the run.

## Texts

`words` maps a language's English name (`portuguese`, `spanish`, `french`, `german`, `italian`) to lines `english<TAB>translation`, the format of `crates/words/src/`. They are added before the screen speaks, and a line the program has itself wins. The labels, headers, titles and refusals of `connectors` and `watches` are shown through them.

## Signatures

`signers` lists the schemes the plugin signs, such as `["hmac"]`. A connector whose entry names that `scheme` is signed by the plugin on every call: the program sends `sign` with `{"scheme", "method", "url", "user", "secret", "now_ms", "nonce"}` (the user and secret read from the variables the entry names, the time and a random nonce from the program) and puts the answer, a text, in the `Authorization` header. An error answer stops the call with its message. A connector whose scheme no plugin signs is never called.

## Gateways

`gateways` lists names of network doors the plugin opens for the program's daemon, such as `phones` or `webhooks`. The daemon starts the plugin and sends `gateway.open` with `{"name", "given"}` when the door is wanted, and `gateway.close` with `{"name"}` when it is not; the answer to `gateway.open` is an object the gateway's own contract defines. `phones` is given `{"agent": <port>}`, the daemon's port on `127.0.0.1`, and answers `{"port": <port>}`, the port phones reach; for each phone it connects to the agent port and sends `{"type": "phone", "key": "<the key the phone gave>"}` as its first line, then relays the phone's messages, one JSON object per line, both ways (`crates/remote/PROTOCOL.md`).

`webhooks` is opened while a watch with the `webhook` trigger is active and is asked again every 20 seconds, so `gateway.open` must answer at once and the same way when the door is already open; it is given `{"agent": <port>}` and answers `{"url": "https://..."}`, the public address the internet reaches, or an error saying what the person still has to do (a sign-in, a setup), which `/watch` shows and the next call asks again. A watch's address is `<url>/hooks/<watch>/<token>`. For each request to such an address the plugin connects to the agent port and sends one line, `{"type": "event", "watch", "token", "headers": [[name, value], ...], "body"}`, the body as text of at most 1 MB and at most 100 headers, and gets one line back: `{"type": "accepted"}` (answer 202) or `{"type": "error", "status", "text"}` (answer that status with the text). No key is needed: the daemon checks the watch's token, its signature when it has one, and how many runs it started in the last minute; the plugin never knows a secret. `gateway.close` takes the address down.
