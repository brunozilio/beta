use super::Command;
use crate::app::App;
use std::io::Write;

pub struct Rename;

impl<W: Write + Send> Command<W> for Rename {
    fn name(&self) -> &'static str {
        "rename"
    }

    fn description(&self) -> &'static str {
        "name this conversation for /resume: /rename <title>, or no title to let the model name it"
    }

    fn run(&self, app: &mut App<'_, W>, args: &str) -> Result<(), String> {
        let title = app
            .session
            .name(Some(args).filter(|args| !args.trim().is_empty()))?;
        app.screen
            .notice(&format!("This conversation is now named {title}."))
    }
}
