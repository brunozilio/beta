use remote::process::{self, DAEMON, RUN};
use remote::{Overview, journal};
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use words::tr;

pub const BUSY: &str = "busy";
pub const UPDATE: &str = "update";
pub const CHECK: &str = "check";
const STEPS: [&str; 4] = ["waiting", "installing", "over", "failed"];
const UNKNOWN: &str = "unknown";
const LINES: usize = 100;
const MINUTE: u64 = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    Run,
    Status,
    Busy,
    Check,
    Update(&'static str),
    Stop,
    Restart,
    Logs,
}

fn help() -> String {
    tr!(
        "{0} daemon status shows the program that runs the web page and the watches in the background; {0} daemon stop ends it; {0} daemon restart starts it again; {0} daemon logs shows its last lines.",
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
        [each] if *each == CHECK => Ok(Some(Asked::Check)),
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
        return crate::app::serving::daemon(&home, false);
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
        Asked::Check => Ok(checked(remote::overview(home))),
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

fn checked(found: Result<Overview, String>) -> String {
    let own = env!("CARGO_PKG_VERSION");
    match found {
        Err(why) => format!("unknown: {why}"),
        Ok(found) if found.version != own => {
            format!("wrong: {} runs and {own} is installed", found.version)
        }
        Ok(found) if found.web.is_empty() => "wrong: the web page is off".to_string(),
        Ok(_) => "ok".to_string(),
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
        tr!("Work under way: {}", overview.working),
        tr!("Web page: {}", web),
        tr!("Pages of plugins: {}", pages),
    ]
    .join("\n")
}

#[cfg(test)]
mod tests;
