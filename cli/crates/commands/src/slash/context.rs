use super::Command;
use crate::app::App;
use crate::views::status;
use words::tr;

pub struct Context;

impl Command for Context {
    fn name(&self) -> &'static str {
        "context"
    }

    fn description(&self) -> &'static str {
        tr!("show how full the context window is")
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        status::show(app, status::CONTEXT)
    }

    fn glance(&self) -> Option<usize> {
        Some(status::CONTEXT)
    }
}
