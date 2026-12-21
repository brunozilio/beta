use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::web;
use words::tr;

pub struct Web;

impl Command for Web {
    fn name(&self) -> &'static str {
        "web"
    }

    fn description(&self) -> &'static str {
        tr!("open in the browser the web page an installed plugin serves")
    }

    fn arguments(&self, app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        let mut entries: Vec<Entry> = app
            .plugins
            .pages()
            .into_iter()
            .map(|plugin| Entry::new(&plugin, tr!("open the web page of this plugin")))
            .collect();
        entries.push(Entry::new("stop", tr!("stop the web page")));
        Some(entries)
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        web::handle(app, args.trim())
    }
}
