# Plugins

What clients may not want in the program lives outside it, in a repository of its own, and is installed as a plugin:
a separate program the harness runs and speaks to in JSON lines over its standard input and output (`crates/plugin/PROTOCOL.md`).
`crates/plugin` holds both sides, over the core crate `wire`:
`wire::peer` (requests in both directions, a request made while answering another carries `within`, so the plugin reaches the ports lent to that one call; a `Party` names the other side in its errors), `wire::codec` (every `sdk` type that crosses, `Wire`), `manifest` (`plugin.toml`: `name`, `version`, `description`, `command`), `host::open` (the `describe` handshake, ten seconds at most, protocol 1) and `wire::provider::Remote`, an `sdk::Provider` that forwards each call and serves what its `Lend` lends (the plugin's `http`, `clock`, `random`, `browser` and `callback` from the call's `Ctx`, `plugin::provider::lent`);
the plugin keeps each stream's `State` and the program's handle releases it when dropped.
A plugin links the crate and calls `plugin::guest::serve` with an `Offer`:
its providers, the services `/tools` connects and the watches `/watch` offers (`connectors` and `watches`, data the commands parse in `views/connectors/catalog/`), the signature schemes it signs (`signers`, a `signing::Signer`, the trait and its `Signing` in the leaf crate `crates/signing`, the program reaches with `sign`, `plugin::signer::Remote`), the sign-in of each provider that has one (`sign_ins`, a provider id and a `plugin::provider::SignIn` function, which the program calls with the `sign_in` method through `plugin::provider::Signs` and reaches from `/provider` through `commands::Plugins::sign_in`), the model of each tier of its providers (`tiers`, `[provider, tier, model]`, which `builtin::agents::choices::Choices` picks from when the person chose none) and its texts in other languages (`words`, added with `words::add` before the screen speaks) its workflows (`workflows`, see Workflows in Core) and its skills and agents (`skills` and `agents`, each a `plugin::written::Written`: a name and the whole document in the format of a repository's `.agents/` files, which `builtin::project::offered` reads after the built-in ones, a taken name left out and named, and which a repository's or the person's skill or agent of the same name replaces, `project::layered`), and the tools, hooks and model roles it lends every session (`tools`, any `sdk::Tool`, declared by `plugin::tool::Declared` and called through `plugin::tool::Remote` with `tool.run`; `hooks`, any `sdk::Hook` on `SessionStart`, `SessionEnd`, `PreToolUse`, `PostToolUse`, `Stop` or an event of its own, called through `plugin::hook::Remote` with `hook.run`, whose answer carries `context`, `show`, `block`, `confirm`, `allow` and `run` (`plugin::hook::work`: up to eight `Work::Message` or `Work::Tool`, never an agent, `messages` or `update`; the core runs a tool asked for during a turn through the gate, where the guardrails, the mode and every other hook judge it as they judge the model's own call); `models`, a `plugin::model::Model` each, a role the person picks a model for with `/model <role> <id>`, kept as `<role>_model`, its effort as `<role>_effort`, and picked by `Choices::with_roles`).
On the plugin's side `plugin::guest` runs each with a `ToolCtx` whose ports reach the program (`plugin::reach::Reach`):
`files.read`, `exists` and `list` of absolute paths inside the call's root, `front.ask`, `front.attended`, `clock.now_ms` and `random.uuid`, answered by `plugin::lend` from the call's own ports;
writing a file, running a command or reading a secret is refused, and a hook's `Core` reaches nothing:
what it wants run it asks for in its answer's `run`. `cli::app::plugins::lent` adds them to `project::Brought` (a tool name the program or an earlier plugin has, a hook name an earlier plugin took or a role the program has, `choices::BUILT_IN`, is left out and named), `project::tools` and `project::hooks` hand each session its own copy after the program's guardrails, and `commands::Plugins::models` gives `/model` the roles.
`local::plugin::start` runs a plugin's program in its own folder with no environment variables and its standard error in `plugin.log`;
`cli::app::plugins` finds `~/.<name>/plugins/*/plugin.toml` at start, adds what each offers after the built-in providers (a provider id, a service, a watch or a scheme already taken is left out and named, and so is a service the catalog refuses), gives the services' signers to `connector::Shared` and the catalog to `commands::App`, and starts them in the watch daemon too, for its signers, names a plugin that fails on the standard error when a session opens (`print::warn`) and implements `commands::Plugins` for `/plugins` (list, `install <folder>`, which copies the folder's files after reading its manifest, `install <owner/repo>[/plugin][@tag]` (the plugin named when the repository holds several, as this one) or an `https://` git address, `update <name>` and `remove <name>`; effective at the next start), which `<name> plugins list|install|update|remove` (`crates/cli/src/installing/`) also runs without opening a session, `list` starting each plugin to name what it offers or why it failed.
Installing from a repository is `cli::app::plugins::fetch`: `source.rs` checks the spec (owner and repository names, a tag of letters, digits, `-`, `_`, `.` and `+`, an `https://` address without a user, `.` or `..`), `release.rs` reads the GitHub release of the tag or the latest through the `Http` port and picks `<name>-<platform>.tar.gz`, the named plugin's when the source names one (`linux-x64`, `linux-arm64`, `darwin-x64`, `darwin-arm64`) and `checksums.txt` among the assets the repository itself serves, `archive.rs` downloads both with `curl` (HTTPS only, redirects too, 500 MB at most), checks the SHA-256, lists the archive with `tar -tzf` and takes only plain files at its root, each once, unpacks it into a temporary folder and refuses anything but regular files, and `built.rs`, when no archive fits, clones the repository at the tag into `<home>/cache/plugins/` and runs `make compile PLUGINS=<home>/plugins` there, or `make plugin-<plugin>` for a named one, when `cargo` answers, saying what to install otherwise;
each program runs with its arguments as given (`fetch::ran`), never through a shell.
The source is kept as `source` in the plugin's folder for `update`, which takes the latest release of the same place.
A plugin may also open gateways (`gateways`, `plugin::gateway::Gateway`):
network doors the daemon asks for, such as `webhooks`.
Nothing outside `plugins/` names a plugin.

