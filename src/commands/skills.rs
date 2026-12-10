use super::Command;
use crate::app::App;
use std::io::Write;

pub struct Skills;

impl<W: Write + Send> Command<W> for Skills {
    fn name(&self) -> &'static str {
        "skills"
    }

    fn description(&self) -> &'static str {
        "list the skills"
    }

    fn run(&self, app: &mut App<'_, W>, _args: &str) -> Result<(), String> {
        let rows = app.session.skills();
        let width = rows.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
        let line = |(name, about): &(&str, &str)| format!("/{name:<width$}  {about}");
        app.screen
            .notice(&rows.iter().map(line).collect::<Vec<_>>().join("\n"))
    }
}
