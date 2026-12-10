use super::App;
use crate::screen::{Announced, Screen};
use builtin::tools::connector;
use harness::{Host, Parts, Session};
use sdk::Platform;
use sdk::ports::Files;
use std::env;
use std::io::IsTerminal;
use std::path::Path;
use std::sync::{Arc, Mutex};
use ui::terminal::Terminal;

const HOME_VARIABLE: &str = "BETA_HOME";

fn home() -> Result<String, String> {
    if let Ok(chosen) = env::var(HOME_VARIABLE) {
        return Ok(chosen);
    }
    let home = env::var("HOME")
        .map_err(|_| format!("set HOME or {HOME_VARIABLE} to choose where the settings live"))?;
    Ok(format!("{home}/.beta"))
}

pub fn parts(services: &connector::Shared, host: &Host) -> Parts {
    let mut tools = builtin::tools::all();
    tools.extend(connector::tools(services));
    Parts {
        providers: builtin::ai_providers::registry::registry(),
        tools,
        agents: builtin::agents::all(),
        skills: builtin::skills::all(),
        modes: builtin::modes::all(),
        guardrails: builtin::hooks::guardrails::all(checkouts(host.files, &host.root)),
        reminders: builtin::hooks::reminders::all(&host.platform),
        styles: builtin::styles::all(),
        prompts: builtin::prompts::standard(),
    }
}

pub fn checkouts(files: &dyn Files, root: &str) -> Vec<String> {
    let root = files.real(root);
    let inside = files.list(&root).unwrap_or_default();
    let folders = inside.into_iter().filter(|each| each.folder);
    std::iter::once(root.clone())
        .chain(folders.map(|each| each.path))
        .filter(|folder| files.exists(&format!("{folder}/.git/HEAD")))
        .collect()
}

pub fn run() -> Result<(), String> {
    sys::brand::detect();
    let interactive = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let home = home()?;
    local::private_folder(Path::new(&home))?;
    let root = env::current_dir()
        .map_err(|error| format!("the current folder is not readable: {error}"))?;
    let machine = local::Machine::new();
    let ui = Arc::new(Mutex::new(Terminal::open(Vec::new())));
    let screen = Screen::new(Arc::clone(&ui));
    let browser = Announced {
        real: &machine.browser,
        screen: &screen,
    };
    let store = builtin::store::JsonFiles {
        files: &machine.files,
        home: home.clone(),
    };
    let host = Host {
        files: &machine.files,
        store: &store,
        shell: &machine.shell,
        front: &screen,
        http: &machine.http,
        clock: &machine.clock,
        random: &machine.random,
        browser: &browser,
        callback: &machine.callback,
        platform: Platform {
            os: env::consts::OS.to_string(),
            arch: env::consts::ARCH.to_string(),
        },
        root: root.to_string_lossy().into_owned(),
        home,
    };
    browser::configure(Path::new(&host.home));
    let variable = crate::views::connectors::variable;
    let config = format!("{}/config.json", host.home);
    let services = connector::Shared::new(connector::load(host.files, &config, &variable)?);
    let mut parts = parts(&services, &host);
    if browser::enabled() {
        parts.tools.extend(browser::tools(None));
        browser::start();
    }
    let session = Session::open(parts, &host)?;
    let mut app = App::new(ui, &screen, &host, (session, services), interactive);
    app.welcome(&host.root)?;
    app.repl()
}
