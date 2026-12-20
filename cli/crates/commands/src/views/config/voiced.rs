use super::{App, next};
use crate::voice::{NAMES, Place, chosen, keep};
use words::tr;

pub(super) fn name(app: &App) -> String {
    chosen(&app.session).name
}

pub(super) fn place(app: &App) -> String {
    shown(chosen(&app.session).runs).to_string()
}

fn shown(place: Place) -> &'static str {
    match place {
        Place::Here => tr!("on this computer"),
        Place::Server => tr!("on the server"),
    }
}

pub(super) fn turn_name(app: &mut App, step: isize) -> Result<(), String> {
    let mut wanted = chosen(&app.session);
    wanted.name = next(&NAMES, &wanted.name, step).to_string();
    keep(&mut app.session, &wanted)?;
    app.console.brief(&tr!(
        "The voice is now {}; it is heard from the next /voice",
        wanted.name
    ))
}

pub(super) fn turn_place(app: &mut App) -> Result<(), String> {
    let mut wanted = chosen(&app.session);
    wanted.runs = wanted.runs.other();
    keep(&mut app.session, &wanted)?;
    app.console.brief(&tr!(
        "Listening and speaking now run {}; it takes effect from the next /voice",
        shown(wanted.runs)
    ))
}
