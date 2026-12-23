use super::startup::everything;
use crate::trail::Trail;
use builtin::hooks::guardrails::checkouts;
use builtin::hooks::shelled::Shelled;
use builtin::project::settings::{self, Layers};
use builtin::signin::Signins;
use builtin::signin::{KEY_VARIABLE, TOKEN_VARIABLE};
use builtin::store::Store;
use builtin::tools::environment::Passed;
use builtin::tools::lsp::bundle::Bundled;
use builtin::tools::{coauthor, connector, run_command};
use commands::Host;
use harness::Session;
use json::Value;
use local::sandbox::Sandbox;
use sdk::Provider;
use sdk::ports::Files;
use std::env;
use std::path::Path;
use std::sync::Arc;

pub struct Prepared {
    pub root: String,
    pub folders: Vec<String>,
    pub config: Value,
    pub hooks: Value,
    pub problems: Vec<String>,
    pub passed: Passed,
    pub lending: Vec<String>,
    pub sandbox: Option<Sandbox>,
    pub given: Vec<(String, Value)>,
    pub trail: Arc<Trail>,
}

impl Prepared {
    pub fn machine(&self) -> Arc<local::Machine> {
        let machine = local::Machine::new(self.passed.variables.clone());
        Arc::new(machine.confined(self.sandbox.clone()))
    }
}

pub struct Laid {
    pub config: Value,
    pub hooks: Value,
    pub problems: Vec<String>,
}

pub fn folders(files: &dyn Files, root: &str) -> Vec<String> {
    let root = files.real(root);
    let others = checkouts(files, &root)
        .into_iter()
        .filter(|each| *each != root);
    std::iter::once(root.clone()).chain(others).collect()
}

pub fn repositories(files: &dyn Files, root: &str, trusted: bool) -> Vec<String> {
    match trusted {
        true => folders(files, root),
        false => Vec::new(),
    }
}

pub fn brought(home: &str, folders: &[String]) -> Vec<String> {
    let home = Path::new(home);
    let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
    let written = |folder: &&String| toolbox::tasks::holding(&home, Path::new(folder)).is_none();
    folders.iter().filter(written).cloned().collect()
}

pub fn laid(files: &dyn Files, folders: &[String], user: &Value) -> Laid {
    let Layers { found, problems } = settings::layers(files, folders);
    let only = settings::layered(&Value::Null, &found);
    Laid {
        config: settings::layered(user, &found),
        hooks: only
            .get("hooks")
            .cloned()
            .unwrap_or(Value::Array(Vec::new())),
        problems,
    }
}

pub fn environment(
    config: &Value,
    withheld: &[String],
    variables: Vec<(String, String)>,
) -> Result<Passed, String> {
    let withheld: Vec<&str> = withheld.iter().map(String::as_str).collect();
    builtin::tools::environment::passed(config, &withheld, variables)
}

const CREDENTIALS: [&str; 2] = [KEY_VARIABLE, TOKEN_VARIABLE];

pub fn lent(providers: &[Arc<dyn Provider>], configs: &[&Value]) -> Vec<String> {
    let named = |provider: &Arc<dyn Provider>| {
        let id = provider.info().id;
        let schema = provider.settings().iter();
        let default = schema.filter(|setting| CREDENTIALS.contains(&setting.key));
        let given = configs.iter().flat_map(move |config| {
            let own = config.get("settings").and_then(|all| all.get(id));
            let named = CREDENTIALS.map(|key| own.and_then(|own| own.get(key)));
            named.into_iter().flatten().filter_map(Value::as_str)
        });
        let names = default.map(|setting| setting.default).chain(given);
        names.map(str::to_string).collect::<Vec<String>>()
    };
    let names = providers.iter().flat_map(named);
    let names = names.filter(|name| !name.is_empty());
    let signed = providers
        .iter()
        .map(|provider| builtin::signin::variable(provider.info().id));
    names.chain(signed).collect()
}

pub fn current() -> Result<String, String> {
    let root = env::current_dir()
        .map_err(|error| format!("the current folder is not readable: {error}"))?;
    Ok(root.to_string_lossy().into_owned())
}

