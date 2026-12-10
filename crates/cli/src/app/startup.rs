use super::launcher::{self, Detacher};
use super::phone::{self, Phone, Started};
use super::workspace::{self, Prepared, prepare};
use super::{Hub, Repl};
use crate::screen::{Announced, Board, Outlet, PhoneOut, Screen, Ui, Work, lock};
use builtin::project::{self, Found};
use builtin::telemetry::Exporter;
use builtin::tools::lsp::bundle::{Bundle, Bundled};
use builtin::tools::{connector, lsp};
use commands::App;
use harness::{Host, Parts, Session};
use sdk::ports::{Environment, Files, Http, Store};
use sdk::{Platform, Tracer};
use std::env;
use std::io::IsTerminal;
use std::path::Path;
use std::sync::{Arc, Mutex};
use ui::terminal::{Out, Terminal};

const HOME_VARIABLE: &str = "BETA_HOME";

fn home() -> Result<String, String> {
    if let Ok(chosen) = env::var(HOME_VARIABLE) {
        return Ok(chosen);
    }
    let home = env::var("HOME")
        .map_err(|_| format!("set HOME or {HOME_VARIABLE} to choose where the settings live"))?;
    Ok(format!("{home}/.beta"))
}

pub fn parts(services: &connector::Shared, host: &Host, own: Found) -> Parts {
    let mut tools = builtin::tools::all();
    tools.extend(connector::tools(services));
    let (monitor, heard) = builtin::tools::monitor::pair();
    tools.push(monitor);
    let mut reminders = builtin::hooks::reminders::all(&host.platform);
    reminders.push(heard);
    Parts {
        providers: builtin::ai_providers::registry::registry(),
        tools,
        agents: project::agents(builtin::agents::all(), own.agents),
        skills: project::skills(builtin::skills::all(), own.skills),
        modes: builtin::modes::all(),
        guardrails: builtin::hooks::guardrails::all(
            checkouts(host.files, &host.root),
            &host.env.var("HOME").unwrap_or_default(),
        ),
        reminders,
        styles: builtin::styles::all(),
        prompts: builtin::prompts::standard(),
    }
}

pub fn languages(parts: &mut Parts, servers: lsp::Servers, bundles: Vec<Bundle>) -> Bundled {
    let bundled = !bundles.is_empty();
    let languages = Bundled {
        servers,
        bundles,
        touched: Default::default(),
    };
    let reminders = builtin::hooks::reminders::diagnostics(&languages.servers, bundled);
    let touches = builtin::hooks::reminders::touches(&languages.touched, &languages.bundles);
    parts.tools.extend(lsp::tools(&languages.servers, bundled));
    parts.reminders.extend(reminders.into_iter().chain(touches));
    languages
}

pub fn checkouts(files: &dyn Files, root: &str) -> Vec<String> {
    let root = files.real(root);
    let inside = files.list(&root).unwrap_or_default();
    let folders = inside.into_iter().filter(|each| each.folder);
    std::iter::once(root.clone())
        .chain(folders.map(|each| each.path))
        .filter(|folder| repository(files, folder))
        .collect()
}

fn repository(files: &dyn Files, folder: &str) -> bool {
    files.exists(&format!("{folder}/.git/HEAD")) || submodule(files, folder)
}

fn submodule(files: &dyn Files, folder: &str) -> bool {
    let pointer = files.read(&format!("{folder}/.git")).unwrap_or_default();
    let Some(gitdir) = pointer.trim().strip_prefix("gitdir:") else {
        return false;
    };
    let gitdir = gitdir.trim().trim_end_matches('/');
    let parent = gitdir.rsplit('/').nth(1);
    gitdir.contains(".git/modules/") && parent != Some("worktrees")
}

fn proxy_note(held: &[String], home: &str) -> Option<String> {
    let names = held.join(", ");
    let quoted: Vec<String> = held.iter().map(|name| format!("\"{name}\"")).collect();
    let (its, it) = if held.len() == 1 {
        ("its address holds", "it")
    } else {
        ("their addresses hold", "them")
    };
    (!held.is_empty()).then(|| {
        format!(
            "commands start without {names} because {its} a user and password; list {} under \"environment\" in {home}/config.json to pass {it}",
            quoted.join(", ")
        )
    })
}

