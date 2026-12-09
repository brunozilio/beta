use crate::app::App;
use crate::mock;
use crate::screen::lock;
use std::io::Write;
use std::sync::atomic::Ordering;
use ui::theme;

const METER_CELLS: usize = 30;
pub const EFFORTS: [&str; 3] = ["low", "medium", "high"];
pub const COMMANDS: [(&str, &str); 14] = [
    ("help", "list the commands"),
    ("clear", "start a new conversation"),
    ("context", "show how full the context window is"),
    ("status", "show the model, mode, session and providers"),
    ("model", "choose the model"),
    ("effort", "choose how hard the model thinks"),
    ("login", "connect a provider: /login <provider> [api key]"),
    ("logout", "disconnect a provider"),
    ("resume", "continue an earlier conversation"),
    ("skills", "list the skills"),
    (
        "btw",
        "ask a side question that stays out of the conversation",
    ),
    ("trust", "use this folder's config.toml after reading it"),
    ("demo", "play a scenario on the mock model"),
    ("exit", "leave"),
];

pub fn handle<W: Write + Send>(app: &mut App<W>, input: &str) -> Result<(), String> {
    if input.is_empty() {
        return Ok(());
    }
    let Some(command) = input.strip_prefix('/') else {
        return app.turn(input, None);
    };
    let (name, args) = command.split_once(' ').unwrap_or((command, ""));
    let args = args.trim();
    match name {
        "help" => help(app),
        "clear" => clear(app),
        "context" => context(app),
        "status" => status(app),
        "model" => model(app, args),
        "effort" => effort(app, args),
        "login" => login(app, args),
        "logout" => logout(app, args),
        "resume" => resume(app, args),
        "skills" => table(app, &app.session.skills()),
        "trust" => trust(app),
        "demo" => demo(app, args),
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

fn help<W: Write + Send>(app: &App<W>) -> Result<(), String> {
    let mut rows = COMMANDS.to_vec();
    rows.extend(app.session.skills());
    table(app, &rows)
}

fn clear<W: Write + Send>(app: &mut App<W>) -> Result<(), String> {
    app.session.clear();
    lock(&app.ui).clear()?;
    app.menus(&[]);
    app.screen.notice("Started a new conversation.")
}

fn context<W: Write + Send>(app: &App<W>) -> Result<(), String> {
    let (used, window) = (app.session.used(), app.session.window());
    let theme = *lock(&app.ui).theme();
    let meter = theme::meter(&theme, used, window, METER_CELLS);
    let (used, window) = (theme::format_tokens(used), theme::format_tokens(window));
    app.screen.notice(&format!(
        "{meter} {used} of {window} tokens · {}%",
        app.context_percent()
    ))
}

fn status<W: Write + Send>(app: &App<W>) -> Result<(), String> {
    let session = &app.session;
    let modes = session.modes();
    let mode = session.mode().load(Ordering::SeqCst) % modes.len().max(1);
    let connected: Vec<&str> = session
        .providers()
        .iter()
        .filter(|each| each.connected)
        .map(|each| each.info.id)
        .collect();
    let lines = [
        format!("model      {}", session.model()),
        format!("effort     {}", session.effort()),
        format!(
            "mode       {}",
            modes.get(mode).map_or("", |(name, _)| name)
        ),
        format!("session    {}", session.id()),
        format!("connected  {}", connected.join(", ")),
        format!("settings   {}", session.config_path()),
        format!("project    {}", project(app)),
    ];
    app.screen.notice(&lines.join("\n"))
}

fn project<W: Write + Send>(app: &App<W>) -> String {
    let path = app.session.project_path();
    match app.session.untrusted() {
        Some(_) => format!("{path} (not in use; /trust turns it on)"),
        None => path,
    }
}

fn trust<W: Write + Send>(app: &mut App<W>) -> Result<(), String> {
    let path = app.session.project_path();
    let Some(text) = app.session.untrusted().map(str::to_string) else {
        return app.session.trust();
    };
    app.screen
        .notice(&format!("{path}\n\n{}", text.trim_end()))?;
    let title = "Use this file? Its hooks run commands and its settings can redirect sign-ins.";
    let picked = lock(&app.ui).pick(title, &["Yes, I read it", "No"], Vec::new())?;
    if picked != Some(0) {
        return app.screen.notice(&format!("{path} stays off."));
    }
    app.session.trust()?;
    app.screen.notice(&format!("{path} is now in use."))
}

fn model<W: Write + Send>(app: &mut App<W>, wanted: &str) -> Result<(), String> {
    if !wanted.is_empty() {
        app.session.set_model(wanted)?;
        return app.screen.notice(&format!("Model set to {wanted}"));
    }
    let (models, problems) = app.session.models();
    for problem in &problems {
        app.screen
            .notice(&format!("Could not list models: {problem}"))?;
    }
    let ids: Vec<String> = models.iter().map(|model| model.id.clone()).collect();
    app.menus(&ids);
    let labels: Vec<&str> = ids.iter().map(String::as_str).collect();
    let picked = lock(&app.ui).pick("Choose a model", &labels, Vec::new())?;
    match picked.and_then(|at| ids.get(at)) {
        Some(id) => model(app, id),
        None => app.screen.notice(&format!(
            "Models: {}. Pick one with /model <id>.",
            ids.join(", ")
        )),
    }
}

fn effort<W: Write + Send>(app: &mut App<W>, wanted: &str) -> Result<(), String> {
    if !EFFORTS.contains(&wanted) {
        return Err(format!("choose one of: {}", EFFORTS.join(", ")));
    }
    app.session.set_effort(wanted)?;
    app.screen.notice(&format!("Effort set to {wanted}"))
}

fn login<W: Write + Send>(app: &mut App<W>, args: &str) -> Result<(), String> {
    let (id, key) = args.split_once(' ').unwrap_or((args, ""));
    if id.is_empty() {
        let providers = app.session.providers();
        let line = |each: &harness::Listed| {
            let mark = if each.connected { "connected" } else { "" };
            format!("{:<26} {:<36} {mark}", each.info.id, each.info.label)
        };
        let lines: Vec<String> = providers.iter().map(line).collect();
        return app.screen.notice(&format!(
            "{}\nConnect one with /login <provider>.",
            lines.join("\n")
        ));
    }
    let name: String = id
        .chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() {
                letter.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect();
    let variable = format!("{name}_API_KEY");
    let key = if key.is_empty() {
        std::env::var(&variable).unwrap_or_default()
    } else {
        key.to_string()
    };
    let fields = [("key".to_string(), key)];
    app.session.connect(id, &fields).map_err(|error| {
        format!("{error} (an API key can also come from the {variable} variable)")
    })?;
    app.menus(&[]);
    app.screen
        .notice(&format!("Connected {id}. Choose a model with /model."))
}

fn logout<W: Write + Send>(app: &mut App<W>, id: &str) -> Result<(), String> {
    if id.is_empty() {
        return Err("name the provider: /logout <provider>".to_string());
    }
    app.session.disconnect(id)?;
    app.screen.notice(&format!("Disconnected {id}."))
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

fn demo<W: Write + Send>(app: &mut App<W>, name: &str) -> Result<(), String> {
    let names: Vec<&str> = mock::SCENARIOS.iter().map(|each| each.name).collect();
    if !names.contains(&name) {
        return Err(format!("choose a scenario: {}", names.join(", ")));
    }
    if app.session.model() != mock::MODEL {
        return Err(format!(
            "the scenarios play on the mock model; switch with /model {}",
            mock::MODEL
        ));
    }
    app.turn(&format!("demo {name}"), None)
}

fn skill<W: Write + Send>(app: &mut App<W>, name: &str, args: &str) -> Result<(), String> {
    let Some(instructions) = app.session.skill(name) else {
        return Err(format!(
            "unknown command /{name}. Type /help to list the commands."
        ));
    };
    let text = if args.is_empty() {
        format!("Use the {name} skill.")
    } else {
        args.to_string()
    };
    app.turn(&text, Some(instructions))
}
