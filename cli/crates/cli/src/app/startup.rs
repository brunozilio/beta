use builtin::hooks::{compaction, guardrails, prompted};
use builtin::project::{self, Found};
use builtin::signin::Signins;
use builtin::store::Store;
use builtin::tools::lsp::bundle::{Bundle, Bundled};
use builtin::tools::placed::Placed;
use builtin::tools::{connector, lsp};
use commands::Host;
use harness::Parts;
use sdk::ports::{Environment, Http};
use sdk::{Instance, Provider};
use std::path::Path;
use std::sync::Arc;
use telemetry::Exporter;

pub(crate) use super::machine::{home, platform, speak, stores};

pub type Providers = Vec<Arc<dyn Provider>>;

pub fn parts<'a>(
    providers: Vec<Instance<'a>>,
    services: &connector::Shared,
    host: &Host,
    (own, brought): (Found, &project::Brought),
    config: &json::Value,
    mode: &builtin::modes::Current,
) -> Parts<'a> {
    let trees = toolbox::tasks::repositories(Path::new(&host.home), Path::new(&host.root));
    let placed = Placed::new(&trees, mode.contained());
    let inside = mode.contained().inside();
    let mut tools = builtin::tools::all_in(&placed);
    let (search, searching) = builtin::tools::web_search::pair();
    tools.push(search);
    tools.extend(connector::tools(services));
    let (more, heard) = super::paired::paired(host, config, &placed);
    tools.extend(more);
    let (advisor, told) = builtin::tools::advisor::pair();
    tools.push(advisor);
    tools.extend(builtin::mail::tools(&host.home));
    tools.extend(project::tools(brought));
    let held = guardrails::checkouts(host.lent.files, &host.root);
    let mut reminded = builtin::hooks::reminders::all(&host.platform, held.clone());
    reminded.extend(heard);
    let heard = builtin::hooks::reminders::split(reminded);
    let user = host.env.var("HOME").unwrap_or_default();
    let guards = guardrails::held(held, config, (&user, &host.home), inside);
    let mut hooks = guards.hooks;
    hooks.push(guardrails::store(&host.home, &user, inside));
    let reviewed = toolbox::tasks::reviewed(Path::new(&host.home), Path::new(&host.root));
    let reviewed = reviewed.map(|path| path.to_string_lossy().into_owned());
    hooks.extend(reviewed.map(guardrails::publishing));
    if host.config.as_ref().is_some_and(super::sandbox::on) {
        hooks.push(guardrails::sandboxed());
    }
    hooks.extend(project::hooks(brought));
    hooks.push(searching);
    hooks.push(builtin::modes::judge(mode));
    hooks.splice(0..0, builtin::modes::told(mode));
    hooks.splice(0..0, told);
    hooks.splice(0..0, builtin::hooks::language::hooks());
    hooks.splice(0..0, builtin::hooks::widened::hooks());
    hooks.splice(0..0, builtin::hooks::system::hooks());
    hooks.splice(0..0, builtin::hooks::housed::hook(&host.root, &trees));
    hooks.insert(0, builtin::hooks::stopped::hook());
    hooks.extend(builtin::hooks::isolated::hooks());
    hooks.extend(heard);
    hooks.extend(std::iter::once(prompted()).chain(compaction()));
    hooks.extend(super::machine::stored(&host.home));
    hooks.extend(builtin::hooks::limits(config));
    if let Some(veil) = veil(host, config) {
        hooks.extend(builtin::veil::hooks(veil));
    }
    hooks.extend(builtin::mail::hooks(&host.home));
    hooks.push(builtin::hooks::continued::hook());
    Parts {
        providers,
        tools,
        agents: project::agents(builtin::agents::all(), own.agents),
        skills: project::skills(builtin::skills::all(), own.skills),
        models: Some(Box::new(
            builtin::agents::choices::Choices::new(brought.tiers.clone())
                .with_roles(&brought.roles),
        )),
        agent_options: vec![builtin::hooks::isolated::option()],
        agent_about: Some(builtin::prompts::AGENT_ABOUT),
        hooks,
    }
}

pub(crate) fn veil(host: &Host, config: &json::Value) -> Option<builtin::veil::Veil> {
    let key = builtin::veil::key(host.lent.vault, host.random).ok()?;
    Some(builtin::veil::Veil::new(&key, config))
}

pub fn languages(parts: &mut Parts, servers: lsp::Servers, bundles: Vec<Bundle>) -> Bundled {
    let bundled = !bundles.is_empty();
    let languages = Bundled { servers, bundles };
    let diagnostics = builtin::hooks::reminders::diagnostics(&languages.servers, bundled);
    parts.tools.extend(lsp::tools(&languages.servers, bundled));
    let hooks = builtin::hooks::reminders::split(diagnostics.into_iter().collect());
    parts.hooks.extend(hooks);
    languages
}

pub fn tracer<'a>(
    store: &dyn Store,
    http: &'a dyn Http,
    env: &dyn Environment,
) -> Result<Option<Exporter<'a>>, String> {
    let telemetry = super::telemetry::settings(store.config()?.as_ref(), env)?;
    Ok(telemetry.map(|telemetry| Exporter::new(telemetry, http)))
}

pub(crate) type Everything<'a> = (Parts<'a>, Bundled, Vec<String>, Signins<'a>);

pub(crate) fn everything<'a>(
    (providers, brought): (Providers, &project::Brought),
    services: &connector::Shared,
    host: &'a Host<'a>,
    (config, folders): (&json::Value, &[String]),
    mode: &builtin::modes::Current,
) -> Result<Everything<'a>, String> {
    let signins = Signins::load(host.config.as_ref(), host.lent.vault, host.env)?;
    let providers = signins.instances(providers)?;
    let home = host.env.var("HOME").unwrap_or_default();
    let own = super::workspace::brought(&host.home, folders);
    let gathered = project::gathered(host.lent.files, &own, &home);
    let mut own = project::layered(project::offered(brought), gathered);
    let mut problems = std::mem::take(&mut own.problems);
    let mut parts = parts(providers, services, host, (own, brought), config, mode);
    super::trust::forgetful(&mut parts.hooks, folders);
    let servers = lsp::Servers::new(lsp::load(config)?).trusting(!folders.is_empty());
    let languages = languages(&mut parts, servers, lsp::bundle::carried());
    use builtin::hooks::reminders::{NAMES, REMINDERS, reminder_problems};
    problems.extend(reminder_problems(config.get(REMINDERS), &NAMES));
    let own = browser::enabled();
    if own || browser::relayed::offered() {
        parts.tools.extend(browser::tools(None));
    }
    if own {
        browser::start();
    }
    Ok((parts, languages, problems, signins))
}

pub(crate) fn browsing(home: &str) {
    let person = super::machine::personal();
    if let Some(home) = super::machine::browser_home(person.as_ref(), home) {
        browser::configure(home);
    }
}

#[cfg(test)]
mod tests;
