use crate::app::App;
use crate::browsing;
use crate::connectors;
use crate::jobs;
use crate::screen::lock;
use crate::status;
use std::io::Write;
use ui::slider::Slider;

pub const CONNECTED: &str = "✓";
pub const BACK: &str = "Back";
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
pub const CONNECTOR_ACTIONS: [&str; 2] = ["add", "remove"];
pub const COMMANDS: [(&str, &str); 15] = [
    ("clear", "start a new conversation"),
    ("context", "show how full the context window is"),
    (
        "compact",
        "summarize the older conversation to free the context window: /compact [what to keep]",
    ),
    ("status", "show the model, mode, session and providers"),
    ("model", "choose the model"),
    ("effort", "choose how hard the model thinks"),
    (
        "login",
        "connect a provider: /login <provider> signs in, /login <provider> key asks for an API key",
    ),
    ("logout", "disconnect a provider"),
    (
        "connector",
        "list the connected services and connect a known service or an MCP server: /connector add <name> [url] [TOKEN_VARIABLE]",
    ),
    (
        "browser",
        "install the Chrome extension and show the connected browsers",
    ),
    ("resume", "continue an earlier conversation"),
    ("skills", "list the skills"),
    (
        "tasks",
        "show the background commands, read their output or stop them",
    ),
    (
        "btw",
        "ask a side question that stays out of the conversation",
    ),
    ("exit", "leave"),
];

const QUIET: [&str; 4] = ["model", "effort", "login", "logout"];

pub fn quiet(input: &str) -> bool {
    let Some(command) = input.trim().strip_prefix('/') else {
        return false;
    };
    let name = command.split(' ').next().unwrap_or_default();
    QUIET.contains(&name)
}

pub fn handle<W: Write + Send>(app: &mut App<W>, input: &str) -> Result<(), String> {
    if input.is_empty() {
        return Ok(());
    }
    if let Some(command) = input.strip_prefix('!') {
        return app.shell(command);
    }
    let Some(command) = input.strip_prefix('/') else {
        return app.turn(input, None);
    };
    let (name, args) = command.split_once(' ').unwrap_or((command, ""));
    let args = args.trim();
    match name {
        "clear" => clear(app),
        "context" => context(app),
        "compact" => app.compact(args),
        "status" => status::show(app),
        "model" => model(app, args),
        "effort" => effort(app, args),
        "login" => login(app, args),
        "logout" => logout(app, args),
        "connector" => connectors::handle(app, args),
        "browser" => browsing::handle(app),
        "resume" => resume(app, args),
        "skills" => table(app, &app.session.skills()),
        "tasks" => jobs::handle(app),
        "btw" if args.is_empty() => Err("ask something: /btw <question>".to_string()),
        "btw" => app.aside(args),
        _ => skill(app, name, args),
    }
}

fn table<W: Write + Send>(app: &App<W>, rows: &[(&str, &str)]) -> Result<(), String> {
    let width = rows.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    let line = |(name, about): &(&str, &str)| format!("/{name:<width$}  {about}");
    app.screen
        .notice(&rows.iter().map(line).collect::<Vec<_>>().join("\n"))
}

fn clear<W: Write + Send>(app: &mut App<W>) -> Result<(), String> {
    app.session.clear();
    lock(&app.ui).clear()?;
    app.menus(&[]);
    app.screen.notice("Started a new conversation.")
}

fn context<W: Write + Send>(app: &App<W>) -> Result<(), String> {
    app.screen.notice(&status::context(app).join("\n"))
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
        login(app, id)?;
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
            "Could not list models: {id}: {problem}. Sign in again with /login {id}."
        ))?;
    }
    app.screen.notice(&format!(
        "Models: {}. Pick one with /model <id>.",
        ids.join(", ")
    ))
}

fn effort<W: Write + Send>(app: &mut App<W>, wanted: &str) -> Result<(), String> {
    if wanted.is_empty() {
        let current = EFFORTS
            .iter()
            .position(|level| *level == app.session.effort());
        let slider = Slider::new("Effort", &EFFORTS, current.unwrap_or(1));
        let picked = lock(&app.ui).slide(slider)?;
        return match picked.and_then(|at| EFFORTS.get(at)) {
            Some(level) => effort(app, level),
            None => Ok(()),
        };
    }
    if !EFFORTS.contains(&wanted) {
        return Err(format!("choose one of: {}", EFFORTS.join(", ")));
    }
    app.session.set_effort(wanted)?;
    app.screen.brief(&format!("Effort set to {wanted}"))
}

