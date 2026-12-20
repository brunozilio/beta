use super::Command;
use crate::app::App;
use crate::views::cloud;
use words::tr;

pub struct Disconnect;

impl Command for Disconnect {
    fn name(&self) -> &'static str {
        "disconnect"
    }

    fn description(&self) -> &'static str {
        tr!("leave the server this terminal is connected to and forget it")
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        cloud::disconnect(app)
    }
}
