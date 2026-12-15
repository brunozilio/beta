mod args;
mod front;
mod inbox;
mod talk;
mod turn;

pub use args::{Asked, Format, asked};
pub use front::Printer;
pub use inbox::Inbox;
pub use turn::{Machine, once};

use crate::app::plugins::Loaded;
use crate::app::startup;
use crate::app::trust;
use crate::app::workspace::Prepared;
use builtin::store::{Overlaid, Store};
use builtin::tools::connector;
use commands::Host;
use harness::Session;
use sdk::Tracer;
use std::io::Write;

fn warn(problems: &[String]) {
    let mut err = std::io::stderr();
    for problem in problems {
        let _ = writeln!(err, "{}", words::translate(problem));
    }
}

pub fn run(loaded: Loaded, asked: &Asked) -> Result<(), String> {
    let home = startup::home()?;
    let (files, vault) = startup::stores(&home);
    let store = Overlaid {
        store: &files,
        given: asked.settings.clone(),
    };
    startup::speak(&store);
    let Prepared {
        root,
        folders,
        config,
        hooks,
        problems: laid,
        passed,
    } = trust::unattended(
        &store,
        &home,
        (&loaded.providers, &loaded.catalog.secrets()),
        asked.trusting,
    )?;
    let machine = local::Machine::new(passed.variables);
    let exporter = startup::tracer(&store, &machine.http, &machine.env)?;
    let printer = printer(asked);
    let host = Host {
        core: harness::Host {
            config: store.config()?,
            front: &printer,
            http: &machine.http,
            clock: &machine.clock,
            random: &machine.random,
            tracer: exporter.as_ref().map(|each| each as &dyn Tracer),
            platform: startup::platform(),
            root,
            lent: harness::Lent {
                files: &machine.files,
                shell: &machine.shell,
                vault: &vault,
                browser: &machine.browser,
                callback: &machine.callback,
            },
        },
        env: &machine.env,
        home,
    };
    let laid = (config, folders, hooks, laid);
    let (mut session, mode, signins) = opened(loaded, &host, laid, &asked.settings)?;
    let used = Machine {
        signins: &signins,
        clock: host.clock,
        shell: host.lent.shell,
        kept: builtin::store::kept(host.lent.files, &host.home),
    };
    resume(&mut session, &used.kept, asked.resume.as_deref())?;
    once(&mut session, asked, &printer, (&used, &mode))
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

fn resume(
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
    given: &[(String, json::Value)],
) -> Result<Opened<'a>, String> {
    let services = connector::load(&config, host.env, host.lent.vault)?;
    let services = connector::Shared::new(services).signed_by(loaded.signers);
    let mode = builtin::modes::Current::default();
    let (mut parts, _languages, problems, signins) = startup::everything(
        (loaded.providers, &loaded.brought),
        &services,
        host,
        (&config, &folders),
        &mode,
    )?;
    warn(&[loaded.problems, laid, problems].concat());
    parts
        .hooks
        .extend(builtin::background::hooks(None, &host.home));
    parts.agent_options.push(builtin::background::option());
    let configured = builtin::store::configured(&host.home, given.to_vec());
    parts.hooks.push(configured);
    let user = host.config.as_ref().and_then(|config| config.get("hooks"));
    let hooked = builtin::hooks::commands::hooks(&host.home, user, &hooks)?;
    builtin::hooks::commands::insert(&mut parts.hooks, hooked);
    let mut session = Session::open(parts, &host.core)?;
    if signins.migrated() {
        commands::signing::keep(&mut session, &signins)?;
    }
    Ok((session, mode, signins))
}
