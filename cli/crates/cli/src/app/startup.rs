use super::begin::{begin, shown};
use super::front::{front, opened};
use super::launching::{launchers, offered};
use super::phone::{Phone, Started};
use super::workspace::{Prepared, session};
use super::{Hub, Repl};
use builtin::hooks::{compaction, guardrails, prompted};
use builtin::project::{self, Found};
use builtin::signin::Signins;
use builtin::store::Store;
use builtin::tools::lsp::bundle::{Bundle, Bundled};
use builtin::tools::placed::Placed;
use builtin::tools::{connector, lsp};
use commands::App;
use commands::Host;
use harness::Parts;
use sdk::ports::{Environment, Http};
use sdk::{Instance, Provider, Tracer};
use std::io::IsTerminal;
use std::path::Path;
use std::sync::Arc;
use telemetry::Exporter;
use words::tr;

pub(crate) use super::machine::{home, platform, speak, stores};

pub type Providers = Vec<Arc<dyn Provider>>;

pub fn parts<'a>(
    providers: Vec<Instance<'a>>,
    services: &connector::Shared,
    host: &Host,
    (own, brought): (Found, &project::Brought),
    config: &json::Value,
    mode: &builtin::modes::Current,
) -> Parts<'a> {
    let trees = toolbox::tasks::repositories(Path::new(&host.home), Path::new(&host.root));
    let placed = Placed::new(&trees, mode.contained());
    let inside = mode.contained().inside();
    let mut tools = builtin::tools::all_in(&placed);
    let (search, searching) = builtin::tools::web_search::pair();
    tools.push(search);
    tools.extend(connector::tools(services));
    let (more, heard) = super::paired::paired(host, config, &placed);
    tools.extend(more);
    let (advisor, told) = builtin::tools::advisor::pair();
    tools.push(advisor);
    tools.extend(builtin::mail::tools(&host.home));
    tools.extend(project::tools(brought));
    let held = guardrails::checkouts(host.lent.files, &host.root);
    let mut reminded = builtin::hooks::reminders::all(&host.platform, held.clone());
    reminded.extend(heard);
    let heard = builtin::hooks::reminders::split(reminded);
    let user = host.env.var("HOME").unwrap_or_default();
    let guards = guardrails::held(held, config, (&user, &host.home), inside);
    let mut hooks = guards.hooks;
    hooks.push(guardrails::store(&host.home, &user, inside));
    let reviewed = toolbox::tasks::reviewed(Path::new(&host.home), Path::new(&host.root));
    let reviewed = reviewed.map(|path| path.to_string_lossy().into_owned());
    hooks.extend(reviewed.map(guardrails::publishing));
    if host.config.as_ref().is_some_and(super::sandbox::on) {
        hooks.push(guardrails::sandboxed());
    }
    hooks.extend(project::hooks(brought));
    hooks.push(searching);
    hooks.push(builtin::modes::judge(mode));
    hooks.splice(0..0, builtin::modes::told(mode));
    hooks.splice(0..0, told);
    hooks.splice(0..0, builtin::hooks::language::hooks());
    hooks.splice(0..0, builtin::hooks::widened::hooks());
    hooks.splice(0..0, builtin::hooks::system::hooks());
    hooks.splice(0..0, builtin::hooks::housed::hook(&host.root, &trees));
    hooks.insert(0, builtin::hooks::stopped::hook());
    hooks.extend(builtin::hooks::isolated::hooks());
    hooks.extend(heard);
    hooks.extend([prompted(), compaction()].into_iter().flatten());
    hooks.extend(super::machine::stored(&host.home));
    hooks.push(builtin::hooks::limit::hook());
    if let Some(veil) = veil(host, config) {
        hooks.extend(builtin::veil::hooks(veil));
    }
    hooks.extend(builtin::mail::hooks(&host.home));
    hooks.push(builtin::hooks::continued::hook());
    Parts {
        providers,
        tools,
        agents: project::agents(builtin::agents::all(), own.agents),
        skills: project::skills(builtin::skills::all(), own.skills),
        models: Some(Box::new(
            builtin::agents::choices::Choices::new(brought.tiers.clone())
                .with_roles(&brought.roles),
        )),
        agent_options: vec![builtin::hooks::isolated::option()],
        agent_about: Some(builtin::prompts::AGENT_ABOUT),
        hooks,
    }
}

