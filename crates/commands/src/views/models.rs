use crate::app::App;
use crate::slash::back;
use crate::views::providers;
use sdk::Model;

type Listed = (Vec<Model>, Vec<(String, String)>);

const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
const DEFAULT: &str = "provider default";
const SMALL_USE: &str = "titles, recaps, suggestions and the explore agent";
const EXECUTE_USE: &str = "the implementer agent";
const REVIEW_USE: &str =
    "the three reviewers; another model than the author's catches what it misses";
const CURRENT: &str = "  (current)";
const LOADING: &str = "Loading models";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Main,
    Small,
    Execute,
    Review,
}

impl Role {
    fn name(self) -> &'static str {
        match self {
            Role::Main => "Main",
            Role::Small => "Small",
            Role::Execute => "Execute",
            Role::Review => "Review",
        }
    }
}

pub fn open(app: &mut App, wanted: &str) -> Result<(), String> {
    match wanted.split_once(' ').unwrap_or((wanted, "")) {
        ("", _) => steps(app),
        ("small", rest) => set_tiered(app, Role::Small, tiered_id(rest.trim())),
        ("execute", rest) => set_tiered(app, Role::Execute, tiered_id(rest.trim())),
        ("review", rest) => set_tiered(app, Role::Review, tiered_id(rest.trim())),
        _ => set_main(app, wanted),
    }
}

fn tiered_id(wanted: &str) -> &str {
    match wanted {
        "off" | "default" => "",
        id => id,
    }
}

fn steps(app: &mut App) -> Result<(), String> {
    loop {
        let roles = [Role::Main, Role::Small, Role::Execute, Role::Review];
        let labels = roles.map(|role| label(app, role));
        let mut choices: Vec<&str> = labels.iter().map(String::as_str).collect();
        choices.push(back());
        let picked = app.console.pick("Which model?", &choices)?;
        match picked.and_then(|at| roles.get(at)) {
            Some(role) => step(app, *role)?,
            None => return Ok(()),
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
        Role::Execute => format!(
            "Execute model  {}  {EXECUTE_USE}",
            shown(app.session.execute_model())
        ),
        Role::Review => format!(
            "Review model  {}  {REVIEW_USE}",
            shown(app.session.review_model())
        ),
    }
}

fn tiered(app: &App, role: Role) -> String {
    match role {
        Role::Execute => app.session.execute_model().to_string(),
        Role::Review => app.session.review_model().to_string(),
        _ => app.session.small_model().to_string(),
    }
}

fn shown(id: &str) -> &str {
    if id.is_empty() { DEFAULT } else { id }
}

fn step(app: &mut App, role: Role) -> Result<(), String> {
    let chosen = match role {
        Role::Main => pick_main(app)?,
        _ => pick_tiered(app, role)?,
    };
    let Some(id) = chosen else {
        return Ok(());
    };
    match role {
        Role::Main => set_main(app, &id)?,
        _ => set_tiered(app, role, &id)?,
    }
    if matches!(role, Role::Execute | Role::Review) {
        return Ok(());
    }
    match pick_effort(app, role)? {
        Some(level) => set_effort(app, role, level),
        None => Ok(()),
    }
}

fn pick_main(app: &mut App) -> Result<Option<String>, String> {
    loop {
        let (models, problems) = listed(app, "Main model")?;
        let ids: Vec<String> = models.iter().map(|model| model.id.clone()).collect();
        app.menus(&ids);
        let current = app.session.model().to_string();
        let mut labels: Vec<String> = problems
            .iter()
            .map(|(id, problem)| format!("Reconnect {id}  {problem}"))
            .collect();
        labels.extend(ids.iter().map(|id| marked(id, id, &current)));
        labels.push(back().to_string());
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

fn pick_tiered(app: &mut App, role: Role) -> Result<Option<String>, String> {
    let main = app.session.model().to_string();
    let provider = main.split(':').next().unwrap_or_default().to_string();
    let title = format!("{} model, from {provider}", role.name());
    let (models, _) = listed(app, &title)?;
    let current = tiered(app, role);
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
    labels.push(back().to_string());
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let picked = app.console.pick(&title, &labels)?;
    Ok(picked.and_then(|at| ids.get(at).cloned()))
}

fn listed(app: &mut App, title: &str) -> Result<Listed, String> {
    let mut found = None;
    let session = &mut app.session;
    app.console
        .loading(title, LOADING, &mut || found = Some(session.models()))?;
    Ok(found.unwrap_or_default())
}

fn marked(name: &str, id: &str, current: &str) -> String {
    let mark = if id == current { CURRENT } else { "" };
    format!("{name}{mark}")
}

fn pick_effort(app: &App, role: Role) -> Result<Option<&'static str>, String> {
    let (title, current) = match role {
        Role::Main => ("Main model effort", app.session.effort()),
        _ => ("Small model effort", app.session.small_effort()),
    };
    let at = EFFORTS.iter().position(|level| *level == current);
    let picked = app.console.slide(title, &EFFORTS, at.unwrap_or(1))?;
    Ok(picked.and_then(|at| EFFORTS.get(at).copied()))
}

fn set_main(app: &mut App, id: &str) -> Result<(), String> {
    let changed = app.session.model() != id && !app.session.messages().is_empty();
    app.session.set_model(id)?;
    let said = match changed {
        true => {
            format!("Model set to {id}; the next turn reads the conversation again without cache")
        }
        false => format!("Model set to {id}"),
    };
    app.console.brief(&said)
}

fn set_tiered(app: &mut App, role: Role, id: &str) -> Result<(), String> {
    match role {
        Role::Execute => app.session.set_execute_model(id)?,
        Role::Review => app.session.set_review_model(id)?,
        _ => app.session.set_small_model(id)?,
    }
    let whose = role.name().to_lowercase();
    app.console
        .brief(&format!("The {whose} model is now {}", shown(id)))
}

fn set_effort(app: &mut App, role: Role, level: &str) -> Result<(), String> {
    match role {
        Role::Main => app.session.set_effort(level)?,
        _ => app.session.set_small_effort(level)?,
    }
    app.console
        .brief(&format!("{} model effort set to {level}", role.name()))
}