pub fn tracer<'a>(
    store: &dyn Store,
    http: &'a dyn Http,
    env: &dyn Environment,
) -> Result<Option<Exporter<'a>>, String> {
    let telemetry = builtin::telemetry::settings(store.config()?.as_ref(), env)?;
    Ok(telemetry.map(|telemetry| Exporter::new(telemetry, http)))
}

fn everything(
    services: &connector::Shared,
    host: &Host,
    config: &json::Value,
) -> Result<(Parts, Bundled, Vec<String>), String> {
    let mut own = project::gathered(host.files, &workspace::folders(host.files, &host.root));
    let problems = std::mem::take(&mut own.problems);
    let mut parts = parts(services, host, own);
    let servers = lsp::Servers::new(lsp::load(config)?);
    let languages = languages(&mut parts, servers, lsp::bundle::carried());
    if browser::enabled() {
        parts.tools.extend(browser::tools(None));
        browser::start();
    }
    Ok((parts, languages, problems))
}

pub fn run() -> Result<(), String> {
    sys::brand::detect();
    match phone::started() {
        Started::Daemon => phone::daemon(&home()?),
        started => open(started),
    }
}

fn front(machine: &Arc<local::Machine>) -> (Ui<Out>, Screen<Out>) {
    let ui = Arc::new(Mutex::new(Terminal::open(Vec::new())));
    let screen = Screen::new(Arc::clone(&ui));
    let (machine, halted, told) = (Arc::clone(machine), screen.halted(), screen.told());
    let board: Board = Box::new(move || {
        Box::new(Work {
            machine: Arc::clone(&machine),
            halted: Arc::clone(&halted),
            told: Arc::clone(&told),
        })
    });
    lock(&ui).set_background(board());
    let link = screen.remote.clone();
    let outlet: Outlet<Out> = Box::new(move |phone| Box::new(PhoneOut::new(link.clone(), phone)));
    screen.mirror(outlet, board);
    (ui, screen)
}

fn stores(
    home: &str,
) -> (
    builtin::store::JsonFiles<'static>,
    builtin::store::JsonVault<'static>,
) {
    let store = builtin::store::JsonFiles {
        files: &local::files::Files,
        home: home.to_string(),
    };
    let vault = builtin::store::JsonVault {
        files: &local::files::Files,
        home: home.to_string(),
    };
    (store, vault)
}

fn platform() -> Platform {
    Platform {
        os: env::consts::OS.to_string(),
        arch: env::consts::ARCH.to_string(),
    }
}

fn detacher<'a>(
    machine: &'a local::Machine,
    home: &str,
    root: &str,
) -> Result<Detacher<'a>, String> {
    Ok(Detacher {
        shell: &machine.shell,
        program: program()?,
        home: home.to_string(),
        root: root.to_string(),
        environment: launcher::inherited(),
    })
}

fn program() -> Result<String, String> {
    let path = env::current_exe().map_err(|error| {
        format!("cannot find this program to start a background agent: {error}")
    })?;
    Ok(path.to_string_lossy().into_owned())
}

fn open(started: Started) -> Result<(), String> {
    let terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let interactive = terminal || started == Started::Phone;
    let home = home()?;
    let (store, vault) = stores(&home);
    let Prepared {
        root,
        config,
        hooks,
        problems: laid,
        passed,
    } = prepare(&store, &home)?;
    let machine = Arc::new(local::Machine::new(passed.variables));
    let exporter = tracer(&store, &machine.http, &machine.env)?;
    let (ui, screen) = front(&machine);
    let detacher = detacher(&machine, &home, &root)?;
    let browser = Announced {
        real: &machine.browser,
        screen: &screen,
    };
    let host = Host {
        files: &machine.files,
        store: &store,
        vault: &vault,
        shell: &machine.shell,
        front: &screen,
        http: &machine.http,
        clock: &machine.clock,
        random: &machine.random,
        browser: &browser,
        callback: &machine.callback,
        tracer: exporter.as_ref().map(|each| each as &dyn Tracer),
        launcher: Some(&detacher),
        env: &machine.env,
        platform: platform(),
        root,
        home,
    };
    browser::configure(Path::new(&host.home));
    let services = connector::Shared::new(connector::load(&config, host.env, host.vault)?);
    let (parts, languages, problems) = everything(&services, &host, &config)?;
    let mut session = Session::open(parts, &host)?;
    session.add_hooks(&hooks)?;
    screen.follow(session.mode());
    let remote = Phone::new(&screen, &host.home);
    let app = App::new(
        &screen,
        &host,
        (&Hub, &remote),
        (session, services, languages),
        interactive,
    );
    let problems = laid.into_iter().chain(problems).collect();
    let notes = shown(started, proxy_note(&passed.held, &host.home), problems);
    begin(
        Repl::new(ui, &screen, app),
        started,
        &remote,
        (&host.root, notes),
    )
}

