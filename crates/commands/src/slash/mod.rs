mod advisor;
mod background;
mod browser;
mod btw;
mod clear;
mod compact;
mod config;
mod connect;
mod context;
mod exit;
mod insights;
mod labels;
mod learn;
mod lsp;
mod memory;
mod menu;
mod metrics;
mod model;
mod plan;
mod plugins;
mod quiet;
mod recap;
mod registry;
mod remote_control;
mod rename;
mod resume;
mod skills;
mod status;
mod style;
mod suggest;
mod tools;
mod usage;
mod watch;

use crate::app::App;
use crate::console::{Console, Entry, Tab};
use crate::views::panel;
use harness::Glance;
use sys::tr;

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

pub fn beside(console: &dyn Console, glance: &Glance, input: &str) -> Option<(Vec<Tab>, usize)> {
    let opened = glanced(input)?;
    Some((crate::views::status::tabs(console, glance), opened))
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
    match commands.iter().find(|command| command.name() == name) {
        Some(command) => command
            .run(app, args)
            .or_else(|problem| failed(app, &format!("/{name}"), &problem)),
        None => skill(app, name, args),
    }
}

pub fn by_agent(app: &mut App, input: &str) -> Result<(), String> {
    let command = builtin::tools::run_command::allowed(input)?;
    let command = command.strip_prefix('/').unwrap_or(&command);
    let (name, args) = command.split_once(' ').unwrap_or((command, ""));
    let found = registry::all().into_iter().find(|each| each.name() == name);
    let unknown = || tr!("unknown command /{}. Type / to see the commands.", name);
    found.ok_or_else(unknown)?.run(app, args.trim())
}

pub fn failed(app: &App, title: &str, problem: &str) -> Result<(), String> {
    if !app.interactive {
        return Err(problem.to_string());
    }
    let problem = sys::words::translate(problem);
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
mod tests {
    use super::glanced;
    use crate::views::status::{CONTEXT, STATUS, USAGE};

    #[test]
    fn only_the_commands_of_the_status_panel_open_over_a_turn_each_on_its_tab() {
        assert_eq!(glanced("/usage"), Some(USAGE));
        assert_eq!(glanced("/status"), Some(STATUS));
        assert_eq!(glanced(" /context "), Some(CONTEXT));
        assert_eq!(glanced("/clear"), None);
        assert_eq!(glanced("/compact"), None);
        assert_eq!(glanced("usage"), None);
        assert_eq!(glanced("/nothing"), None);
    }
}
