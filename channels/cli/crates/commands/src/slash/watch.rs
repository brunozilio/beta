use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::watch;
use words::tr;

pub struct Watch;

impl Command for Watch {
    fn name(&self) -> &'static str {
        "watch"
    }

    fn description(&self) -> &'static str {
        tr!("watch services and clocks from the daemon and open each run")
    }

    fn arguments(&self, app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        let shelf = builtin::watches::Shelf {
            files: app.host.lent.files,
            home: &app.host.home,
        };
        let all = shelf.all().0;
        let entries = all
            .iter()
            .map(|each| Entry::new(&each.name, &builtin::watches::said(each)));
        Some(entries.collect())
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        watch::handle(app, args.trim())
    }
}