Every team that comes with the program is a crate of `native/` built the same way:
`agents/<name>.md` and `skills/<name>/SKILL.md` hold the texts, `src/team.rs` lists them (`plugin::agents!`, `plugin::skills!`), `offer()` in `src/lib.rs` answers a `plugin::guest::Offer`, with whatever else the team brings, and one line in `TEAMS` (`crates/cli/src/app/plugins/native.rs`) joins it at every start.
There are two: `development-workflow`, below, and `agency` (marketing: fourteen agents across content, creative and paid media and their skills).
The AI providers ship inside the program too, from the core (`core/crates/providers`):
`cli::app::plugins::native::provided` takes `providers::all()`, with each sign-in (`Signs::here`) and tier.
A plugin once installed under one of those names is ignored (`native::within`), and installing one again says it already comes with the program.

`words` (`crates/words`) holds the interface texts, with no dependency and no state beyond the interface language:
`tr!("English")` and `tr!("{} of {}", a, b)`, holes in order or numbered `{0}` so a translation can reorder them;
`drawn!("English")` marks a text written in one place and translated in another when it is shown, as those of the sign-in page (`crates/web/src/wording.rs`);
`translate(text)` translates a whole text written elsewhere (a note, an error, a problem found at start, a label from the domain) by exact match or by a template whose `{}` holes take the rest, each value taken translated in turn up to three levels deep, so a wrapped error is translated inside too, a template needing four letters of its own and no two holes side by side;
`words::choose` picks the language from the `language` setting by its English name, its own name or its code (`Portuguese`, `português`, `pt-BR`, `Español`, `fr`, `Deutsch`, `italiano`), and English for any other, so a text a catalog lacks shows in English;
`words::add` takes a plugin's texts, never replacing the program's.
The catalogs are `crates/words/src/<language>/<area>.tsv` (`languages.rs` lists Portuguese, Spanish, French, German and Italian and the areas), one `english<TAB>translation` per line, escapes `\n`, `\t`, `\\`;
the eight areas are the interface ones, which follow the crates (`commands_services`, `commands_views`, `cli`, `board`), and the `core_*` ones (`core_board`, `core_harness`, `core_domain`, `core_adapters`), which hold what the core, the domain and the adapters write, each English line exactly a literal of their sources with its holes written `{}`;
`tests/words.rs` reads every `tr!` and `drawn!` literal in `commands`, `cli`, `web` and `src/modes` and fails on a language missing one, on a line nothing shows, and on a `core_*` line the sources no longer write (the core's `harness`, `runtime`, `telemetry` and `machine`, read through `rules::root()`, and this repository's adapters, `cli`, `commands` and `src/`) or another language lacks, and `words` fails on a catalog line it cannot parse or an English text translated two ways;
everything sent to a model, a service or a file stays English.
A page speaks each person's own language, never the program's:
`tr_in(language, text)` is the exact line and `translate_in(language, text)` the templates, where a hole of a single word (a name) is kept as it is;
`area(language, "board")` gives the texts of the board's page, which no template is made of.

