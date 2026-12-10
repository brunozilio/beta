use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::models;

pub struct Model;

impl Command for Model {
    fn name(&self) -> &'static str {
        "model"
    }

    fn description(&self) -> &'static str {
        "choose the main and the small model and how hard each thinks: /model small <id>, /model small off"
    }

    fn arguments(&self, _app: &App<'_>, models: &[String]) -> Option<Vec<Entry>> {
        Some(models.iter().map(|model| Entry::new(model, "")).collect())
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        models::open(app, args)
    }
}
