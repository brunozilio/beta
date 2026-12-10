use crate::app::App;
use crate::slash::BACK;
use crate::views::providers;

const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
const DEFAULT: &str = "provider default";
const SMALL_USE: &str = "titles, recaps, suggestions and the explore agent";
const CURRENT: &str = "  (current)";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Main,
    Small,
}

pub fn open(app: &mut App, wanted: &str) -> Result<(), String> {
    match wanted.split_once(' ').unwrap_or((wanted, "")) {
        ("", _) => steps(app),
        ("small", rest) => set_small(app, small_id(rest.trim())),
        _ => set_main(app, wanted),
    }
}

fn small_id(wanted: &str) -> &str {
    match wanted {
        "off" | "default" => "",
        id => id,
    }
}

fn steps(app: &mut App) -> Result<(), String> {
    loop {
        let labels = [label(app, Role::Main), label(app, Role::Small)];
        let choices = [labels[0].as_str(), labels[1].as_str(), BACK];
        match app.console.pick("Which model?", &choices)? {
            Some(0) => step(app, Role::Main)?,
            Some(1) => step(app, Role::Small)?,
            _ => return Ok(()),
        }
    }
}

fn label(app: &App, role: Role) -> String {
    match role {
        Role::Main => format!(
            "Main model  {} · {}",
            app.session.model(),
            app.session.effort()
        ),
        Role::Small => format!(
            "Small model  {} · {}  {SMALL_USE}",
            shown(app.session.small_model()),
            app.session.small_effort()
        ),
    }
}

fn shown(id: &str) -> &str {
    if id.is_empty() { DEFAULT } else { id }
}

fn step(app: &mut App, role: Role) -> Result<(), String> {
    let chosen = match role {
        Role::Main => pick_main(app)?,
        Role::Small => pick_small(app)?,
    };
    let Some(id) = chosen else {
        return Ok(());
    };
    match role {
        Role::Main => set_main(app, &id)?,
        Role::Small => set_small(app, &id)?,
    }
    match pick_effort(app, role)? {
        Some(level) => set_effort(app, role, level),
        None => Ok(()),
    }
}

fn pick_main(app: &mut App) -> Result<Option<String>, String> {
    loop {
        let (models, problems) = app.session.models();
        let ids: Vec<String> = models.iter().map(|model| model.id.clone()).collect();
        app.menus(&ids);
        let current = app.session.model().to_string();
        let mut labels: Vec<String> = problems
            .iter()
            .map(|(id, problem)| format!("Reconnect {id}  {problem}"))
            .collect();
        labels.extend(ids.iter().map(|id| marked(id, id, &current)));
        labels.push(BACK.to_string());
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let Some(at) = app.console.pick("Main model", &labels)? else {
            return Ok(None);
        };
        if let Some((id, _)) = problems.get(at) {
            providers::sign_in(app, id)?;
            continue;
        }
        return Ok(ids.get(at - problems.len()).cloned());
    }
}

fn pick_small(app: &mut App) -> Result<Option<String>, String> {
    let main = app.session.model().to_string();
    let provider = main.split(':').next().unwrap_or_default().to_string();
    let (models, _) = app.session.models();
    let current = app.session.small_model().to_string();
    let mut ids = vec![String::new()];
    ids.extend(
        models
            .iter()
            .filter(|model| model.provider == provider)
            .map(|model| model.id.clone()),
    );
    let mut labels: Vec<String> = ids
        .iter()
        .map(|id| marked(shown(id), id, &current))
        .collect();
    labels.push(BACK.to_string());
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let title = format!("Small model, from {provider}");
    let picked = app.console.pick(&title, &labels)?;
    Ok(picked.and_then(|at| ids.get(at).cloned()))
}

fn marked(name: &str, id: &str, current: &str) -> String {
    let mark = if id == current { CURRENT } else { "" };
    format!("{name}{mark}")
}

fn pick_effort(app: &App, role: Role) -> Result<Option<&'static str>, String> {
    let (title, current) = match role {
        Role::Main => ("Main model effort", app.session.effort()),
        Role::Small => ("Small model effort", app.session.small_effort()),
    };
    let at = EFFORTS.iter().position(|level| *level == current);
    let picked = app.console.slide(title, &EFFORTS, at.unwrap_or(1))?;
    Ok(picked.and_then(|at| EFFORTS.get(at).copied()))
}

fn set_main(app: &mut App, id: &str) -> Result<(), String> {
    let changed = app.session.model() != id && !app.session.messages().is_empty();
    app.session.set_model(id)?;
    if changed {
        app.console.notice(&format!(
            "The next turn reads the whole conversation again on {id}: the cache does not carry over to another model."
        ))?;
    }
    app.console.brief(&format!("Model set to {id}"))
}

fn set_small(app: &mut App, id: &str) -> Result<(), String> {
    app.session.set_small_model(id)?;
    app.console
        .brief(&format!("The small model is now {}", shown(id)))
}

fn set_effort(app: &mut App, role: Role, level: &str) -> Result<(), String> {
    match role {
        Role::Main => app.session.set_effort(level)?,
        Role::Small => app.session.set_small_effort(level)?,
    }
    let whose = if role == Role::Main { "Main" } else { "Small" };
    app.console
        .brief(&format!("{whose} model effort set to {level}"))
}
