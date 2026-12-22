use crate::app::App;
use crate::slash::back;
use crate::views::providers;
use builtin::agents::choices;
use json::Value;
use sdk::Model;
use words::tr;

mod role;

use role::{Role, named};

type Listed = (Vec<Model>, Vec<(String, String)>);

pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

pub fn open(app: &mut App, wanted: &str) -> Result<(), String> {
    let (first, rest) = wanted.split_once(' ').unwrap_or((wanted, ""));
    if let Some(role) = named(app, first) {
        return tiered(app, role, rest);
    }
    match (first, rest) {
        ("", _) => steps(app),
        ("effort", level) => set_effort(app, Role::Main, known(level)?),
        _ => set_main(app, wanted),
    }
}

const NOBODY: &str = "off";

fn tiered(app: &mut App, role: Role, wanted: &str) -> Result<(), String> {
    let wanted = wanted.trim();
    let (first, level) = wanted.split_once(' ').unwrap_or((wanted, ""));
    match (first, tiered_id(level.trim())) {
        ("effort", "") if role != Role::Small && !level.is_empty() => set_effort(app, role, ""),
        ("effort", _) => set_effort(app, role, known(level)?),
        ("none", _) if matches!(role, Role::Plugged(_)) => keep(app, role, NOBODY),
        _ => set_tiered(app, role, tiered_id(wanted)),
    }
}

fn known(level: &str) -> Result<&str, String> {
    let level = level.trim();
    match EFFORTS.contains(&level) {
        true => Ok(level),
        false => Err(tr!(
            "the effort is one of: {} (not {})",
            EFFORTS.join(", "),
            level
        )),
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
        let mut roles = vec![Role::Main, Role::Small, Role::Execute];
        roles.extend((0..app.plugins.models().len()).map(Role::Plugged));
        let labels: Vec<String> = roles.iter().map(|role| label(app, *role)).collect();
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
    let effort = match role.effort(app) {
        "" => tr!("the agent's own effort"),
        level => level,
    };
    let model = match role {
        Role::Main => role.model(app),
        _ => shown(role.model(app)),
    };
    format!("{}  {model} · {effort}", role.title(app))
}

fn shown(id: &str) -> &str {
    if id.is_empty() {
        tr!("provider default")
    } else {
        id
    }
}

fn step(app: &mut App, role: Role) -> Result<(), String> {
    let Some(id) = pick_model(app, role)? else {
        return Ok(());
    };
    match role {
        Role::Main => set_main(app, &id)?,
        _ => set_tiered(app, role, &id)?,
    }
    match pick_effort(app, role)? {
        Some(level) => set_effort(app, role, level),
        None => Ok(()),
    }
}

fn pick_model(app: &mut App, role: Role) -> Result<Option<String>, String> {
    let title = role.title(app);
    loop {
        let (models, problems) = listed(app, &title)?;
        let mut ids: Vec<String> = models.iter().map(|model| model.id.clone()).collect();
        app.menus(&ids);
        if role != Role::Main {
            ids.insert(0, String::new());
        }
        let current = role.model(app);
        let mut labels: Vec<String> = problems
            .iter()
            .map(|(id, problem)| tr!("Reconnect {}  {}", id, words::translate(problem)))
            .collect();
        labels.extend(ids.iter().map(|id| marked(shown(id), id, current)));
        labels.push(back().to_string());
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let Some(at) = app.console.pick(&title, &labels)? else {
            return Ok(None);
        };
        if let Some((id, _)) = problems.get(at) {
            providers::sign_in(app, id)?;
            continue;
        }
        return Ok(ids.get(at - problems.len()).cloned());
    }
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
    let current = match role.effort(app) {
        "" => app.session.effort(),
        level => level,
    };
    let at = EFFORTS.iter().position(|level| *level == current);
    let title = role.effort_title(app);
    let picked = app.console.slide(&title, &EFFORTS, at.unwrap_or(1))?;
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
    let providers = app.signins.listed();
    let ids: Vec<&str> = providers.iter().map(|each| each.info.id).collect();
    choices::checked(id, &ids)?;
    if !id.is_empty() {
        app.signins.check(id)?;
    }
    keep(app, role, id)
}

fn keep(app: &mut App, role: Role, id: &str) -> Result<(), String> {
    let key = role.model_key(app);
    let value = Some(Value::String(id.to_string()));
    app.session.set_section(&key, value)?;
    let said = role.model_set(app, shown(id));
    app.console.brief(&said)
}

fn set_effort(app: &mut App, role: Role, level: &str) -> Result<(), String> {
    match role {
        Role::Main => app.session.set_effort(level)?,
        _ => {
            let key = role.effort_key(app);
            let value = Some(Value::String(level.to_string()));
            app.session.set_section(&key, value)?
        }
    }
    let level = match level {
        "" => tr!("the agent's own effort"),
        level => level,
    };
    let said = role.effort_set(app, level);
    app.console.brief(&said)
}
