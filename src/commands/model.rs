use super::Command;
use super::menu::entry;
use crate::app::App;
use crate::screen::lock;
use crate::views::providers;
use std::io::Write;
use ui::editor::MenuEntry;

pub struct Model;

impl<W: Write + Send> Command<W> for Model {
    fn name(&self) -> &'static str {
        "model"
    }

    fn description(&self) -> &'static str {
        "choose the model"
    }

    fn arguments(&self, _app: &App<'_, W>, models: &[String]) -> Option<Vec<MenuEntry>> {
        Some(models.iter().map(|model| entry(model, "")).collect())
    }

    fn run(&self, app: &mut App<'_, W>, args: &str) -> Result<(), String> {
        model(app, args)
    }
}

fn model<W: Write + Send>(app: &mut App<W>, wanted: &str) -> Result<(), String> {
    if !wanted.is_empty() {
        app.session.set_model(wanted)?;
        return app.screen.brief(&format!("Model set to {wanted}"));
    }
    let (models, problems) = app.session.models();
    let ids: Vec<String> = models.iter().map(|model| model.id.clone()).collect();
    app.menus(&ids);
    let reconnects: Vec<String> = problems
        .iter()
        .map(|(id, problem)| format!("Reconnect {id}  {problem}"))
        .collect();
    let labels: Vec<&str> = reconnects.iter().chain(&ids).map(String::as_str).collect();
    let picked = lock(&app.ui).pick("Choose a model", &labels, Vec::new())?;
    let Some(at) = picked else {
        return unpicked(app, &ids, &problems);
    };
    if let Some((id, _)) = problems.get(at) {
        providers::sign_in(app, id)?;
        return model(app, "");
    }
    match ids.get(at - problems.len()) {
        Some(id) => model(app, id),
        None => Ok(()),
    }
}

fn unpicked<W: Write + Send>(
    app: &App<W>,
    ids: &[String],
    problems: &[(String, String)],
) -> Result<(), String> {
    for (id, problem) in problems {
        app.screen.notice(&format!(
            "Could not list models: {id}: {problem}. Sign in again with /connect {id}."
        ))?;
    }
    app.screen.notice(&format!(
        "Models: {}. Pick one with /model <id>.",
        ids.join(", ")
    ))
}
