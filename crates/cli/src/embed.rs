use crate::app::plugins::{self, Shelf};
use crate::app::workspace::{Prepared, prepare, session};
use crate::app::{Hub, Providers, startup};
use commands::{App, Console, Remote, Status};
use harness::Host;
use sdk::{Front, Tracer};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use sys::tr;

pub trait Surface: Front + Console + Sync {
    fn turned(&self, _busy: bool) {}
}

pub fn trusted(root: &str) -> Result<bool, String> {
    let (store, _) = startup::stores(&startup::home()?);
    let user = builtin::store::Store::config(&store)?.unwrap_or(json::Value::Null);
    Ok(builtin::project::trust::trusted(&user, root))
}

pub fn trust(root: &str) -> Result<(), String> {
    let (store, _) = startup::stores(&startup::home()?);
    let user = builtin::store::Store::config(&store)?.unwrap_or(json::Value::Null);
    builtin::store::Store::save_config(&store, &builtin::project::trust::trusting(&user, root))
}

pub struct Opening {
    pub root: String,
    pub trusted: bool,
}

pub struct Alone;

impl Remote for Alone {
    fn start(&self, _session: &str, _status: Status) -> Result<String, String> {
        Err(tr!("the desktop app does not pair with a phone yet").to_string())
    }

    fn watchers(&self) -> usize {
        0
    }

    fn leave(&self) {}

    fn stop(&self) -> Result<(), String> {
        Ok(())
    }

    fn linked(&self) -> bool {
        false
    }

    fn paired(&self) -> bool {
        false
    }

    fn headless(&self) -> bool {
        false
    }

    fn busy(&self, _busy: bool) {}

    fn status(&self, _status: Status) {}
}

pub fn run(
    providers: Providers,
    opening: Opening,
    surface: &dyn Surface,
    lines: &Receiver<String>,
) -> Result<(), String> {
    let home = startup::home()?;
    let (store, vault) = startup::stores(&home);
    startup::speak(&store);
    let loaded = plugins::added(providers, &home);
    let secrets = loaded.catalog.secrets();
    let opened = (opening.root, opening.trusted);
    let prepared = prepare(&store, &home, (&loaded.providers, &secrets), opened)?;
    let Prepared { root, passed, .. } = &prepared;
    let machine = Arc::new(local::Machine::new(passed.variables.clone()));
    let exporter = startup::tracer(&store, &machine.http, &machine.env)?;
    let host = Host {
        files: &machine.files,
        config: builtin::store::Store::config(&store)?,
        vault: &vault,
        shell: &machine.shell,
        front: surface,
        http: &machine.http,
        clock: &machine.clock,
        random: &machine.random,
        browser: &machine.browser,
        callback: &machine.callback,
        tracer: exporter.as_ref().map(|each| each as &dyn Tracer),
        launcher: None,
        env: &machine.env,
        platform: startup::platform(),
        root: root.clone(),
        home,
    };
    let services = builtin::tools::connector::load(&prepared.config, host.env, host.vault)?;
    let services =
        builtin::tools::connector::Shared::new(services).signed_by(loaded.signers.clone());
    let (session, signins, languages, problems, asked, mode) = session(
        (loaded.providers.clone(), &loaded.brought),
        &services,
        &host,
        &prepared,
    )?;
    let shelf = Shelf::new(&host.home, loaded.plugged.clone());
    let mut app = App::new(
        surface,
        &host,
        (&Hub, &Alone, &shelf),
        (
            session,
            signins,
            services,
            languages,
            loaded.catalog.clone(),
            asked,
            mode,
        ),
        true,
    );
    for problem in [prepared.problems.clone(), loaded.problems.clone(), problems].concat() {
        surface.notice(&sys::words::translate(&problem))?;
    }
    serve(&mut app, surface, lines)
}

fn serve(app: &mut App, surface: &dyn Surface, lines: &Receiver<String>) -> Result<(), String> {
    while let Ok(text) = lines.recv() {
        surface.turned(true);
        let done = commands::handle(app, text.trim());
        surface.turned(false);
        if let Err(message) = done.or_else(|problem| commands::failed(app, tr!("Error"), &problem))
        {
            surface.print(&tr!("error: {}", message))?;
        }
        if app.leaving {
            break;
        }
    }
    Ok(())
}