fn login<W: Write + Send>(app: &mut App<W>, args: &str) -> Result<(), String> {
    let (id, key) = args.split_once(' ').unwrap_or((args, ""));
    if id.is_empty() {
        return match provider(app)? {
            Some(picked) => login(app, &picked),
            None => Ok(()),
        };
    }
    let variable = variable(id);
    let key = match key {
        "" => std::env::var(&variable).unwrap_or_default(),
        "key" => typed_key(app, id, &variable)?,
        _ => {
            return Err(format!(
                "a key typed here stays on the screen; use /login {id} key and type it in the hidden field, or set {variable}"
            ));
        }
    };
    let fields = [("key".to_string(), key)];
    let connected = app.session.connect(id, &fields);
    app.screen.withdraw()?;
    connected.map_err(|error| {
        format!("{error} (an API key can also come from the {variable} variable)")
    })?;
    let (models, _) = app.session.models();
    let ids: Vec<String> = models.into_iter().map(|model| model.id).collect();
    app.menus(&ids);
    app.screen
        .brief(&format!("Connected {id}. Choose a model with /model."))
}

fn provider<W: Write + Send>(app: &mut App<W>) -> Result<Option<String>, String> {
    let providers = app.session.providers();
    let mark = |each: &harness::Listed| if each.connected { CONNECTED } else { "" };
    let names: Vec<String> = providers
        .iter()
        .map(|each| format!("{} {}", each.info.label, mark(each)))
        .collect();
    let mut labels: Vec<&str> = names.iter().map(|name| name.trim_end()).collect();
    labels.push(BACK);
    let picked = lock(&app.ui).pick("Connect a provider", &labels, Vec::new())?;
    if let Some(found) = picked.and_then(|at| providers.get(at)) {
        return Ok(Some(found.info.id.to_string()));
    }
    if app.interactive {
        return Ok(None);
    }
    let lines: Vec<String> = providers
        .iter()
        .map(|each| {
            format!("{:<12} {} {}", each.info.id, each.info.label, mark(each))
                .trim_end()
                .to_string()
        })
        .collect();
    app.screen.notice(&format!(
        "{}\nConnect one with /login <provider>.",
        lines.join("\n")
    ))?;
    Ok(None)
}

fn connected<W: Write + Send>(app: &mut App<W>) -> Result<Option<String>, String> {
    let providers: Vec<harness::Listed> = app
        .session
        .providers()
        .into_iter()
        .filter(|each| each.connected)
        .collect();
    if providers.is_empty() {
        app.screen
            .notice("No provider is connected. Connect one with /login.")?;
        return Ok(None);
    }
    let names: Vec<String> = providers
        .iter()
        .map(|each| format!("{:<16} {}", each.info.label, each.info.id))
        .collect();
    let mut labels: Vec<&str> = names.iter().map(String::as_str).collect();
    labels.push(BACK);
    let picked = lock(&app.ui).pick("Disconnect a provider", &labels, Vec::new())?;
    if let Some(found) = picked.and_then(|at| providers.get(at)) {
        return Ok(Some(found.info.id.to_string()));
    }
    if app.interactive {
        return Ok(None);
    }
    app.screen.notice(&format!(
        "{}\nDisconnect one with /logout <provider>.",
        names.join("\n")
    ))?;
    Ok(None)
}

fn variable(id: &str) -> String {
    let upper = |letter: char| match letter.is_ascii_alphanumeric() {
        true => letter.to_ascii_uppercase(),
        false => '_',
    };
    let name: String = id.chars().map(upper).collect();
    format!("{name}_API_KEY")
}

fn typed_key<W: Write + Send>(app: &App<W>, id: &str, variable: &str) -> Result<String, String> {
    let typed = lock(&app.ui).secret(&format!("API key for {id}"))?;
    typed.ok_or_else(|| format!("no key was given; type one or set {variable}"))
}

fn logout<W: Write + Send>(app: &mut App<W>, id: &str) -> Result<(), String> {
    if id.is_empty() {
        return match connected(app)? {
            Some(picked) => logout(app, &picked),
            None => Ok(()),
        };
    }
    app.session.disconnect(id)?;
    let (models, _) = app.session.models();
    let ids: Vec<String> = models.into_iter().map(|model| model.id).collect();
    app.menus(&ids);
    app.screen.brief(&format!("Disconnected {id}."))
}

fn resume<W: Write + Send>(app: &mut App<W>, wanted: &str) -> Result<(), String> {
    let sessions = app.session.sessions();
    let id = if wanted.is_empty() {
        let labels: Vec<String> = sessions
            .iter()
            .map(|each| format!("{}  {}", each.id, each.title))
            .collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let picked = lock(&app.ui).pick("Resume a conversation", &labels, Vec::new())?;
        match picked.and_then(|at| sessions.get(at)) {
            Some(found) => found.id.clone(),
            None => {
                return app
                    .screen
                    .notice("Nothing was resumed. Name one with /resume <id>.");
            }
        }
    } else {
        wanted.to_string()
    };
    app.session.resume(&id)?;
    let count = app.session.messages().len();
    app.screen.notice(&format!(
        "Resumed {id}: {count} messages are back in context."
    ))
}

fn skill<W: Write + Send>(app: &mut App<W>, name: &str, args: &str) -> Result<(), String> {
    let Some(instructions) = app.session.skill(name) else {
        return Err(format!(
            "unknown command /{name}. Type / to see the commands."
        ));
    };
    let text = if args.is_empty() {
        format!("Use the {name} skill.")
    } else {
        args.to_string()
    };
    app.turn(&text, Some(instructions))
}
