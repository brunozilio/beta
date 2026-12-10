use super::App;
use crate::screen::{Announced, Screen};
use builtin::tools::connector;
use harness::{Host, Parts, Session};
use sdk::ports::Files;
use sdk::{Guardrail, Platform};
use std::cell::RefCell;
use std::env;
use std::io::IsTerminal;
use std::path::Path;
use std::rc::Rc;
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

pub fn parts(services: &connector::Shared) -> Parts {
    let mut tools = builtin::tools::all();
    tools.extend(connector::tools(services));
    Parts {
        providers: llm::registry::registry(),
        tools,
        agents: builtin::agents::all(),
        skills: builtin::skills::all(),
        modes: builtin::modes::all(),
    }
}

fn checkouts(files: &dyn Files, root: &str) -> Vec<String> {
    let root = files.real(root);
    let inside = files.list(&root).unwrap_or_default();
    let folders = inside.into_iter().filter(|each| each.folder);
    std::iter::once(root.clone())
        .chain(folders.map(|each| each.path))
        .filter(|folder| files.exists(&format!("{folder}/.git/HEAD")))
        .collect()
}

pub fn rails(files: &dyn Files, root: &str) -> Vec<Box<dyn Guardrail>> {
    let mut rails = guardrails::standard();
    rails.push(Box::new(guardrails::Worktrees {
        checkouts: checkouts(files, root),
    }));
    rails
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
    let host = Host {
        files: &machine.files,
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
    let services = Rc::new(RefCell::new(connector::load(
        host.files, &config, &variable,
    )?));
    let mut parts = parts(&services);
    if browser::enabled() {
        parts.tools.extend(browser::tools(None));
        browser::start();
    }
    let session = Session::open(parts, rails(host.files, &host.root), &host)?;
    let mut app = App::new(ui, &screen, &host, (session, services), interactive);
    app.welcome(&host.root)?;
    app.repl()
}