fn shown(started: Started, proxy: Option<String>, problems: Vec<String>) -> Vec<String> {
    match started {
        Started::Terminal => proxy.into_iter().chain(problems).collect(),
        _ => Vec::new(),
    }
}

fn begin(
    mut repl: Repl<'_, Out>,
    started: Started,
    remote: &Phone<Out>,
    (root, mut notes): (&str, Vec<String>),
) -> Result<(), String> {
    match started {
        Started::Agent => return repl.app.session.detached(&phone::task()),
        Started::Phone => {
            crate::watching::resumed(&mut repl)?;
            phone::join(remote, &mut repl.app)?;
        }
        Started::Terminal => {
            let files = repl.app.host.files;
            notes.extend(crate::watching::awaken(files, &repl.app.host.home));
        }
        Started::Daemon => {}
    }
    repl.welcome(root, &notes)?;
    if started == Started::Phone {
        crate::watching::opened(&mut repl)?;
    }
    repl.repl()
}

#[cfg(test)]
mod tests {
    use super::proxy_note;
    use crate::app::workspace::environment;
    use sdk::ports::{Shell, Store};
    use testkit::Shelf;

    fn config(store: &Shelf) -> json::Value {
        store.config().unwrap().unwrap_or(json::Value::Null)
    }

    #[test]
    fn a_connector_token_never_reaches_a_command_and_an_allowed_variable_does() {
        let store = Shelf::default();
        store.configure(
            r#"{"environment":["JIRA_TOKEN","MAVEN_OPTS"],
            "connectors":[{"name":"jira","url":"https://jira.test","token":"JIRA_TOKEN"}]}"#,
        );
        let variables = vec![
            ("JIRA_TOKEN".to_string(), "s3cret".to_string()),
            ("MAVEN_OPTS".to_string(), "-Xmx1g".to_string()),
        ];
        let passed = environment(&config(&store), variables).unwrap();
        let shell = local::shell::Shell::new(passed.variables);
        let folder = std::env::temp_dir().to_string_lossy().into_owned();
        let out = shell.run("env", &folder, 5000).unwrap();
        assert!(out.text.contains("MAVEN_OPTS=-Xmx1g"));
        assert!(!out.text.contains("s3cret") && !out.text.contains("JIRA_TOKEN"));
    }

    #[test]
    fn without_a_configuration_only_the_defaults_pass() {
        let variables = vec![
            ("PATH".to_string(), "/bin".to_string()),
            ("BETA_HOME".to_string(), "/tmp/beta".to_string()),
        ];
        let passed = environment(&json::Value::Null, variables).unwrap();
        assert_eq!(
            passed.variables,
            vec![("PATH".to_string(), "/bin".to_string())]
        );
    }

    #[test]
    fn a_proxy_with_a_password_is_named_once_without_its_value() {
        let store = Shelf::default();
        let variables = vec![
            (
                "HTTPS_PROXY".to_string(),
                "http://bruno:s3cret@proxy.corp:8080".to_string(),
            ),
            ("NO_PROXY".to_string(), "localhost".to_string()),
        ];
        let passed = environment(&config(&store), variables).unwrap();
        assert_eq!(
            passed.variables,
            vec![("NO_PROXY".to_string(), "localhost".to_string())]
        );
        let note = proxy_note(&passed.held, "/home/bruno/.beta").unwrap();
        assert!(note.starts_with("commands start without HTTPS_PROXY because its address"));
        assert!(note.ends_with(
            "list \"HTTPS_PROXY\" under \"environment\" in /home/bruno/.beta/config.json to pass it"
        ));
        assert!(!note.contains("s3cret"));
        assert_eq!(proxy_note(&[], "/home/bruno/.beta"), None);
    }
}
