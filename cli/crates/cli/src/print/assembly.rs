use super::args::Asked;
use super::front::Printer;
use super::{board, resume, told, warn};
use crate::app::Hub;
use crate::app::launching::{launchers, offered};
use crate::app::plugins::Loaded;
use crate::app::workspace::Prepared;
use crate::embed::{Alone, assembled};
use commands::{App, Host};
use local::shell::Grant;
use std::io::Write;
use words::tr;

pub fn served<W: Write + Send>(
    loaded: Loaded,
    (host, prepared, grant): (&Host, &Prepared, Grant),
    printer: &Printer<W>,
    asked: &Asked,
) -> Result<(), String> {
    let (started, shelf, problems) = assembled(&loaded, host, prepared)?;
    let alone = Alone(tr!("remote control is not available in print mode"));
    let mut app = App::new(printer, host, (&Hub, &alone, &shelf), started, true);
    let (_, desk) = launchers(&host.home, &host.root, (grant, &prepared.trail))?;
    let problems = offered(&mut app, &desk, (prepared, [loaded.problems, problems]));
    warn(&problems);
    let kept = app.kept();
    resume(&mut app.session, &kept, asked.resume.as_deref())?;
    if app.session.calls() > 0 {
        printer.tell_aside(told::whole(app.session.id(), &app.session.spend().total()));
    }
    board::serve(&mut app, printer, asked)
}