pub(crate) fn veil(host: &Host, config: &json::Value) -> Option<builtin::veil::Veil> {
    let key = builtin::veil::key(host.lent.vault, host.random).ok()?;
    Some(builtin::veil::Veil::new(&key, config))
}

pub fn languages(parts: &mut Parts, servers: lsp::Servers, bundles: Vec<Bundle>) -> Bundled {
    let bundled = !bundles.is_empty();
    let languages = Bundled {
        servers,
        bundles,
        touched: Default::default(),
    };
    let diagnostics = builtin::hooks::reminders::diagnostics(&languages.servers, bundled);
    let touches = builtin::hooks::reminders::touches(&languages.touched, &languages.bundles);
    parts.tools.extend(lsp::tools(&languages.servers, bundled));
    let reminded = diagnostics.into_iter().chain(touches).collect();
    let hooks = builtin::hooks::reminders::split(reminded);
    parts.hooks.extend(hooks);
    languages
}

fn proxy_note(held: &[String], home: &str) -> Option<String> {
    let names = held.join(", ");
    let quoted: Vec<String> = held.iter().map(|name| format!("\"{name}\"")).collect();
    let quoted = quoted.join(", ");
    (!held.is_empty()).then(|| {
        if held.len() == 1 {
            tr!(
                "commands start without {} because its address holds a user and password; list {} under \"environment\" in {}/config.json to pass it",
                names,
                quoted,
                home
            )
        } else {
            tr!(
                "commands start without {} because their addresses hold a user and password; list {} under \"environment\" in {}/config.json to pass them",
                names,
                quoted,
                home
            )
        }
    })
}

pub fn tracer<'a>(
    store: &dyn Store,
    http: &'a dyn Http,
    env: &dyn Environment,
) -> Result<Option<Exporter<'a>>, String> {
    let telemetry = super::telemetry::settings(store.config()?.as_ref(), env)?;
    Ok(telemetry.map(|telemetry| Exporter::new(telemetry, http)))
}

pub(crate) type Everything<'a> = (Parts<'a>, Bundled, Vec<String>, Signins<'a>);

pub(crate) fn everything<'a>(
    (providers, brought): (Providers, &project::Brought),
    services: &connector::Shared,
    host: &'a Host<'a>,
    (config, folders): (&json::Value, &[String]),
    mode: &builtin::modes::Current,
) -> Result<Everything<'a>, String> {
    let signins = Signins::load(host.config.as_ref(), host.lent.vault, host.env)?;
    let providers = signins.instances(providers)?;
    let home = host.env.var("HOME").unwrap_or_default();
    let own = super::workspace::brought(&host.home, folders);
    let gathered = project::gathered(host.lent.files, &own, &home);
    let mut own = project::layered(project::offered(brought), gathered);
    let mut problems = std::mem::take(&mut own.problems);
    let mut parts = parts(providers, services, host, (own, brought), config, mode);
    super::trust::forgetful(&mut parts.hooks, folders);
    let servers = lsp::Servers::new(lsp::load(config)?).trusting(!folders.is_empty());
    let languages = languages(&mut parts, servers, lsp::bundle::carried());
    use builtin::hooks::reminders::{NAMES, REMINDERS, reminder_problems};
    problems.extend(reminder_problems(config.get(REMINDERS), &NAMES));
    if browser::enabled() {
        parts.tools.extend(browser::tools(None));
        browser::start();
    }
    Ok((parts, languages, problems, signins))
}

fn services(
    prepared: &Prepared,
    host: &Host,
    signers: Vec<Arc<dyn signing::Signer>>,
) -> Result<connector::Shared, String> {
    let person = super::machine::personal();
    if let Some(home) = super::machine::browser_home(person.as_ref(), &host.home) {
        browser::configure(home);
    }
    let services = connector::load(&prepared.config, host.env, host.lent.vault)?;
    Ok(connector::Shared::new(services).signed_by(signers))
}

