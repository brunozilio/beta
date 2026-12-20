mod hooks;
mod scheduler;
mod view;

use crate::app::Repl;
use access::{Principal, Role};
use builtin::watches::{self, Shelf};
use commands::App;
use remote::audit::By;
use sdk::ports::Files;
use std::env;
use std::path::Path;
use std::time::Duration;
use ui::terminal::Out;
use words::tr;

pub use hooks::events;
pub use scheduler::start;
pub use view::{CLEAR, Driven, Driving, drive, seat, view};

pub const RUN_IDLE: Duration = Duration::from_secs(30 * 60);

pub fn active(files: &dyn Files, home: &str) -> bool {
    let shelf = Shelf { files, home };
    shelf.all().0.iter().any(|watch| !watch.paused) || crate::flows::waiting(files, home)
}

pub fn awaken(files: &dyn Files, home: &str) -> Option<String> {
    if !active(files, home) {
        return None;
    }
    remote::process::ensure(Path::new(home))
        .err()
        .map(|problem| tr!("the watches are not running: {}", problem))
}

pub fn needing(app: &App, told: &mut Vec<String>) -> Vec<String> {
    let shelf = Shelf {
        files: app.host.lent.files,
        home: &app.host.home,
    };
    let all = shelf.all().0;
    if all.is_empty() {
        return Vec::new();
    }
    let running = app.remote.sessions();
    let waiting = |session: &str| {
        running
            .iter()
            .any(|each| each.id == session && each.state == "waiting")
    };
    let mut notes = Vec::new();
    for watch in all {
        for run in shelf.runs(&watch.name) {
            if run.session.is_empty() || told.contains(&run.session) || !waiting(&run.session) {
                continue;
            }
            told.push(run.session.clone());
            notes.push(tr!(
                "{0} needs you: {1} · open it with /watch {0}",
                watch.name,
                run.title
            ));
        }
    }
    notes
}

pub fn resumed(repl: &mut Repl<'_, Out>) -> Result<(), String> {
    if let Ok(session) = env::var(remote::process::resume()) {
        let resumed = commands::resumed(&repl.app.kept(), &session)?;
        repl.app.session.resume(&session, resumed)?;
        repl.leave_idle = Some(RUN_IDLE);
    }
    Ok(())
}

pub fn opened(repl: &mut Repl<'_, Out>) -> Result<(), String> {
    if repl.leave_idle.is_some() {
        return commands::replay(repl.screen, &repl.app.session, &repl.app.kept());
    }
    match named() {
        Some((name, id)) => repl.watched((&name, &id)),
        None => Ok(()),
    }
}

pub fn by(watch: &str) -> By {
    let name = format!("watch {watch}");
    By {
        who: Principal {
            id: name.clone(),
            name,
            role: Role::Owner,
        },
        via: "watch",
    }
}

pub fn run() -> String {
    sys::brand::variable("WATCH_RUN")
}

pub fn named() -> Option<(String, String)> {
    let value = env::var(run()).ok()?;
    let (name, id) = value.split_once('/')?;
    Some((name.to_string(), id.to_string()))
}

pub fn first(app: &App, (name, id): (&str, &str)) -> Result<String, String> {
    let shelf = Shelf {
        files: app.host.lent.files,
        home: &app.host.home,
    };
    let watch = shelf.get(name)?;
    let mut run = shelf.run(name, id)?;
    run.session = app.session.id().to_string();
    shelf.keep_run(name, &run)?;
    Ok(watches::message(&watch, &run))
}
