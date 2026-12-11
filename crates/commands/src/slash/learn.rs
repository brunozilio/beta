use super::Command;
use super::menu::plain;
use crate::app::App;
use crate::console::Entry;
use crate::views::panel;
use sys::tr;

pub struct Learn;

impl Command for Learn {
    fn name(&self) -> &'static str {
        "learn"
    }

    fn description(&self) -> &'static str {
        tr!("read the last insight in full, or /learn known if you already know it")
    }

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        Some(plain(&["known"]))
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        if args.trim() == "known" {
            return match app.session.understood() {
                Some(learn) => app
                    .console
                    .brief(&tr!("It will not come up again: {}", learn)),
                None => nothing(app),
            };
        }
        let Some(insight) = app.session.last_insight() else {
            return nothing(app);
        };
        let title = format!(
            "{} · {}",
            sys::words::translate(&insight.tag),
            insight.learn
        );
        let lines: Vec<&str> = insight.explain.lines().collect();
        panel::show(app, &title, &lines)
    }
}

fn nothing(app: &App) -> Result<(), String> {
    let said = tr!(
        "There is nothing to learn about yet. Turn on /insights to be told when something matters."
    );
    panel::show(app, tr!("Learn"), &[said])
}
