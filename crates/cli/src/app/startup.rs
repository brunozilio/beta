use super::begin::{begin, shown};
use super::front::{front, opened};
use super::launcher::{self, Detacher};
use super::phone::{self, Phone, Started};
use super::workspace::{Prepared, session};
use super::{Hub, Repl};
use crate::screen::Announced;
use builtin::hooks::{compaction, guardrails, prompted};
use builtin::project::{self, Found};
use builtin::signin::Signins;
use builtin::store::Store;
use builtin::tools::lsp::bundle::{Bundle, Bundled};
use builtin::tools::{connector, lsp};
use commands::App;
use commands::Host;
use harness::Parts;
use sdk::ports::{Environment, Http};
use sdk::{Instance, Provider, Tracer};
use std::env;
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
    let mut tools = builtin::tools::all();
    let (search, searching) = builtin::tools::web_search::pair();
    tools.push(search);
    tools.extend(connector::tools(services));
    let (more, heard) = super::paired::paired(host, config);
    tools.extend(more);
    let (advisor, told) = builtin::tools::advisor::pair();
    tools.push(advisor);
    tools.extend(builtin::mail::tools(&host.home));
    tools.extend(project::tools(brought));
    let held = guardrails::checkouts(host.lent.files, &host.root);
    let mut reminded = builtin::hooks::reminders::all(&host.platform, held.clone());
    reminded.extend(heard);
    let heard = builtin::hooks::reminders::split(reminded);
    let guards = guardrails::all(held, config, &host.env.var("HOME").unwrap_or_default());
    let mut hooks = guards.hooks;
    hooks.extend(project::hooks(brought));
    hooks.push(searching);
    hooks.push(builtin::modes::judge(mode));
    hooks.splice(0..0, builtin::modes::told(mode));
    hooks.splice(0..0, told);
    hooks.splice(0..0, builtin::hooks::language::hooks());
    hooks.splice(0..0, builtin::hooks::widened::hooks());
    hooks.splice(0..0, builtin::hooks::system::hooks());
    hooks.insert(0, builtin::hooks::stopped::hook());
    hooks.extend(builtin::hooks::isolated::hooks());
    hooks.extend(heard);
    hooks.extend([prompted(), compaction()].into_iter().flatten());
    hooks.extend(builtin::store::hooks(&host.home));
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

fn veil(host: &Host, config: &json::Value) -> Option<builtin::veil::Veil> {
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
    let gathered = project::gathered(host.lent.files, folders, &home);
    let mut own = project::layered(project::offered(brought), gathered);
    let mut problems = std::mem::take(&mut own.problems);
    let mut parts = parts(providers, services, host, (own, brought), config, mode);
    super::trust::forgetful(&mut parts.hooks, folders);
    let servers = lsp::Servers::new(lsp::load(config)?);
    let languages = languages(&mut parts, servers, lsp::bundle::carried());
    use builtin::hooks::reminders::{NAMES, REMINDERS, reminder_problems};
    problems.extend(reminder_problems(config.get(REMINDERS), &NAMES));
    if browser::enabled() {
        parts.tools.extend(browser::tools(None));
        browser::start();
    }
    Ok((parts, languages, problems, signins))
}

pub fn run(providers: Providers) -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Some(wanted) = crate::git::asked(&args)? {
        return crate::git::run(&wanted);
    }
    if let Some(asked) = crate::mail::asked(&args)? {
        return crate::mail::run(&asked);
    }
    if let Some(asked) = crate::installing::asked(&args)? {
        return crate::installing::run(&asked);
    }
    if let Some(provider) = crate::signin::asked(&args)? {
        return crate::signin::run(&provider);
    }
    if let Some(asked) = crate::print::asked(&args)? {
        return crate::print::run(super::plugins::added(providers, &home()?), &asked);
    }
    match phone::started() {
        Started::Daemon => phone::daemon(&home()?),
        started => open(super::plugins::added(providers, &home()?), started),
    }
}

fn detacher(home: &str, root: &str) -> Result<Detacher, String> {
    Ok(Detacher {
        program: program()?,
        home: home.to_string(),
        root: root.to_string(),
        environment: launcher::inherited(),
    })
}

fn program() -> Result<String, String> {
    let path = env::current_exe().map_err(|error| {
        format!("cannot find this program to start a background agent: {error}")
    })?;
    Ok(path.to_string_lossy().into_owned())
}

fn services(
    prepared: &Prepared,
    host: &Host,
    signers: Vec<Arc<dyn signing::Signer>>,
) -> Result<connector::Shared, String> {
    browser::configure(Path::new(&host.home));
    let services = connector::load(&prepared.config, host.env, host.lent.vault)?;
    Ok(connector::Shared::new(services).signed_by(signers))
}

fn open(loaded: super::plugins::Loaded, started: Started) -> Result<(), String> {
    let terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let interactive = terminal || started == Started::Phone;
    let home = home()?;
    let (store, vault) = stores(&home);
    speak(&store);
    let ui = opened();
    let asking = terminal && started == Started::Terminal;
    let secrets = loaded.catalog.secrets();
    let prepared =
        super::trust::prepared(&ui, &store, (&home, &loaded.providers, &secrets), asking)?;
    let Prepared { root, passed, .. } = &prepared;
    let machine = Arc::new(local::Machine::new(passed.variables.clone()));
    let exporter = tracer(&store, &machine.http, &machine.env)?;
    let screen = front(&ui, &machine, &home, root);
    let detacher: Arc<dyn builtin::background::Launcher> = Arc::new(detacher(&home, root)?);
    let browser = Announced {
        real: &machine.browser,
        screen: &screen,
    };
    let host = Host {
        core: harness::Host {
            config: store.config()?,
            front: &screen,
            http: &machine.http,
            clock: &machine.clock,
            random: &machine.random,
            tracer: exporter.as_ref().map(|each| each as &dyn Tracer),
            platform: platform(),
            root: root.clone(),
            lent: harness::Lent {
                files: &machine.files,
                shell: &machine.shell,
                vault: &vault,
                browser: &browser,
                callback: &machine.callback,
            },
        },
        env: &machine.env,
        home,
    };
    let services = services(&prepared, &host, loaded.signers)?;
    let plugged = (loaded.providers, &loaded.brought);
    let opened = session(plugged, &services, &host, (&prepared, Some(detacher)))?;
    screen.follow(opened.mode.index());
    screen.remember_in(opened.mode.always(), &host.home);
    let remote = Phone::new(&screen, &host.home, started);
    let shelf = super::plugins::Shelf::new(&host.home, loaded.plugged, loaded.sign_ins)
        .with_roles(loaded.brought.roles.clone());
    let problems = opened.problems.clone();
    let opened = opened.started(services, loaded.catalog);
    let app = App::new(&screen, &host, (&Hub, &remote, &shelf), opened, interactive);
    let problems = [prepared.problems.clone(), loaded.problems, problems].concat();
    let notes = shown(started, proxy_note(&passed.held, &host.home), problems);
    let trusted = !prepared.folders.is_empty();
    begin(
        Repl::new(ui, &screen, app),
        (started, trusted),
        &remote,
        (&host.root, notes),
    )
}

#[cfg(test)]
mod tests;
