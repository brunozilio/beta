use super::Command;
use super::menu::plain;
use crate::app::App;
use crate::console::Entry;
use crate::views::styles;
use words::tr;

pub struct Style;

impl Command for Style {
    fn name(&self) -> &'static str {
        "style"
    }

    fn description(&self) -> &'static str {
        tr!("choose the output style")
    }

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        Some(plain(&styles::listed()))
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        styles::open(app, args.trim())
    }
}
