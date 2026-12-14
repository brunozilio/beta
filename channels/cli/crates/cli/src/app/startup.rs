use super::begin::{begin, shown};
use super::front::{front, opened};
use super::launcher::{self, Detacher};
use super::phone::{self, Phone, Started};
use super::workspace::{Prepared, session};
use super::{Hub, Repl};
use crate::screen::Announced;
use builtin::hooks::{compaction, guardrails, prompted};
use builtin::project::{self, Found};
use builtin::tools::lsp::bundle::{Bundle, Bundled};
use builtin::tools::{connector, lsp};
use commands::App;
use harness::{Host, Parts};
use sdk::ports::{Environment, Http, Store};
use sdk::{Platform, Provider, Tracer};
use std::env;
use std::io::IsTerminal;
use std::path::Path;
use std::sync::Arc;
use sys::tr;
use telemetry::Exporter;

pub(crate) fn home() -> Result<String, String> {
    let variable = remote::process::home_variable();
    if let Ok(chosen) = env::var(&variable) {
        return Ok(chosen);
    }
    let home = env::var("HOME")
        .map_err(|_| format!("set HOME or {variable} to choose where the settings live"))?;
    Ok(format!("{home}/{}", sys::brand::home()))
}

pub type Providers = Vec<Arc<dyn Provider>>;

pub fn parts(
    providers: Providers,
    services: &connector::Shared,
    host: &Host,
    own: Found,
    config: &json::Value,
    mode: &builtin::modes::Current,
) -> Parts {
    let mut tools = builtin::tools::all();
    tools.extend(connector::tools(services));
    let (more, heard) = super::paired::paired(host, config);
    tools.extend(more);
    let (advisor, told) = builtin::tools::advisor::pair();
    tools.push(advisor);
    let held = guardrails::checkouts(host.files, &host.root);
    let mut reminded = builtin::hooks::reminders::all(&host.platform, held.clone());
    reminded.extend(heard);
    let heard = builtin::hooks::reminders::split(reminded);
    let guards = guardrails::all(held, config, &host.env.var("HOME").unwrap_or_default());
    let mut hooks = guards.hooks;
    hooks.push(builtin::modes::judge(mode));
    hooks.splice(0..0, builtin::modes::told(mode));
    hooks.splice(0..0, told);
    hooks.splice(0..0, builtin::hooks::language::hooks());
    hooks.extend(heard);
    hooks.extend([prompted(), compaction()].into_iter().flatten());
    hooks.extend(builtin::store::hooks(&host.home, harness::notes::TURNS));
    if let Some(veil) = veil(host, config) {
        hooks.extend(builtin::veil::hooks(veil));
    }
    Parts {
        providers,
        tools,
        agents: project::agents(builtin::agents::all(), own.agents),
        skills: project::skills(builtin::skills::all(), own.skills),
        styles: builtin::styles::all(),
        models: Some(Box::new(builtin::agents::choices::Choices)),
        hooks,
    }
}

fn veil(host: &Host, config: &json::Value) -> Option<builtin::veil::Veil> {
    let key = builtin::veil::key(host.vault, host.random).ok()?;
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
    let telemetry = telemetry::settings(store.config()?.as_ref(), env)?;
    Ok(telemetry.map(|telemetry| Exporter::new(telemetry, http)))
}

pub(crate) fn everything(
    (providers, brought): (Providers, &project::Brought),
    services: &connector::Shared,
    host: &Host,
    (config, folders): (&json::Value, &[String]),
    mode: &builtin::modes::Current,
) -> Result<(Parts, Bundled, Vec<String>), String> {
    let home = host.env.var("HOME").unwrap_or_default();
    let gathered = project::gathered(host.files, folders, &home);
    let mut own = project::layered(project::offered(brought), gathered);
    let mut problems = std::mem::take(&mut own.problems);
    let mut parts = parts(providers, services, host, own, config, mode);
    let servers = lsp::Servers::new(lsp::load(config)?);
    let languages = languages(&mut parts, servers, lsp::bundle::carried());
    use builtin::hooks::reminders::{NAMES, REMINDERS, reminder_problems};
    problems.extend(reminder_problems(config.get(REMINDERS), &NAMES));
    if browser::enabled() {
        parts.tools.extend(browser::tools(None));
        browser::start();
    }
    Ok((parts, languages, problems))
}

