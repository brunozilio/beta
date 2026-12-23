use remote::process::{self, DAEMON, RUN};
use remote::{Overview, journal};
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use words::tr;

pub const BUSY: &str = "busy";
pub const UPDATE: &str = "update";
const STEPS: [&str; 4] = ["waiting", "installing", "over", "failed"];
const UNKNOWN: &str = "unknown";
const LINES: usize = 100;
const MINUTE: u64 = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    Run,
    Status,
    Busy,
    Update(&'static str),
    Stop,
    Restart,
    Logs,
}

fn help() -> String {
    tr!(
        "{0} daemon status shows the program that runs the sessions, the watches and the web page in the background; {0} daemon stop ends it and the sessions it started; {0} daemon restart starts it again and keeps the sessions; {0} daemon logs shows its last lines.",
        sys::brand::name()
    )
}

pub fn asked(args: &[String]) -> Result<Option<Asked>, String> {
    let [first, rest @ ..] = args else {
        return Ok(None);
    };
    if first != DAEMON {
        return Ok(None);
    }
    let words: Vec<&str> = rest.iter().map(String::as_str).collect();
    match words.as_slice() {
        [each] if *each == RUN => Ok(Some(Asked::Run)),
        [] | ["status"] => Ok(Some(Asked::Status)),
        [each] if *each == BUSY => Ok(Some(Asked::Busy)),
        [each, step] if *each == UPDATE => {
            let step = STEPS.into_iter().find(|known| known == step);
            step.map(|step| Some(Asked::Update(step))).ok_or_else(help)
        }
        ["stop"] => Ok(Some(Asked::Stop)),
        ["restart"] => Ok(Some(Asked::Restart)),
        ["logs"] => Ok(Some(Asked::Logs)),
        _ => Err(help()),
    }
}

pub fn run(asked: &Asked) -> Result<(), String> {
    let home = crate::app::startup::home()?;
    if *asked == Asked::Run {
        return crate::app::phone::daemon(&home, false);
    }
    let said = told(*asked, Path::new(&home))?;
    let _ = writeln!(std::io::stdout(), "{said}");
    Ok(())
}

fn told(asked: Asked, home: &Path) -> Result<String, String> {
    match asked {
        Asked::Run => Ok(String::new()),
        Asked::Status if remote::probe(home)?.is_none() => Ok(stopped()),
        Asked::Status => Ok(shown(&remote::overview(home)?, now())),
        Asked::Busy => Ok(counted(&remote::working(home))),
        Asked::Update(step) => {
            let said = remote::updates(home, step);
            Ok(said.unwrap_or_else(|_| counted(&remote::working(home))))
        }
        Asked::Stop if remote::probe(home)?.is_none() => Ok(stopped()),
        Asked::Stop => {
            remote::stop_all(home)?;
            Ok(tr!("Stopped the daemon.").to_string())
        }
        Asked::Restart => {
            process::restart(home)?;
            Ok(tr!("The daemon started again.").to_string())
        }
        Asked::Logs => Ok(journal::tail(home, LINES)),
    }
}

fn counted(working: &Result<u64, String>) -> String {
    match working {
        Ok(count) => count.to_string(),
        Err(_) => UNKNOWN.to_string(),
    }
}

fn stopped() -> String {
    tr!("The daemon is not running; it starts by itself when something needs it.").to_string()
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

fn shown(overview: &Overview, now: u64) -> String {
    let minutes = now.saturating_sub(overview.started) / MINUTE;
    let phone = match overview.phone {
        0 => tr!("closed").to_string(),
        port => port.to_string(),
    };
    let web = match overview.web.as_str() {
        "" => tr!("off"),
        address => address,
    };
    let pages = match overview.pages.is_empty() {
        true => tr!("none").to_string(),
        false => overview.pages.join(", "),
    };
    [
        tr!(
            "The daemon {} runs as process {}",
            overview.version,
            overview.pid
        ),
        tr!("Running for: {}h {}min", minutes / 60, minutes % 60),
        tr!("Open sessions: {}", overview.sessions),
        tr!("Port for phones: {}", phone),
        tr!("Web page: {}", pages),
        tr!("Sessions on the web: {}", web),
    ]
    .join("\n")
}

#[cfg(test)]
mod tests;
