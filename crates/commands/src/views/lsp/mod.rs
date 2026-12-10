mod listing;
mod recommend;

pub use recommend::offer;

use crate::app::App;
use crate::views::panel;
use builtin::tools::lsp::bundle::{self, Bundle, IGNORED, NEVER, PLATFORM, RECOMMENDATIONS, State};
use builtin::tools::lsp::load;
use json::Value;

const LSP: &str = "lsp";
const SECTIONS: [&str; 4] = [LSP, NEVER, RECOMMENDATIONS, IGNORED];
const USAGE: &str = "use /lsp to list the language servers, /lsp <language> to install one or /lsp remove <language>";
const NOT_CARRIED: &str =
    "This build of beta carries no language server; build it with make compile to bundle them.";

pub fn handle(app: &mut App, args: &str) -> Result<(), String> {
    if app.languages.bundles.is_empty() {
        return panel::show(app, "Language servers", &[NOT_CARRIED]);
    }
    let words: Vec<&str> = args.split_whitespace().collect();
    match words.as_slice() {
        [] => listing::choose(app),
        ["remove", language] => remove(app, &found(app, language)?),
        [language] => install(app, &found(app, language)?),
        _ => Err(USAGE.to_string()),
    }
}

fn found(app: &App, language: &str) -> Result<Bundle, String> {
    app.languages.find(language).ok_or_else(|| {
        let names: Vec<&str> = app
            .languages
            .bundles
            .iter()
            .map(|each| each.language)
            .collect();
        format!(
            "there is no bundled {language} language server; use one of: {}",
            names.join(", ")
        )
    })
}

pub fn config(app: &App) -> Value {
    let kept = |key: &&str| Some((key.to_string(), app.session.section(key)?.clone()));
    Value::Object(SECTIONS.iter().filter_map(kept).collect())
}

pub fn state(app: &App, bundle: &Bundle) -> State {
    bundle::state(bundle, &config(app), &app.host.home, app.host.shell)
}

fn others(app: &App, language: &str) -> Vec<(String, Value)> {
    let listed = app.session.section(LSP).and_then(Value::as_object);
    let kept = listed
        .unwrap_or_default()
        .iter()
        .filter(|(name, _)| name != language);
    kept.cloned().collect()
}

fn keep(app: &mut App, listed: Vec<(String, Value)>) -> Result<(), String> {
    let value = Value::Object(listed);
    let servers = load(&Value::Object(vec![(LSP.to_string(), value.clone())]))?;
    let kept = (!servers.is_empty()).then_some(value);
    app.session.set_section(LSP, kept)?;
    app.languages.servers.set(servers);
    Ok(())
}

pub fn install(app: &mut App, bundle: &Bundle) -> Result<(), String> {
    let manifest = bundle.manifest()?;
    let named = format!("{} {}", manifest.server, manifest.version);
    let label = bundle.label;
    match state(app, bundle) {
        State::Missing(why) => {
            return Err(format!(
                "the {label} language server {why}; install it, then run /lsp {} again",
                bundle.language
            ));
        }
        State::Installed(version) if version == manifest.version => {
            return app.console.brief(&format!(
                "The {label} language server is already installed ({named})."
            ));
        }
        _ => {}
    }
    app.console.brief(&format!(
        "Installing the {label} language server ({named})…"
    ))?;
    let host = app.host;
    let done = bundle::install((host.files, host.shell), bundle, &host.home, PLATFORM);
    let mut listed = others(app, bundle.language);
    listed.push((bundle.language.to_string(), done?.entry));
    keep(app, listed)?;
    app.console.brief(&format!(
        "Installed the {label} language server ({named}). code_nav answers for {} files now.",
        bundle.extensions.join(" ")
    ))
}

pub fn remove(app: &mut App, bundle: &Bundle) -> Result<(), String> {
    let State::Installed(_) = state(app, bundle) else {
        return Err(format!(
            "the bundled {} language server is not installed; list them with /lsp",
            bundle.label
        ));
    };
    bundle::remove(app.host.shell, bundle, &app.host.home)?;
    keep(app, others(app, bundle.language))?;
    app.console
        .brief(&format!("Removed the {} language server.", bundle.label))
}
