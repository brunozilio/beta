use crate::app::by_hand::ByHand;
use crate::app::plugins::{self, Loaded, Shelf};
use crate::app::workspace::{Prepared, prepare, session};
use crate::app::{Hub, Providers, startup};
use crate::trail::{Trail, Witness};
use commands::Host;
use commands::{App, Console, Remote, Started, Status};
use remote::audit::By;
use sdk::{Front, Tracer};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use words::tr;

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
    builtin::store::Store::save_config(&store, &builtin::project::trust::trusting(&user, root))?;
    let home = startup::home()?;
    By::owner("app").note(Path::new(&home), "trust", &[("workspace", root)]);
    Ok(())
}

pub struct Opening {
    pub root: String,
    pub trusted: bool,
}

pub struct Alone(pub &'static str);

impl Remote for Alone {
    fn start(&self, _session: &str, _status: Status) -> Result<String, String> {
        Err(self.0.to_string())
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

pub(crate) type Assembled<'a> = (Started<'a>, Shelf, Vec<String>);

pub(crate) fn assembled<'a>(
    loaded: &Loaded,
    host: &'a Host<'a>,
    prepared: &Prepared,
) -> Result<Assembled<'a>, String> {
    let services = builtin::tools::connector::load(&prepared.config, host.env, host.lent.vault)?;
    let services =
        builtin::tools::connector::Shared::new(services).signed_by(loaded.signers.clone());
    let opened = session(
        (loaded.providers.clone(), &loaded.brought),
        &services,
        host,
        (prepared, None, Default::default()),
    )?;
    let shelf = Shelf::new(&host.home, loaded.plugged.clone(), loaded.sign_ins.clone())
        .with_roles(loaded.brought.roles.clone())
        .trailed(&prepared.trail);
    let problems = opened.problems.clone();
    Ok((
        opened.started(services, loaded.catalog.clone()),
        shelf,
        problems,
    ))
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
    let machine =
        Arc::new(local::Machine::new(passed.variables.clone()).confined(prepared.sandbox.clone()));
    let exporter = startup::tracer(&store, &machine.http, &machine.env)?;
    let seen = Witness {
        front: surface,
        trail: &prepared.trail,
    };
    let browser = ByHand {
        real: &machine.browser,
        console: surface,
    };
    let host = Host {
        core: harness::Host {
            config: builtin::store::Store::config(&store)?,
            front: &seen,
            http: &machine.http,
            clock: &machine.clock,
            random: &machine.random,
            tracer: exporter.as_ref().map(|each| each as &dyn Tracer),
            platform: startup::platform(),
            root: root.clone(),
            lent: harness::Lent {
                files: &machine.files,
                shell: &machine.shell,
                vault: vault.as_ref(),
                browser: &browser,
                callback: &machine.callback,
            },
        },
        env: &machine.env,
        home,
    };
    let (started, shelf, problems) = assembled(&loaded, &host, &prepared)?;
    let alone = Alone(tr!("the desktop app does not pair with a phone yet"));
    let mut app = App::new(surface, &host, (&Hub, &alone, &shelf), started, true);
    for problem in [prepared.problems.clone(), loaded.problems.clone(), problems].concat() {
        surface.notice(&words::translate(&problem))?;
    }
    prepared.trail.acting(By::owner("app"));
    serve(&mut app, &prepared.trail, surface, lines)
}

fn serve(
    app: &mut App,
    trail: &Trail,
    surface: &dyn Surface,
    lines: &Receiver<String>,
) -> Result<(), String> {
    while let Ok(text) = lines.recv() {
        surface.turned(true);
        trail.line(app.session.id(), &text);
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
