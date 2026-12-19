use super::Command;
use crate::app::App;
use crate::views::status;
use words::tr;

pub struct Usage;

impl Command for Usage {
    fn name(&self) -> &'static str {
        "usage"
    }

    fn description(&self) -> &'static str {
        tr!("show the plan limits and what this session spent")
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        status::show(app, status::USAGE)
    }

    fn glance(&self) -> Option<usize> {
        Some(status::USAGE)
    }
}
