mod agent;
mod code;
mod commits;
mod delivered;
mod git;
mod pulls;
mod resources;
mod shown;
mod tasks;

use crate::app::App;
use crate::console::Tab;
use builtin::metrics::{Metrics, Scope, gather};
use builtin::tools::connector::{self, Wire};
use code::{Quality, SMELLS, VULNERABILITIES};
use git::Git;
use json::Value;
use words::tr;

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
    offered: resources::Offered,
}

fn offered(app: &App) -> resources::Offered {
    let session = &app.session;
    let owned = |name: &str| name.to_string();
    resources::Offered {
        tools: session.tools().into_iter().map(owned).collect(),
        agents: session
            .agents()
            .iter()
            .map(|(name, _)| owned(name))
            .collect(),
        skills: session.loadable().into_iter().map(owned).collect(),
        scripted: session.absorbed().into_iter().map(owned).collect(),
    }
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
    let metrics = gather(&app.kept(), &scope);
    let git = Git {
        shell: host.lent.shell,
        files: host.lent.files,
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
        offered: offered(app),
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
        (
            tr!("Resources").to_string(),
            page(resources::lines(metrics, &found.offered)),
        ),
    ]
}

#[cfg(test)]
mod tests;
