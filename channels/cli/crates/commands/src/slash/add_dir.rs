use super::Command;
use crate::app::App;
use words::tr;

pub struct AddDir;

impl Command for AddDir {
    fn name(&self) -> &'static str {
        "add-dir"
    }

    fn description(&self) -> &'static str {
        tr!("add a folder outside the workspace to it for this session: /add-dir <folder>")
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        let folder = crate::folders::checked(app.host, app.session.folders(), args)?;
        app.session.add_folder(&folder);
        app.console.brief(&tr!(
            "{} is now part of the workspace for this session.",
            folder
        ))
    }
}