`sys` is the core's: the brand (the name in `brand.toml`, `home`, `variable`, `coauthor`, `email`, `trailer`, see Brand) and `calendar::civil_from_days`.
`toolbox` (`crates/toolbox`, on `json` and `sys` alone) is this repository's small text toolbox every layer above the leaves may share, with no state beyond the program name:
the brand's helpers (`brand.rs`: `title`, the unbranded `FOLDER` and `folder`, `fill` and `filled`), stripping ANSI sequences and making a text harmless to a terminal (`ansi.rs`), the line diff behind `Edit` and `Write` (`diff.rs`), the civil calendar (`calendar.rs`: days from a date, an ISO instant in seconds, a moment said as `Dec 10 at 10pm`), the number formats any front shows the same way (`figures.rs`: token counts, plurals, percentages), used by `commands` and `cli`,
and the check of a page written by a model before it is kept or shown (`preview.rs`: 200,000 bytes at most and none of the tags that run, load, send or leave, `script`, `link`, `meta`, `iframe`, `form` and the like; `without_meta` takes the whole `meta` tags out first where a full document is expected),
and a screen drawn with the person (`drawing.rs`: a page with a `{{Name}}` for each of up to 6 decisions, 1 to 3 options each, one alone being already picked; `read` takes the `meta` tags out, since a model asked for a whole page writes them and `preview.js` sets its own, then checks it, the pieces and the page of every mix of picks, its size before it is put together; an option is cleaned as if inside an `svg`, and when any tag was taken out every mix is checked as it was written too, so a `meta` that would show as text refuses the drawing instead of vanishing from it, `composed` puts the picks in their places), which the `DrawScreen` tool and the board both read.

`src/` is the domain (`builtin`): the implementations of the `sdk`, with no screen, no terminal and no machine access. It has one folder per concern and no loose file besides `lib.rs`:

