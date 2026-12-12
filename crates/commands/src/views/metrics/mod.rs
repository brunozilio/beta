mod agent;
mod code;
mod commits;
mod delivered;
mod git;
mod pulls;
mod shown;
mod tasks;

use crate::app::App;
use crate::console::Tab;
use builtin::tools::connector::{self, Wire};
use code::{Quality, SMELLS, VULNERABILITIES};
use git::Git;
use harness::metrics::{Metrics, Scope, gather};
use json::Value;
use sys::tr;

pub const PERIODS: [&str; 6] = ["30d", "7d", "24h", "90d", "all", "session"];
const HOUR_MS: i64 = 3_600_000;
const SETTINGS: &str = "metrics";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Hours(i64),
    All,
    Session,
}

impl Period {
    pub fn parse(args: &str) -> Result<Period, String> {
        let asked = args.trim();
        let hours = |count: &str, unit: i64| count.parse::<i64>().ok().map(|n| n * unit);
        let parsed = match asked {
            "" => Some(Period::Hours(30 * 24)),
            "all" => Some(Period::All),
            "session" => Some(Period::Session),
            _ => asked
                .strip_suffix('d')
                .and_then(|days| hours(days, 24))
                .or_else(|| asked.strip_suffix('h').and_then(|count| hours(count, 1)))
                .filter(|hours| *hours > 0)
                .map(Period::Hours),
        };
        parsed.ok_or_else(|| {
            tr!(
                "`{}` is not a period; use one of {}, or a count of hours or days such as 48h or 14d",
                asked,
                PERIODS.join(", ")
            )
        })
    }

    fn scope<'a>(self, now_ms: i64, session: &'a str) -> Scope<'a> {
        match self {
            Period::Hours(hours) => Scope {
                since: now_ms - hours * HOUR_MS,
                only: None,
            },
            Period::All => Scope {
                since: 0,
                only: None,
            },
            Period::Session => Scope {
                since: 0,
                only: Some(session),
            },
        }
    }

    fn since(self, since_ms: i64) -> Option<Option<i64>> {
        match self {
            Period::Hours(_) => Some(Some(since_ms / 1000)),
            Period::All => Some(None),
            Period::Session => None,
        }
    }

    fn said(self) -> String {
        match self {
            Period::Hours(hours) if hours % 24 == 0 => tr!("last {} days", hours / 24),
            Period::Hours(hours) => tr!("last {} hours", hours),
            Period::All => tr!("all sessions").to_string(),
            Period::Session => tr!("this session").to_string(),
        }
    }
}

struct Found {
    metrics: Metrics,
    pulls: pulls::Pulls,
    commits: commits::Commits,
    quality: Quality,
}

pub fn show(app: &mut App, args: &str) -> Result<(), String> {
    let period = Period::parse(args)?;
    let settings = app.session.section(SETTINGS).cloned();
    let title = tr!("Metrics · {}", period.said());
    let mut found = None;
    let reading = tr!("Reading the sessions, git and pull requests");
    let app_ref: &App = app;
    app_ref.console.loading(&title, reading, &mut || {
        found = Some(measured(app_ref, period, settings.as_ref()));
    })?;
    let Some(found) = found else {
        return Ok(());
    };
    let tabs = tabs(&found, &period.said());
    if app.console.tabs(tabs.clone(), 0)? {
        return Ok(());
    }
    let pages: Vec<String> = tabs
        .into_iter()
        .map(|(name, page)| format!("{name}\n{}", page.join("\n")))
        .collect();
    app.console.notice(&pages.join("\n\n"))
}

fn measured(app: &App, period: Period, settings: Option<&Value>) -> Found {
    let host = app.host;
    let scope = period.scope(host.clock.now_ms(), app.session.id());
    let metrics = gather(host.store, &scope);
    let git = Git {
        shell: host.shell,
        files: host.files,
        root: &host.root,
    };
    let seen = &metrics.seen;
    let mut made = seen.commits.clone();
    if let Some(since) = period.since(scope.since) {
        made.extend(commits::signed(&git, &seen.commits, since));
    }
    let pulls = pulls::examine(&git, &seen.pulls, &made);
    let commits = commits::examine(&git, &made);
    let fetch = |service: &str, path: &str| fetched(app, service, path);
    let quality = Quality {
        lines: code::lines(&git),
        smells: code::measure(settings, SMELLS, &fetch),
        vulnerabilities: code::measure(settings, VULNERABILITIES, &fetch),
    };
    Found {
        metrics,
        pulls,
        commits,
        quality,
    }
}

fn fetched(app: &App, name: &str, path: &str) -> Result<String, String> {
    let services = app.services.held();
    let found = services.iter().find(|service| service.name == name);
    let service = found.ok_or_else(|| tr!("no connector is named {}; add it with /tools", name))?;
    let wire = Wire {
        http: app.host.http,
        clock: app.host.clock,
        random: app.host.random,
        signers: app.services.signers(),
    };
    connector::fetched(&wire, service, path)
}

fn tabs(found: &Found, period: &str) -> Vec<Tab> {
    let metrics = &found.metrics;
    let heading = tr!(
        "{} · {} sessions · {} tasks",
        period,
        metrics.sessions,
        metrics.seen.turns
    );
    let page = |lines: Vec<String>| {
        let mut page = vec![heading.clone(), String::new()];
        page.extend(lines);
        page
    };
    vec![
        (tr!("Agent").to_string(), page(agent::lines(metrics))),
        (tr!("Tasks").to_string(), page(tasks::lines(metrics))),
        (
            tr!("Delivery").to_string(),
            page(delivered::delivery(&found.pulls, &found.commits)),
        ),
        (
            tr!("Code").to_string(),
            page(delivered::code(&found.quality, &found.commits)),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::Period;

    #[test]
    fn a_period_is_a_count_of_hours_or_days_all_or_this_session() {
        assert_eq!(Period::parse(""), Ok(Period::Hours(720)));
        assert_eq!(Period::parse("7d"), Ok(Period::Hours(168)));
        assert_eq!(Period::parse(" 48h "), Ok(Period::Hours(48)));
        assert_eq!(Period::parse("all"), Ok(Period::All));
        assert_eq!(Period::parse("session"), Ok(Period::Session));
        assert!(Period::parse("0d").is_err());
        assert!(Period::parse("week").unwrap_err().contains("48h or 14d"));
    }

    #[test]
    fn a_period_reaches_back_from_now_or_keeps_one_session() {
        let scope = Period::Hours(2).scope(10_000_000, "s1");
        assert_eq!((scope.since, scope.only), (2_800_000, None));
        let scope = Period::Session.scope(10_000_000, "s1");
        assert_eq!((scope.since, scope.only), (0, Some("s1")));
        assert_eq!(Period::Hours(48).said(), "last 2 days");
    }
}
