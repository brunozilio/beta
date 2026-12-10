mod scheduler;

use builtin::watches::{self, Shelf};
use commands::App;
use sdk::ports::Files;
use std::env;
use std::path::Path;
use std::time::Duration;

pub use scheduler::start;

pub const RUN: &str = "BETA_WATCH_RUN";
pub const RUN_IDLE: Duration = Duration::from_secs(30 * 60);

pub fn active(files: &dyn Files, home: &str) -> bool {
    let shelf = Shelf { files, home };
    shelf.all().0.iter().any(|watch| !watch.paused)
}

pub fn awaken(files: &dyn Files, home: &str) -> Option<String> {
    if !active(files, home) {
        return None;
    }
    remote::process::ensure(Path::new(home))
        .err()
        .map(|problem| format!("the watches are not running: {problem}"))
}

pub fn named() -> Option<(String, String)> {
    let value = env::var(RUN).ok()?;
    let (name, id) = value.split_once('/')?;
    Some((name.to_string(), id.to_string()))
}

pub fn first(app: &App, (name, id): (&str, &str)) -> Result<String, String> {
    let shelf = Shelf {
        files: app.host.files,
        home: &app.host.home,
    };
    let watch = shelf.get(name)?;
    let mut run = shelf.run(name, id)?;
    run.session = app.session.id().to_string();
    shelf.keep_run(name, &run)?;
    Ok(watches::message(&watch, &run))
}
