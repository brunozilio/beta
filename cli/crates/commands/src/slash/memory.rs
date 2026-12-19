use super::Command;
use crate::app::App;
use crate::views::memory;
use words::tr;

pub struct Memory;

impl Command for Memory {
    fn name(&self) -> &'static str {
        "memory"
    }

    fn description(&self) -> &'static str {
        tr!("edit the memory and the rules the agent reads, and turn auto memory on or off")
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        memory::open(app)
    }
}
