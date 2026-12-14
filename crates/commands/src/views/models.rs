use crate::app::App;
use crate::slash::back;
use crate::views::providers;
use builtin::agents::choices::{
    self, EXECUTE_MODEL, REVIEW_MODEL, SMALL_EFFORT, SMALL_MODEL, small_effort,
};
use json::Value;
use sdk::Model;
use sys::tr;

type Listed = (Vec<Model>, Vec<(String, String)>);

pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Main,
    Small,
    Execute,
    Review,
}

impl Role {
    fn title(self) -> &'static str {
        match self {
            Role::Main => tr!("Main model"),
            Role::Small => tr!("Small model"),
            Role::Execute => tr!("Execute model"),
            Role::Review => tr!("Review model"),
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
        let picked = app.console.pick(tr!("Which model?"), &choices)?;
        match picked.and_then(|at| roles.get(at)) {
            Some(role) => step(app, *role)?,
            None => return Ok(()),
        }
    }
}

fn label(app: &App, role: Role) -> String {
    let title = role.title();
    match role {
        Role::Main => format!(
            "{title}  {} · {}",
            app.session.model(),
            app.session.effort()
        ),
        Role::Small => format!(
            "{title}  {} · {}  {}",
            shown(chosen(app, SMALL_MODEL)),
            small_effort(app.session.section(SMALL_EFFORT)),
            tr!("titles, recaps, suggestions and the explore agent")
        ),
        Role::Execute => format!(
            "{title}  {}  {}",
            shown(chosen(app, EXECUTE_MODEL)),
            tr!("the implementer agent")
        ),
        Role::Review => format!(
            "{title}  {}  {}",
            shown(chosen(app, REVIEW_MODEL)),
            tr!("the three reviewers; another model than the author's catches what it misses")
        ),
    }
}

fn tiered(app: &App, role: Role) -> String {
    match role {
        Role::Execute => chosen(app, EXECUTE_MODEL).to_string(),
        Role::Review => chosen(app, REVIEW_MODEL).to_string(),
        _ => chosen(app, SMALL_MODEL).to_string(),
    }
}

fn chosen<'a>(app: &'a App, key: &str) -> &'a str {
    choices::setting(app.session.section(key))
}

fn shown(id: &str) -> &str {
    if id.is_empty() {
        tr!("provider default")
    } else {
        id
    }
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
        let (models, problems) = listed(app, Role::Main.title())?;
        let ids: Vec<String> = models.iter().map(|model| model.id.clone()).collect();
        app.menus(&ids);
        let current = app.session.model().to_string();
        let mut labels: Vec<String> = problems
            .iter()
            .map(|(id, problem)| tr!("Reconnect {}  {}", id, sys::words::translate(problem)))
            .collect();
        labels.extend(ids.iter().map(|id| marked(id, id, &current)));
        labels.push(back().to_string());
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let Some(at) = app.console.pick(Role::Main.title(), &labels)? else {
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
    let title = tr!("{}, from {}", role.title(), provider);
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
    app.console.loading(title, tr!("Loading models"), &mut || {
        found = Some(session.models())
    })?;
    Ok(found.unwrap_or_default())
}

fn marked(name: &str, id: &str, current: &str) -> String {
    let mark = if id == current {
        tr!("  (current)")
    } else {
        ""
    };
    format!("{name}{mark}")
}

fn pick_effort(app: &App, role: Role) -> Result<Option<&'static str>, String> {
    let (title, current) = match role {
        Role::Main => (tr!("Main model effort"), app.session.effort()),
        _ => (
            tr!("Small model effort"),
            small_effort(app.session.section(SMALL_EFFORT)),
        ),
    };
    let at = EFFORTS.iter().position(|level| *level == current);
    let picked = app.console.slide(title, &EFFORTS, at.unwrap_or(1))?;
    Ok(picked.and_then(|at| EFFORTS.get(at).copied()))
}

fn set_main(app: &mut App, id: &str) -> Result<(), String> {
    let changed = app.session.model() != id && !app.session.messages().is_empty();
    app.signins.check(id)?;
    app.session.set_model(id)?;
    let said = match changed {
        true => tr!(
            "Model set to {}; the next turn reads the conversation again without cache",
            id
        ),
        false => tr!("Model set to {}", id),
    };
    app.console.brief(&said)
}

fn set_tiered(app: &mut App, role: Role, id: &str) -> Result<(), String> {
    let key = match role {
        Role::Execute => EXECUTE_MODEL,
        Role::Review => REVIEW_MODEL,
        _ => SMALL_MODEL,
    };
    let providers = app.signins.listed();
    let ids: Vec<&str> = providers.iter().map(|each| each.info.id).collect();
    choices::checked(id, &ids)?;
    let value = Some(Value::String(id.to_string()));
    app.session.set_section(key, value)?;
    let said = match role {
        Role::Execute => tr!("The execute model is now {}", shown(id)),
        Role::Review => tr!("The review model is now {}", shown(id)),
        _ => tr!("The small model is now {}", shown(id)),
    };
    app.console.brief(&said)
}

fn set_effort(app: &mut App, role: Role, level: &str) -> Result<(), String> {
    match role {
        Role::Main => app.session.set_effort(level)?,
        _ => {
            let value = Some(Value::String(level.to_string()));
            app.session.set_section(SMALL_EFFORT, value)?
        }
    }
    let said = match role {
        Role::Main => tr!("Main model effort set to {}", level),
        _ => tr!("Small model effort set to {}", level),
    };
    app.console.brief(&said)
}
