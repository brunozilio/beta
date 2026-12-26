pub mod accounts;
mod args;
mod assembly;
mod beside;
mod board;
mod boarded;
mod console;
mod dialog;
mod filling;
pub(crate) mod front;
mod gauge;
mod inbox;
mod linked;
mod named;
pub mod probe;
mod shown;
mod steering;
pub(crate) mod talk;
#[cfg(test)]
pub(crate) mod testing;
mod thought;
pub mod title;
mod told;
mod turn;
mod voice;
mod zone;

pub use args::{Asked, Format, asked};
pub use board::serve;
pub use front::Printer;
pub use inbox::Inbox;
pub use turn::{Machine, once};

use crate::app::by_hand::ByHand;
use crate::app::plugins::Loaded;
use crate::app::startup;
use crate::app::trust;
use crate::app::workspace::Prepared;
use crate::trail::Trail;
use builtin::store::{Overlaid, Store};
use builtin::tools::connector;
use commands::Host;
use harness::Session;
use linked::Linked;
use local::shell::Grant;
use sdk::Tracer;
use sdk::ports::Browser;
use std::io::Write;
use std::sync::Arc;

pub(crate) fn warn(problems: &[String]) {
    let mut err = std::io::stderr();
    for problem in problems {
        let _ = writeln!(err, "{}", words::translate(problem));
    }
}

pub(crate) fn line(event: json::Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", event.to_json()).and_then(|()| out.flush());
}

pub fn run(mut loaded: Loaded, asked: &Asked) -> Result<(), String> {
    let printer = printer(asked);
    if asked.input == Format::Jsonl {
        let told = told::Told::new(std::io::stdout());
        loaded.brought.hooks.push(Arc::new(told));
        let spending = told::Spending::new(std::io::stdout());
        loaded.brought.hooks.push(Arc::new(spending));
        let task = std::env::var_os(toolbox::tasks::variable()).is_some();
        if let Some(inbox) = printer.inbox().filter(|_| task) {
            let tools = boarded::tools(std::io::stdout(), inbox.clone());
            loaded.brought.tools.extend(tools);
        }
    }
    match asked.input {
        Format::Jsonl => hosted(
            loaded,
            asked,
            &printer,
            |loaded, host, (prepared, grant)| {
                assembly::served(loaded, (host, prepared, grant), &printer, asked)
            },
        ),
        Format::Text => hosted(loaded, asked, &printer, |loaded, host, (prepared, _)| {
            let laid = (
                prepared.config.clone(),
                prepared.folders.clone(),
                prepared.hooks.clone(),
                prepared.problems.clone(),
            );
            let (mut session, mode, signins) =
                opened(loaded, host, laid, (&asked.settings, &prepared.trail))?;
            let used = Machine {
                signins: &signins,
                clock: host.clock,
                shell: host.lent.shell,
                kept: builtin::store::kept(host.lent.files, &host.home),
                root: &host.root,
            };
            resume(&mut session, &used.kept, asked.resume.as_deref())?;
            once(&mut session, asked, &printer, (&used, &mode))
        }),
    }
}

fn hosted(
    loaded: Loaded,
    asked: &Asked,
    printer: &Printer<std::io::Stdout>,
    act: impl FnOnce(Loaded, &Host, (&Prepared, Grant)) -> Result<(), String>,
) -> Result<(), String> {
    let home = startup::home()?;
    startup::browsing(&home);
    let (files, vault) = startup::stores(&home);
    let store = Overlaid {
        store: &files,
        given: asked.settings.clone(),
    };
    startup::speak(&store);
    let mut prepared = trust::unattended(
        &store,
        &home,
        (&loaded.providers, &loaded.catalog.secrets()),
        asked.trusting,
    )?;
    prepared.given = asked.settings.clone();
    prepared.trail = Trail::printed(&home, &prepared.root, asked.by.clone());
    printer.trailed(&prepared.trail);
    let machine = prepared.machine();
    let exporter = startup::tracer(&store, &machine.http, &machine.env)?;
    let env = crate::app::machine::unlent(&machine.env, &prepared);
    let by_hand = ByHand {
        real: &machine.browser,
        console: printer,
    };
    let linked = Linked(printer);
    let browser: &dyn Browser = match asked.input {
        Format::Jsonl => &linked,
        Format::Text => &by_hand,
    };
    let host = Host {
        core: harness::Host {
            config: store.config()?,
            front: printer,
            http: &machine.http,
            clock: &machine.clock,
            random: &machine.random,
            tracer: exporter.as_ref().map(|each| each as &dyn Tracer),
            platform: startup::platform(),
            root: prepared.root.clone(),
            lent: harness::Lent {
                files: &machine.files,
                shell: &machine.shell,
                vault: vault.as_ref(),
                browser,
                callback: &machine.callback,
            },
        },
        env: &env,
        home,
    };
    act(loaded, &host, (&prepared, machine.shell.grant()))
}

fn printer(asked: &Asked) -> Printer<std::io::Stdout> {
    let printer = Printer::new(std::io::stdout(), asked.format);
    match asked.input {
        Format::Jsonl => {
            let stdin = std::io::BufReader::new(std::io::stdin());
            printer.talking(inbox::Inbox::reading(stdin))
        }
        Format::Text => printer,
    }
}

pub(crate) fn resume(
    session: &mut Session,
    kept: &builtin::store::JsonFiles,
    id: Option<&str>,
) -> Result<(), String> {
    let Some(id) = id else { return Ok(()) };
    let resumed = commands::resumed(kept, id)?;
    session.resume(id, resumed)
}

type Laid = (json::Value, Vec<String>, json::Value, Vec<String>);

type Opened<'a> = (
    Session<'a>,
    builtin::modes::Current,
    builtin::signin::Signins<'a>,
);

fn opened<'a>(
    loaded: Loaded,
    host: &'a Host<'a>,
    (config, folders, hooks, laid): Laid,
    (given, trail): (&[(String, json::Value)], &Arc<Trail>),
) -> Result<Opened<'a>, String> {
    let services = connector::load(&config, host.env, host.lent.vault)?;
    let lent = crate::app::machine::lent(&host.home, &services);
    let services = connector::Shared::new(services)
        .signed_by(loaded.signers)
        .granted_by(crate::app::machine::grants(), lent);
    let mode = builtin::modes::Current::default();
    let (mut parts, _languages, problems, signins) = startup::everything(
        (loaded.providers, &loaded.brought),
        &services,
        host,
        (&config, &folders),
        &mode,
    )?;
    warn(&[loaded.problems, laid, problems].concat());
    let configured =
        builtin::store::configured_for(crate::app::machine::personal(), &host.home, given.to_vec());
    parts.hooks.push(configured);
    parts.hooks.extend(crate::trail::hooks(trail));
    let user = host.config.as_ref().and_then(|config| config.get("hooks"));
    let hooked = builtin::hooks::commands::hooks(&host.home, user, &hooks)?;
    builtin::hooks::commands::insert(&mut parts.hooks, hooked);
    let mut session = Session::open(parts, &host.core)?;
    if signins.migrated() {
        commands::signing::keep(&mut session, &signins)?;
    }
    Ok((session, mode, signins))
}
