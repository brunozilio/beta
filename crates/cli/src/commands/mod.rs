mod advisor;
mod browser;
mod btw;
mod clear;
mod compact;
mod connect;
mod connector;
mod context;
mod effort;
mod exit;
mod insights;
mod labels;
mod learn;
mod menu;
mod model;
mod quiet;
mod recap;
mod registry;
mod rename;
mod resume;
mod skills;
mod status;
mod style;
mod suggest;
mod tasks;

use crate::app::App;
use std::io::Write;
use ui::editor::MenuEntry;

pub use labels::{BACK, CONNECTED};
pub use menu::menus;
pub use quiet::quiet;

pub trait Command<W: Write + Send> {
    fn name(&self) -> &'static str;

    fn description(&self) -> &'static str;

    fn arguments(&self, _app: &App<'_, W>, _models: &[String]) -> Option<Vec<MenuEntry>> {
        None
    }

    fn run(&self, app: &mut App<'_, W>, args: &str) -> Result<(), String>;
}

pub fn handle<W: Write + Send>(app: &mut App<W>, input: &str) -> Result<(), String> {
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
    let commands = registry::all::<W>();
    match commands.iter().find(|command| command.name() == name) {
        Some(command) => command.run(app, args),
        None => skill(app, name, args),
    }
}

fn skill<W: Write + Send>(app: &mut App<W>, name: &str, args: &str) -> Result<(), String> {
    let Some(instructions) = app.session.skill(name) else {
        return Err(format!(
            "unknown command /{name}. Type / to see the commands."
        ));
    };
    let text = if args.is_empty() {
        format!("Use the {name} skill.")
    } else {
        args.to_string()
    };
    app.turn(&text, Some(instructions))
}
