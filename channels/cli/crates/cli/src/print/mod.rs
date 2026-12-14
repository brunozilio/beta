mod args;
mod front;
mod turn;

pub use args::{Asked, Format, asked};
pub use front::Printer;
pub use turn::{Machine, once};

use crate::app::plugins::Loaded;
use crate::app::startup;
use crate::app::workspace::{self, Prepared, prepare};
use builtin::tools::connector;
use harness::{Host, Overlaid, Session};
use sdk::Tracer;
use std::io::Write;

fn warn(problems: &[String]) {
    let mut err = std::io::stderr();
    for problem in problems {
        let _ = writeln!(err, "{}", sys::words::translate(problem));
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
    } = prepare(
        &store,
        &home,
        (&loaded.providers, &loaded.catalog.secrets()),
        (workspace::current()?, true),
    )?;
    let machine = local::Machine::new(passed.variables);
    let exporter = startup::tracer(&store, &machine.http, &machine.env)?;
    let printer = Printer::new(std::io::stdout(), asked.format);
    let host = Host {
        files: &machine.files,
        store: &store,
        vault: &vault,
        shell: &machine.shell,
        front: &printer,
        http: &machine.http,
        clock: &machine.clock,
        random: &machine.random,
        browser: &machine.browser,
        callback: &machine.callback,
        tracer: exporter.as_ref().map(|each| each as &dyn Tracer),
        launcher: None,
        env: &machine.env,
        platform: startup::platform(),
        root,
        home,
    };
    let services = connector::load(&config, host.env, host.vault)?;
    let services = connector::Shared::new(services).signed_by(loaded.signers);
    let mode = builtin::modes::Current::default();
    let (parts, _languages, problems) = startup::everything(
        (loaded.providers, &loaded.brought),
        &services,
        &host,
        (&config, &folders),
        &mode,
    )?;
    warn(&[loaded.problems, laid, problems].concat());
    let mut session = Session::open(parts, &host)?;
    session.add_hooks(&hooks)?;
    let used = Machine {
        clock: host.clock,
        shell: host.shell,
        kept: builtin::store::kept(host.files, &host.home),
    };
    once(&mut session, asked, &printer, (&used, &mode))
}
