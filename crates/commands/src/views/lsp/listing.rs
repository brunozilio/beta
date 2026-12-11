use super::{IGNORED, NEVER, RECOMMENDATIONS, config, install, remove, state};
use crate::app::App;
use crate::slash::{CONNECTED, back};
use builtin::tools::lsp::bundle::{self, Bundle, State};
use json::Value;

const TITLE: &str = "Language servers";
const TURN_ON: &str = "Turn recommendations back on";
const INSTALL: &str = "Install";
const UPDATE: &str = "Update";
const REMOVE: &str = "Remove";
const NEVER_RECOMMEND: &str = "Never recommend";
const RECOMMEND_AGAIN: &str = "Recommend again";

fn status(bundle: &Bundle, state: &State) -> String {
    let manifest = bundle.manifest().ok();
    let bundled = manifest.as_ref().map(|manifest| manifest.version.as_str());
    let named = manifest
        .as_ref()
        .map(|manifest| format!("{} {}", manifest.server, manifest.version));
    match state {
        State::Installed(version) if bundled.is_some_and(|bundled| bundled != version) => {
            let bundled = bundled.unwrap_or_default();
            format!("{CONNECTED} installed {version}, {bundled} bundled: update it")
        }
        State::Installed(version) => format!("{CONNECTED} installed {version}"),
        State::Configured(program) => format!("set in config.json: {program}"),
        State::Available => format!("available ({})", named.unwrap_or_default()),
        State::Missing(why) => why.clone(),
    }
}

fn never(app: &App, bundle: &Bundle) -> bool {
    let listed = app.session.section(NEVER).and_then(Value::as_array);
    let mut names = listed.unwrap_or_default().iter().filter_map(Value::as_str);
    names.any(|name| name == bundle.language)
}

fn line(app: &App, (bundle, state): &(Bundle, State)) -> String {
    let quiet = match never(app, bundle) {
        true => " · never recommended",
        false => "",
    };
    format!("{:<26} {}{quiet}", bundle.label, status(bundle, state))
}

pub fn choose(app: &mut App) -> Result<(), String> {
    let bundles = app.languages.bundles.clone();
    let states: Vec<(Bundle, State)> = bundles
        .into_iter()
        .map(|bundle| (bundle, state(app, &bundle)))
        .collect();
    let mut lines: Vec<String> = states.iter().map(|each| line(app, each)).collect();
    let off = !bundle::enabled(&config(app));
    if off {
        lines.push(TURN_ON.to_string());
    }
    let shown = lines.join("\n");
    lines.push(back().to_string());
    let labels: Vec<&str> = lines.iter().map(String::as_str).collect();
    let picked = match app.console.pick(TITLE, &labels)? {
        Some(at) if at + 1 < labels.len() => at,
        Some(_) => return Ok(()),
        None if app.interactive => return Ok(()),
        None => return app.console.notice(&shown),
    };
    match states.get(picked) {
        Some((bundle, state)) => manage(app, bundle, state)?,
        None => resume(app)?,
    }
    match app.interactive {
        true => choose(app),
        false => Ok(()),
    }
}

fn resume(app: &mut App) -> Result<(), String> {
    app.session.set_section(RECOMMENDATIONS, None)?;
    app.session.set_section(IGNORED, None)?;
    app.console
        .brief("Language server recommendations are on again.")
}

fn manage(app: &mut App, bundle: &Bundle, state: &State) -> Result<(), String> {
    let manifest = bundle.manifest()?;
    let quiet = never(app, bundle);
    let fields = vec![
        ("Status", status(bundle, state)),
        (
            "Server",
            format!("{} {}", manifest.server, manifest.version),
        ),
        ("Files", bundle.extensions.join(" ")),
        ("License", manifest.license.clone()),
    ];
    let mut choices = match state {
        State::Installed(version) if *version == manifest.version => vec![REMOVE],
        State::Installed(_) => vec![UPDATE, REMOVE],
        State::Missing(_) => Vec::new(),
        State::Available | State::Configured(_) => vec![INSTALL],
    };
    choices.push(if quiet {
        RECOMMEND_AGAIN
    } else {
        NEVER_RECOMMEND
    });
    choices.push(back());
    let picked = app.console.fields(bundle.label, &fields, &choices)?;
    match picked.and_then(|at| choices.get(at)).copied() {
        Some(INSTALL | UPDATE) => install(app, bundle),
        Some(REMOVE) => remove(app, bundle),
        Some(NEVER_RECOMMEND | RECOMMEND_AGAIN) => {
            let listed = bundle::never(&config(app), bundle.language, !quiet);
            app.session.set_section(NEVER, Some(listed))?;
            let said = match quiet {
                true => "will be recommended again",
                false => "will not be recommended again",
            };
            app.console
                .brief(&format!("The {} language server {said}.", bundle.label))
        }
        _ => Ok(()),
    }
}