pub fn run(providers: Providers) -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Some(wanted) = crate::git::asked(&args)? {
        return crate::git::run(&wanted);
    }
    if let Some(asked) = crate::mail::asked(&args)? {
        return crate::mail::run(&asked);
    }
    if let Some(provider) = crate::signin::asked(&args)? {
        return crate::signin::run(&provider);
    }
    if crate::init::asked(&args)? {
        return crate::init::run();
    }
    if let Some(asked) = crate::print::asked(&args)? {
        return crate::print::run(super::plugins::added(providers, &home()?), &asked);
    }
    match phone::started() {
        Started::Daemon => phone::daemon(&home()?),
        started => open(super::plugins::added(providers, &home()?), started),
    }
}

pub(crate) fn speak(store: &dyn Store) {
    let user = store.config().ok().flatten();
    let language = user.as_ref().and_then(|user| user.get("language"));
    sys::words::choose(language.and_then(json::Value::as_str).unwrap_or_default());
}

pub(crate) fn stores(
    home: &str,
) -> (
    builtin::store::JsonFiles<'static>,
    builtin::store::JsonVault<'static>,
) {
    let store = builtin::store::JsonFiles {
        files: &local::files::Files,
        home: home.to_string(),
    };
    let vault = builtin::store::JsonVault {
        files: &local::files::Files,
        home: home.to_string(),
    };
    (store, vault)
}

pub(crate) fn platform() -> Platform {
    Platform {
        os: env::consts::OS.to_string(),
        arch: env::consts::ARCH.to_string(),
    }
}

fn detacher<'a>(
    machine: &'a local::Machine,
    home: &str,
    root: &str,
) -> Result<Detacher<'a>, String> {
    Ok(Detacher {
        shell: &machine.shell,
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
    signers: Vec<Arc<dyn sdk::Signer>>,
) -> Result<connector::Shared, String> {
    browser::configure(Path::new(&host.home));
    let services = connector::load(&prepared.config, host.env, host.vault)?;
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
    let detacher = detacher(&machine, &home, root)?;
    let browser = Announced {
        real: &machine.browser,
        screen: &screen,
    };
    let host = Host {
        files: &machine.files,
        store: &store,
        vault: &vault,
        shell: &machine.shell,
        front: &screen,
        http: &machine.http,
        clock: &machine.clock,
        random: &machine.random,
        browser: &browser,
        callback: &machine.callback,
        tracer: exporter.as_ref().map(|each| each as &dyn Tracer),
        launcher: Some(&detacher),
        env: &machine.env,
        platform: platform(),
        root: root.clone(),
        home,
    };
    let services = services(&prepared, &host, loaded.signers)?;
    let plugged = (loaded.providers, &loaded.brought);
    let (session, languages, problems, asked, mode) =
        session(plugged, &services, &host, &prepared)?;
    screen.follow(mode.index());
    screen.remember_in(mode.always(), &host.home);
    let remote = Phone::new(&screen, &host.home, started);
    let shelf = super::plugins::Shelf::new(&host.home, loaded.plugged);
    let app = App::new(
        &screen,
        &host,
        (&Hub, &remote, &shelf),
        (session, services, languages, loaded.catalog, asked, mode),
        interactive,
    );
    let problems = [prepared.problems.clone(), loaded.problems, problems].concat();
    let notes = shown(started, proxy_note(&passed.held, &host.home), problems);
    begin(
        Repl::new(ui, &screen, app),
        started,
        &remote,
        (&host.root, notes),
    )
}

#[cfg(test)]
mod tests;