pub fn prepare(
    store: &dyn Store,
    home: &str,
    (providers, secrets): (&[Arc<dyn Provider>], &[String]),
    (root, trusted): (String, bool),
) -> Result<Prepared, String> {
    local::private_folder(Path::new(home))?;
    let user = store.config()?.unwrap_or(Value::Null);
    let folders = repositories(&local::files::Files, &root, trusted);
    let Laid {
        config,
        hooks,
        problems,
    } = laid(&local::files::Files, &brought(home, &folders), &user);
    let lending = lent(providers, &[&user, &config]);
    let withheld = [&lending[..], secrets].concat();
    let mut passed = environment(&config, &withheld, variables())?;
    let mut problems = problems;
    let shell = local::shell::Shell::new(passed.variables.clone());
    match coauthor::install(&local::files::Files, &shell, home) {
        Ok(folder) => coauthor::hooked(&mut passed.variables, &folder),
        Err(problem) => problems.push(problem),
    }
    let agent = (remote::process::within(), "agent".to_string());
    passed.variables.push(agent);
    let named = remote::process::home_variable();
    if env::var_os(&named).is_some() && !passed.variables.iter().any(|(name, _)| *name == named) {
        passed.variables.push((named, home.to_string()));
    }
    let sandbox = super::sandbox::of(&user, (&root, home), &passed.variables)?;
    let sandbox = sandbox.map(|sandbox| {
        let (sandbox, told) = sandbox.settled();
        problems.extend(told);
        sandbox
    });
    Ok(Prepared {
        trail: Trail::attached(home, &root),
        sandbox,
        root,
        folders,
        config,
        hooks,
        problems,
        passed,
        lending,
        given: Vec::new(),
    })
}

fn variables() -> Vec<(String, String)> {
    let all = env::vars_os();
    let text =
        all.filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)));
    text.collect()
}

pub(crate) struct Opened<'a> {
    pub session: Session<'a>,
    pub signins: Signins<'a>,
    pub shelled: Shelled,
    pub languages: Bundled,
    pub problems: Vec<String>,
    pub commands: run_command::Queue,
    pub mode: builtin::modes::Current,
}

impl<'a> Opened<'a> {
    pub(crate) fn started(
        self,
        services: connector::Shared,
        catalog: commands::views::connectors::catalog::Catalog,
    ) -> commands::Started<'a> {
        (
            self.session,
            self.signins,
            self.shelled,
            services,
            self.languages,
            catalog,
            self.commands,
            self.mode,
        )
    }
}

pub(crate) type Launched<'p> = (
    &'p Prepared,
    Option<&'p super::launching::Launchers>,
    super::reacher::Reaching,
);

pub(crate) fn session<'a>(
    plugged: (Vec<Arc<dyn Provider>>, &builtin::project::Brought),
    services: &connector::Shared,
    host: &'a Host<'a>,
    (prepared, launchers, reaching): Launched,
) -> Result<Opened<'a>, String> {
    let folders = (&prepared.config, prepared.folders.as_slice());
    let mode = builtin::modes::Current::default();
    if super::sandbox::contains(host.config.as_ref(), prepared.sandbox.as_ref()) {
        mode.contained().begin();
    }
    if prepared.sandbox.is_some() {
        mode.contained().enter();
    }
    prepared.trail.contained_by(mode.contained());
    crate::station::offer(prepared.sandbox.as_ref(), &host.home);
    let reaching = reaching.guarded(super::guest::visiting(&prepared.trail));
    let (mut parts, languages, problems, signins) =
        everything(plugged, services, host, folders, &mode)?;
    parts.hooks.extend(builtin::background::hooks(
        launchers.map(|(launcher, _)| Arc::clone(launcher)),
        &host.home,
    ));
    parts.agent_options.push(builtin::background::option());
    reaching.fit(&mut parts);
    let (tool, commands) = run_command::tool();
    parts.tools.push(tool);
    if let Some((_, desk)) = launchers {
        parts.tools.extend(builtin::tools::workflow::tools(desk));
    }
    let shelled = Shelled::default();
    parts.hooks.extend(shelled.hooks());
    parts.hooks.push(builtin::store::configured_for(
        crate::app::machine::personal(),
        &host.home,
        prepared.given.clone(),
    ));
    parts.hooks.extend(crate::trail::hooks(&prepared.trail));
    parts
        .hooks
        .push(super::guest::hook(&prepared.trail, reaching.own_browser()));
    parts.hooks.push(super::guest::unattended(&prepared.trail));
    let user = host.config.as_ref().and_then(|config| config.get("hooks"));
    let hooked = builtin::hooks::commands::hooks(&host.home, user, &prepared.hooks)?;
    builtin::hooks::commands::insert(&mut parts.hooks, hooked);
    let mut session = Session::open(parts, &host.core)?;
    if signins.migrated() {
        commands::signing::keep(&mut session, &signins)?;
    }
    Ok(Opened {
        session,
        signins,
        shelled,
        languages,
        problems,
        commands,
        mode,
    })
}

#[cfg(test)]
mod tests;
