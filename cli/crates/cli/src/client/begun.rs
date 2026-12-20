use crate::app::Repl;
use std::env;
use std::thread;
use std::time::{Duration, Instant};
use ui::terminal::Out;

const WAIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(20);

pub fn begun(repl: &mut Repl<'_, Out>) -> Result<(), String> {
    if env::var_os(remote::process::resume()).is_some() {
        return commands::replay(repl.screen, &repl.app.session, &repl.app.kept());
    }
    let Ok(first) = env::var(remote::process::prompt()) else {
        return Ok(());
    };
    let start = Instant::now();
    while repl.screen.holder().is_none() && start.elapsed() < WAIT {
        thread::sleep(POLL);
    }
    let holder = repl.screen.holder();
    repl.screen.command_from(holder);
    repl.screen.acting(holder);
    repl.line(&first)
}
