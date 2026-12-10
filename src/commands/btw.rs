use super::Command;
use crate::app::App;
use std::io::Write;

pub struct Btw;

impl<W: Write + Send> Command<W> for Btw {
    fn name(&self) -> &'static str {
        "btw"
    }

    fn description(&self) -> &'static str {
        "ask a side question that stays out of the conversation"
    }

    fn run(&self, app: &mut App<'_, W>, args: &str) -> Result<(), String> {
        if args.is_empty() {
            return Err("ask something: /btw <question>".to_string());
        }
        app.aside(args)
    }
}
