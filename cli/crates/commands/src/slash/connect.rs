use super::Command;
use crate::app::App;
use crate::views::cloud;
use words::tr;

pub struct Connect;

impl Command for Connect {
    fn name(&self) -> &'static str {
        "connect"
    }

    fn description(&self) -> &'static str {
        tr!("open a session on a server, signing in through the browser: /connect <address>")
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        cloud::connect(app, args)
    }
}