| Folder | Holds |
|---|---|
| `agents/`, `skills/`, `modes/`, `styles/` | the agents, skills, permission modes and output styles |
| `hooks/` | guardrails and reminders |
| `store/` | `JsonFiles`, the `Store` the program uses: `config.json` and `sessions/<id>.jsonl` with `<id>.title`, `<id>.usage` and `<id>.owner` under the home folder, `JsonVault`, the `Vault` that keeps sign-ins in `grants.json` beside it, both over the `Files` port; the only place that names those files. A write of `config.json`, `grants.json` or a conversation holds `<file>.lock` (`lock.rs`: each session appends its token, the first one not freed owns it, and a lock older than 30 seconds is taken over by appending `free <token>` for that token alone, never by removing the file, so two sessions breaking it together still run one at a time). A conversation belongs to the process that last resumed it (`owned.rs`: `JsonFiles::claim`, which `commands::resumed` calls before it loads, writes that process's token to `<id>.owner`; `append` and `rewrite` check it under the lock, the first save claiming a conversation nobody owns), so a session whose conversation was resumed elsewhere stops saving it and says to carry on there or take it back with `/resume <id>` |
| `project/` | what a workspace brings in its own `.agents/`: skills (`.agents/skills/<name>/SKILL.md`, the open Agent Skills format of agentskills.io: a subfolder without `SKILL.md` is no skill, the name matches the folder and is 1 to 64 lowercase letters or digits with single hyphens between them, `description` 1 to 1024 characters, `license`, `compatibility` and `metadata` accepted and not used, `allowed-tools` read by `allowed.rs` (entries split by spaces or commas outside parentheses; Claude Code's names map to the harness's, `Bash` to `Bash` and `Bash`, `Read` to `Read`, `Edit` and `MultiEdit` to `Edit`, `Write` to `Write`, `Grep` to `Grep`, `Glob` and `LS` to `Glob`, any other name taken as a tool name; `Bash(git log:*)` or `Bash(git log *)` allows one plain command starting with those words and `Bash(npm test)` that command alone, cut by the `secrets` lexer so a pipe, list, redirection or substitution never matches; `Edit(./docs/**)` allows a call whose every path is under the workspace and matches the glob; an entry without its `)` skips the skill), `user-invocable: false` keeping it out of the menus and the `/` commands; a skill whose folder holds other files ends with a note naming that folder, which relative paths start from) and agents (`.agents/agents/<name>.md`: `tools`, `tier`, `effort`, `read_only`, and `model` (a model of any connected provider, which replaces the tier), `skills` (the only skills it may load) and `subagents` (the agents it may hand work to), as `Agent::model`, `skills` and `subagents`), read at start by a small frontmatter reader (`frontmatter.rs`: `key: value`, quoted values, lists, folded text; unknown keys ignored), each replacing the built-in of the same name in place or added after them; a broken file is skipped and named at start; `copy` writes built-ins there in the same format (`/skills copy <names>`, the names required; a plugin's skill or agent is copied from the plugin's own files, already in this format), never over a file that exists; `gathered` reads them from the workspace and each of its repositories, the workspace winning on a name, and the person's own skills from `~/.agents/skills/` (`personal`, through the `HOME` the `Environment` port gives), which any repository's skill of the same name replaces. `settings.rs` reads each repository's `.agents/settings.json` and `.agents/settings.local.json` (the workspace and each checkout under it, submodules included), keeps only `connectors`, `hooks`, `environment`, `lsp` and `worktree_exceptions` (naming any other key as ignored: model, effort and sign-ins stay personal), lays the local file over the team's, sets each hook's `folder` to the repository and turns each worktree exception into its `folder` and `pattern`, and `layered` lays them over the user's configuration, the workspace over its repositories (connectors by name, `lsp` by language, hooks and environment added up) |
| `memory/` | the agent's memory of a workspace: its folder, its texts, its switch (see Core) |
| `prompts/` | every text the core says to a model or to the person on its own: compaction (`SUMMARIZER`, `SUMMARIZE`, `CONTINUES`, `FULL`, `OVERFLOWED`, used by the `compaction` hook), side questions, forks, the small-model tasks, the advisor, the fetched page and the language note, each read by the hook, tool or command that says it; the core takes none of them |
| `tools/` | the tools; `tools/connector/` holds the ones that reach a service over MCP or REST |
| `mail/` | the letters and badges sessions sharing a home exchange (`builtin::mail`) (see Core) |
| `metrics/` | what `/metrics` adds up from the saved sessions (`builtin::metrics`) |
| `signin/` | the providers' sign-ins and their instances (`builtin::signin::Signins`) |
| `veil/` | the hooks that keep credentials and personal data from the model (see Core) |
| `watches/` | the watches the daemon runs (see Core) |
| `workflows/` | the workflows a workspace or the person brings, their run ledger and the line that starts the engine's runner (see Core) |

`crates/commands` holds the slash commands and what they open, with no terminal and no machine access:
they speak to the `Console` port (`src/console.rs`) in plain data (texts, choices, label and value fields, menu entries, a `Meter` for the context gauge), reach the browser extension through the `Extension` port (`src/extension.rs`) and read environment variables, settings and sign-ins only through the `Host` ports (`env`, `store`, `vault`), so any front can reuse them by implementing those two traits:

| Path | Holds |
|---|---|
| `src/console.rs` | the `Console` port: notices, dialogs, tabs, slider, fields panel, opening a file in the person's editor and a folder (`edit`, `reveal`, refused by default), context gauge (a `Meter`: title, window, buffer and labelled slices), menus, and running a turn (`working`) while the front keeps taking input |
| `src/plugins.rs` | the `Plugins` port: the installed plugins with what each offers or why it failed, installing one from a folder and removing one |
| `src/extension.rs` | the `Extension` port: the browser extension's state as plain data (`Overview`, `Chromium`), disconnecting and reconnecting, the installed browsers, opening one on its extensions page, copying the folder path and capturing the answer a page gets (`Catch`), for a sign-in |
| `src/app.rs`, `src/turn.rs` | `App`, what every command is handed, and one turn, a compaction or a side question |
| `src/slash/` | one slash command per file, only its name, description and a call into a view; `registry.rs` lists them, `menu.rs` builds the menus |
| `src/views/` | what a command opens: one file per view, a folder when it needs more than one |

`Console::menu` hands the front the `/` commands with their arguments and `Console::mentions` the agents other than the main one and the skills, which the page's dock offers.

A line that starts with `!` runs in the shell (`commands::slash::handle`, `App::shell`, `commands::shell::run`, the core taking no part: the command and its output wait in `builtin::hooks::shelled::Shelled`, whose `UserPromptSubmit` hook hands them to the next message and whose `SessionStart` hook forgets them on `/clear`) inside `Console::working`:
while it runs, `Shell::run_watched` hands what it printed so far to a `Watch` about every 100 ms, which the session shows as `Show::Running`;
the output is kept as a terminal would show it (`toolbox::ansi::as_shown`: no colour codes, each line what its last carriage return left), for the person and for the model, and reaches the front as a tool result does (`Show::Result` named `!`);
an interruption stops it (the `Watch` kills its process group when the front is cancelled) and what it printed is kept, followed by `(interrupted)`;
it is killed after two minutes otherwise. The agent's `Bash` runs through the same `Shell::run_watched`, its `Watch` asking `Front::cancelled`, so an interruption kills its process group too and the model gets what it printed in an error saying the person interrupted it.
With `/suggest on`, `App::shell` asks for the next suggestion after each command, and `side::suggest` shows the suggester the commands run since the last message (`ran`, each cut to 1,500 characters) after the conversation, so the small model may answer `!` and a command.

The agent changes the program's own settings with `RunSlashCommand` (`src/tools/run_command.rs`):
it asks for one of the slash commands in `COMMANDS` (`/tools`, `/provider`, `/model`, `/advisor`, `/style`, `/config`, `/plugins`, `/lsp`, `/watch`, `/skills`, `/add-dir`), anything else refused, and the call goes through the gate like any other that is neither read-only nor an edit, so it asks in the default and accept-edits modes, each command by its own text, since "always allow" never covers it (`modes::always`);
a `/tools add` that hands a token variable to an address asks the person again, naming both, before anything is sent (`slash/consent.rs`).
It refuses when no one is attending, since a command may open a form or a browser sign-in.
An approved command waits in the `Queue` the tool shares with `App` (`commands`);
when the turn ends, uninterrupted and without an error, `App::asked` (`crates/commands/src/asked.rs`) runs each through `slash::by_agent` in the person's session and sends their outcomes back as the next message, with a note that it is not the person speaking, at most five rounds in a row.
A turn that ends otherwise drops the queue. A `-p` run without JSON lines as input does not offer the tool.

A message with images (`Console::pictures`, a `Picture` each) carries them to the model as image blocks after its text (`Session::send_with`), and `crates/commands/src/pasted.rs` keeps each one in the workspace at `.agents/pasted/<time>-<n>.<ext>` through the `Files` port (writing `.agents/.gitignore` with `IGNORED` only when it is missing, never over a file that exists, `guardrails::keep_out_of_git`), naming the paths in a note with the message, so an image can be read again or attached to a task with `ConnectorAttach`.

`crates/cli` is the program: the only place that assembles the crates and starts sessions, the daemon and the site:

| Folder | Holds |
|---|---|
| `src/app/` | the words the program takes (`dispatch.rs`), what a session is opened with (`startup.rs`, `workspace.rs`, `trust.rs`, `machine.rs`), the plugins (`plugins/`), `Hub` (`extension.rs`), the `Extension` over the `browser` crate, and the daemon's assembly (`serving.rs`) |
| `src/assembled.rs` | the session and the plugins' shelf a `commands::App` is built with |
| `src/served/` | the site and the board in the daemon, with the ports they ask for (people, directory, company sign-in, browsers, gauges, updates) |
| `src/service/`, `src/watching/`, `src/flows/` | the `daemon` verb, the watches the daemon runs, and the workflows |
| `src/access/`, `src/cloud/`, `src/installing/`, `src/mail/`, `src/signin/`, `src/updating/` | one verb each |
| `src/trail.rs` | what a session and the program's commands leave in the audit |
| `src/print/` | print mode (`-p`, `--agent <name>` handing the prompt to that agent): its arguments (`args.rs`), the `Printer`, the program's one front, that writes text or JSON lines to stdout and, with `--input-format jsonl`, asks its approvals and questions over them (`front.rs`, `talk.rs`) and is the JSON lines `Console` of a `commands::App` (`console.rs`, its dialogs in `dialog.rs` and `filling.rs`, the context gauge in `gauge.rs`, the time zone in `zone.rs`), the lines read from stdin (`inbox.rs`), the one-shot turns with their result lines (`turn.rs`), and with jsonl input the assembly (`assembly.rs`) and the loop that hands each line to `commands::handle` (`board.rs`) |
| `tests/end_to_end/` | the scripted `mock` provider and the end-to-end tests, by subject |

A new concern gets its own folder; a file never grows a second responsibility to avoid creating one.

Extension points, each one file implementing one trait plus one line in the registry:

| To add | Implement | In |
|---|---|---|
| Tool | `sdk::Tool` | `src/tools/`; a service reached over MCP or REST is a connector in `src/tools/connector/`, added by configuration |
| Agent | `sdk::Agent` | `src/agents/` |
| Skill | `sdk::Skill` | `src/skills/` |
| Permission mode | its name and instructions as the channel's own `modes::Mode`, its decision as a `judged` function the `mode` hook calls | `src/modes/` |
| Output style | `sdk::Style` | `src/styles/` |
| Guardrail | a `check` or `confirm` turned into a `PreToolUse` hook by `Guard` | `src/hooks/guardrails/` |
| Reminder | hooks (`sdk::Hook`) made by a `Group` (`hooks/reminders/hooked.rs`) | `src/hooks/reminders/` |
| Slash command | `commands::Command` | `crates/commands/src/slash/`, listed in `registry.rs` |
| AI provider | `sdk::Provider` | a plugin in its own repository (see Plugins) |

A team adds or replaces a skill or an agent without code, with a file in its repository's `.agents/skills/<name>/SKILL.md` or `.agents/agents/<name>.md` (`src/project/`);
`Agent` and `Skill` return borrowed text for that reason.

The development workflow is native: `native/development-workflow/` (the package `development-workflow`, whose CLAUDE.md describes the flow: its skills, `/init` among them, which lays out a repository's `.agents/` folder, its agents, its model role, its tools, its hook, its connectors, signer and watch, the board `<name> web` opens and the review Action, `action.yml` at the repository's root) is compiled into the program.
`development_workflow::offer()` hands it over as a `plugin::guest::Offer`, and `cli::app::plugins::native` joins it at every start, in the program's own process and before the installed plugins:
its texts with `words::add`, its services and watch into the catalog, its signer, and its skills, agents, tools, hooks and model role into `project::Brought`, so a plugin can take none of its names.
Only `cli` depends on it (its layer in `tests/architecture.rs`), and like the domain it never reaches the machine (`DOMAIN_RULES`).
The main agent and plan mode still name no agent or skill: they load an offered skill that covers the request and hand a step to an offered agent that fits it.
Its board is the web of the program, in the crate `crates/board`, which `<name> web` and `<name> server` open (`crates/cli/src/served/`);
the page of any other plugin, which `/web` opens, goes to the `Keeper` (`crates/cli/src/app/plugins/page.rs`), which keeps its log, pid and address in `<home>/pages/<plugin>/`.
When the daemon starts, `retire_board` stops the board an older version left running as a program of its own and removes that program and its folder.

`run-and-check` runs the tests and then the change itself where a person or a program meets it, tries one thing around it and ends with PASS, FAIL, BLOCKED or SKIP;
`stop-slop` (`src/skills/stop_slop.rs`) writes or revises prose (stories, specs, pull requests, READMEs) without the predictable patterns of machine-written text, keeping every fact, caveat and condition.

A scripted test scenario is an entry in `SCENARIOS` in `crates/cli/tests/end_to_end/mock/scenarios.rs`.