pub(super) fn interactive() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

pub(super) fn loaded(mut problems: Vec<String>) -> Result<super::plugins::Loaded, String> {
    let mut loaded = super::plugins::added(Vec::new(), &home()?);
    problems.append(&mut loaded.problems);
    Ok(super::plugins::Loaded { problems, ..loaded })
}

fn trusting(
    ui: &crate::screen::Ui<ui::terminal::Out>,
    store: &dyn Store,
    (home, loaded): (&str, &super::plugins::Loaded),
    asking: bool,
) -> Result<Prepared, String> {
    let secrets = loaded.catalog.secrets();
    super::trust::prepared(ui, store, (home, &loaded.providers, &secrets), asking)
}

fn reached<'s>(
    screen: &'s crate::screen::Screen<ui::terminal::Out>,
    machine: &'s local::Machine,
    home: &str,
) -> (
    crate::screen::Announced<'s, ui::terminal::Out>,
    crate::screen::Reach<'s, ui::terminal::Out>,
) {
    let home = home.to_string();
    let reach = screen.reach(
        &machine.http,
        Box::new(move || {
            let config = stores(&home).0.config().ok().flatten();
            let section = config
                .as_ref()
                .and_then(|each| each.get(commands::mind::SECTION));
            commands::mind::runs(section)
        }),
    );
    (screen.announced(&machine.browser), reach)
}

pub(super) fn open(loaded: super::plugins::Loaded, started: Started) -> Result<(), String> {
    let terminal = interactive();
    let interactive = terminal || started == Started::Phone;
    let home = home()?;
    let (store, vault) = stores(&home);
    speak(&store);
    let ui = opened();
    let asking = terminal && started == Started::Terminal;
    let prepared = trusting(&ui, &store, (&home, &loaded), asking)?;
    let Prepared { root, passed, .. } = &prepared;
    let machine =
        Arc::new(local::Machine::new(passed.variables.clone()).confined(prepared.sandbox.clone()));
    let exporter = tracer(&store, &machine.http, &machine.env)?;
    let env = super::machine::unlent(&machine.env, &prepared);
    let screen = front(&ui, &machine, &home, &prepared);
    let launchers = launchers(&home, root, (machine.shell.grant(), &prepared.trail))?;
    let (browser, reach) = reached(&screen, &machine, &home);
    let host = Host {
        core: harness::Host {
            config: store.config()?,
            front: &screen,
            http: &reach,
            clock: &machine.clock,
            random: &machine.random,
            tracer: exporter.as_ref().map(|each| each as &dyn Tracer),
            platform: platform(),
            root: root.clone(),
            lent: harness::Lent {
                files: &machine.files,
                shell: &machine.shell,
                vault: vault.as_ref(),
                browser: &browser,
                callback: &machine.callback,
            },
        },
        env: &env,
        home,
    };
    let services = services(&prepared, &host, loaded.signers)?;
    let plugged = (loaded.providers, &loaded.brought);
    let opened = session(plugged, &services, &host, (&prepared, Some(&launchers)))?;
    screen.follow(opened.mode.index());
    screen.remember_in(opened.mode.always(), &host.home);
    let remote = Phone::new(&screen, &host.home, started);
    let shelf = super::plugins::Shelf::new(&host.home, loaded.plugged, loaded.sign_ins)
        .with_roles(loaded.brought.roles.clone())
        .trailed(&prepared.trail);
    let problems = [loaded.problems, opened.problems.clone()];
    let opened = opened.started(services, loaded.catalog);
    let voice = screen.voice(&host.home);
    crate::mind::begin(Path::new(&host.home));
    let mut app = App::new(&screen, &host, (&Hub, &remote, &shelf), opened, interactive);
    app.voice = &voice;
    let problems = offered(&mut app, &launchers.1, (&prepared, problems));
    let notes = shown(started, proxy_note(&passed.held, &host.home), problems);
    begin(
        Repl::new(ui, &screen, app),
        (started, !prepared.folders.is_empty()),
        &remote,
        (&host.root, notes),
    )
}

#[cfg(test)]
mod tests;
