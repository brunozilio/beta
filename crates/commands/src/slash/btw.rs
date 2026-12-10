use super::Command;
use crate::app::App;

pub struct Btw;

impl Command for Btw {
    fn name(&self) -> &'static str {
        "btw"
    }

    fn description(&self) -> &'static str {
        "ask a side question that stays out of the conversation"
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        if args.is_empty() {
            return Err("ask something: /btw <question>".to_string());
        }
        app.aside(args)
    }
}
