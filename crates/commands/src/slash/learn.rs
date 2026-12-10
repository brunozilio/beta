use super::Command;
use super::menu::plain;
use crate::app::App;
use crate::console::Entry;
use crate::views::panel;

const TITLE: &str = "Learn";
const NOTHING: &str =
    "There is nothing to learn about yet. Turn on /insights to be told when something matters.";

pub struct Learn;

impl Command for Learn {
    fn name(&self) -> &'static str {
        "learn"
    }

    fn description(&self) -> &'static str {
        "read the last insight in full, or /learn known if you already know it"
    }

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        Some(plain(&["known"]))
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        if args.trim() == "known" {
            return match app.session.understood() {
                Some(learn) => app
                    .console
                    .brief(&format!("It will not come up again: {learn}")),
                None => panel::show(app, TITLE, &[NOTHING]),
            };
        }
        let Some(insight) = app.session.last_insight() else {
            return panel::show(app, TITLE, &[NOTHING]);
        };
        let title = format!("{} · {}", insight.tag, insight.learn);
        let lines: Vec<&str> = insight.explain.lines().collect();
        panel::show(app, &title, &lines)
    }
}
