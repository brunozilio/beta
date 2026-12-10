use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::providers;

pub struct Model;

impl Command for Model {
    fn name(&self) -> &'static str {
        "model"
    }

    fn description(&self) -> &'static str {
        "choose the main model, or the small or large one: /model small <id>, /model large off"
    }

    fn arguments(&self, _app: &App<'_>, models: &[String]) -> Option<Vec<Entry>> {
        Some(models.iter().map(|model| Entry::new(model, "")).collect())
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        model(app, args)
    }
}

const ROLES: [(&str, &str); 2] = [
    ("small", "titles, recaps, suggestions and the explore agent"),
    ("large", "the advisor"),
];
const DEFAULT: &str = "provider default";

fn model(app: &mut App, wanted: &str) -> Result<(), String> {
    let (role, rest) = wanted.split_once(' ').unwrap_or((wanted, ""));
    if ROLES.iter().any(|(name, _)| *name == role) {
        return role_model(app, role, rest.trim());
    }
    if !wanted.is_empty() {
        let changed = app.session.model() != wanted && !app.session.messages().is_empty();
        app.session.set_model(wanted)?;
        if changed {
            app.console.notice(&format!(
                "The next turn reads the whole conversation again on {wanted}: the cache does not carry over to another model."
            ))?;
        }
        return app.console.brief(&format!("Model set to {wanted}"));
    }
    let shown = |id: &str| {
        if id.is_empty() {
            DEFAULT.to_string()
        } else {
            id.to_string()
        }
    };
    let mut labels = vec![format!("Main model  {}", app.session.model())];
    for (role, about) in ROLES {
        let id = shown(app.session.role_model(role));
        labels.push(format!("{} model  {id}  {about}", capital(role)));
    }
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let picked = app.console.pick("Which model?", &labels)?;
    match picked {
        Some(0) => main_model(app),
        Some(at) => match ROLES.get(at - 1) {
            Some((role, _)) => role_model(app, role, ""),
            None => Ok(()),
        },
        None => Ok(()),
    }
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn role_model(app: &mut App, role: &str, wanted: &str) -> Result<(), String> {
    let chosen = match wanted {
        "" => match pick_role(app, role)? {
            Some(chosen) => chosen,
            None => return Ok(()),
        },
        "off" | "default" => String::new(),
        id => id.to_string(),
    };
    app.session.set_role_model(role, &chosen)?;
    let shown = if chosen.is_empty() {
        DEFAULT
    } else {
        chosen.as_str()
    };
    app.console
        .brief(&format!("The {role} model is now {shown}"))
}

fn pick_role(app: &mut App, role: &str) -> Result<Option<String>, String> {
    let main = app.session.model().to_string();
    let provider = main.split(':').next().unwrap_or_default().to_string();
    let (models, _) = app.session.models();
    let current = app.session.role_model(role).to_string();
    let mut ids = vec![String::new()];
    ids.extend(
        models
            .iter()
            .filter(|model| model.provider == provider)
            .map(|model| model.id.clone()),
    );
    let labels: Vec<String> = ids
        .iter()
        .map(|id| {
            let name = if id.is_empty() { DEFAULT } else { id.as_str() };
            let mark = if *id == current { "  (current)" } else { "" };
            format!("{name}{mark}")
        })
        .collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let title = format!("{} model, from {provider}", capital(role));
    let picked = app.console.pick(&title, &labels)?;
    Ok(picked.and_then(|at| ids.get(at).cloned()))
}

fn main_model(app: &mut App) -> Result<(), String> {
    let (models, problems) = app.session.models();
    let ids: Vec<String> = models.iter().map(|model| model.id.clone()).collect();
    app.menus(&ids);
    let reconnects: Vec<String> = problems
        .iter()
        .map(|(id, problem)| format!("Reconnect {id}  {problem}"))
        .collect();
    let labels: Vec<&str> = reconnects.iter().chain(&ids).map(String::as_str).collect();
    let picked = app.console.pick("Choose a model", &labels)?;
    let Some(at) = picked else {
        return unpicked(app, &ids, &problems);
    };
    if let Some((id, _)) = problems.get(at) {
        providers::sign_in(app, id)?;
        return main_model(app);
    }
    match ids.get(at - problems.len()) {
        Some(id) => model(app, id),
        None => Ok(()),
    }
}

fn unpicked(app: &App, ids: &[String], problems: &[(String, String)]) -> Result<(), String> {
    for (id, problem) in problems {
        app.console.notice(&format!(
            "Could not list models: {id}: {problem}. Sign in again with /connect {id}."
        ))?;
    }
    app.console.notice(&format!(
        "Models: {}. Pick one with /model <id>.",
        ids.join(", ")
    ))
}
