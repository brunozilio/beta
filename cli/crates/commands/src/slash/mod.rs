mod add_dir;
mod advisor;
mod background;
mod browser;
mod btw;
mod clear;
mod compact;
mod computer;
mod config;
mod connect;
mod consent;
mod context;
mod disconnect;
mod exit;
mod insights;
mod labels;
mod learn;
mod limits;
mod lsp;
mod memory;
mod menu;
mod metrics;
mod model;
mod plan;
mod plugins;
mod provider;
mod quiet;
mod recap;
mod registry;
mod remote_control;
mod rename;
pub(crate) mod resume;
mod skills;
mod status;
mod style;
mod suggest;
mod tools;
mod usage;
mod voice;
mod watch;
mod web;
mod workflows;

use crate::app::App;
use crate::console::{Console, Entry, Tab};
use crate::views::panel;
use builtin::modes::Current;
use harness::Glance;
use words::tr;

pub use labels::{CONNECTED, back};
pub use menu::menus;
pub use quiet::quiet;

pub trait Command {
    fn name(&self) -> &'static str;

    fn description(&self) -> &'static str;

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        None
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String>;

    fn glance(&self) -> Option<usize> {
        None
    }
}

pub fn beside(
    console: &dyn Console,
    seen: (&Glance, &Current, &str),
    input: &str,
) -> Option<(Vec<Tab>, usize)> {
    let opened = glanced(input)?;
    Some((crate::views::status::tabs(console, seen), opened))
}

fn glanced(input: &str) -> Option<usize> {
    let name = input.trim().strip_prefix('/')?.split(' ').next()?;
    let found = registry::all()
        .into_iter()
        .find(|each| each.name() == name)?;
    found.glance()
}

pub fn handle(app: &mut App, input: &str) -> Result<(), String> {
    if input.is_empty() {
        return Ok(());
    }
    if let Some(command) = input.strip_prefix('!') {
        return app.shell(command);
    }
    let Some(command) = input.strip_prefix('/') else {
        return app.turn(input, None);
    };
    let (name, args) = command.split_once(' ').unwrap_or((command, ""));
    let args = args.trim();
    let commands = registry::all();
    limits::fits(app, name)?;
    match commands.iter().find(|command| command.name() == name) {
        Some(command) => command
            .run(app, args)
            .or_else(|problem| failed(app, &format!("/{name}"), &problem)),
        None => skill(app, name, args),
    }
}

pub fn said(app: &mut App, input: &str) -> Result<(), String> {
    match input.is_empty() {
        true => Ok(()),
        false => app.turn(input, None),
    }
}

pub fn by_agent(app: &mut App, input: &str) -> Result<(), String> {
    let command = builtin::tools::run_command::allowed(input)?;
    let command = command.strip_prefix('/').unwrap_or(&command);
    let (name, args) = command.split_once(' ').unwrap_or((command, ""));
    limits::fits(app, name)?;
    let found = registry::all().into_iter().find(|each| each.name() == name);
    let unknown = || tr!("unknown command /{}. Type / to see the commands.", name);
    let found = found.ok_or_else(unknown)?;
    consent::given(app, name, args)?;
    found.run(app, args.trim())
}

pub fn failed(app: &App, title: &str, problem: &str) -> Result<(), String> {
    if !app.interactive {
        return Err(problem.to_string());
    }
    let problem = words::translate(problem);
    let mut letters = problem.chars();
    let said: String = letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default();
    let lines: Vec<&str> = said.lines().collect();
    panel::show(app, title, &lines)
}

fn skill(app: &mut App, name: &str, args: &str) -> Result<(), String> {
    let Some(instructions) = app.session.skill(name).map(str::to_string) else {
        if app.workflows.named(name).is_some() {
            return crate::views::workflows::start(app, name, args)
                .or_else(|problem| failed(app, &format!("/{name}"), &problem));
        }
        let unknown = tr!("unknown command /{}. Type / to see the commands.", name);
        return failed(app, &format!("/{name}"), &unknown);
    };
    app.session.arm(name);
    let text = if args.is_empty() {
        format!("Use the {name} skill.")
    } else {
        args.to_string()
    };
    app.turn(&text, Some(&instructions))
}

#[cfg(test)]
mod tests;
