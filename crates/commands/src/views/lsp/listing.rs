use super::{IGNORED, NEVER, RECOMMENDATIONS, config, install, remove, state};
use crate::app::App;
use crate::slash::{CONNECTED, back};
use builtin::tools::lsp::bundle::{self, Bundle, State};
use json::Value;
use sys::tr;

#[derive(Clone, Copy)]
enum Action {
    Install,
    Update,
    Remove,
    NeverRecommend,
    RecommendAgain,
    Back,
}

impl Action {
    fn label(self) -> &'static str {
        match self {
            Action::Install => tr!("Install"),
            Action::Update => tr!("Update"),
            Action::Remove => tr!("Remove"),
            Action::NeverRecommend => tr!("Never recommend"),
            Action::RecommendAgain => tr!("Recommend again"),
            Action::Back => back(),
        }
    }
}

fn status(bundle: &Bundle, state: &State) -> String {
    let manifest = bundle.manifest().ok();
    let bundled = manifest.as_ref().map(|manifest| manifest.version.as_str());
    let named = manifest
        .as_ref()
        .map(|manifest| format!("{} {}", manifest.server, manifest.version));
    match state {
        State::Installed(version) if bundled.is_some_and(|bundled| bundled != version) => {
            let bundled = bundled.unwrap_or_default();
            tr!(
                "{} installed {}, {} bundled: update it",
                CONNECTED,
                version,
                bundled
            )
        }
        State::Installed(version) => tr!("{} installed {}", CONNECTED, version),
        State::Configured(program) => tr!("set in config.json: {}", program),
        State::Available => tr!("available ({})", named.unwrap_or_default()),
        State::Missing(why) => sys::words::translate(why),
    }
}

fn never(app: &App, bundle: &Bundle) -> bool {
    let listed = app.session.section(NEVER).and_then(Value::as_array);
    let mut names = listed.unwrap_or_default().iter().filter_map(Value::as_str);
    names.any(|name| name == bundle.language)
}

fn line(app: &App, (bundle, state): &(Bundle, State)) -> String {
    let quiet = match never(app, bundle) {
        true => tr!(" · never recommended"),
        false => "",
    };
    let shown = match state {
        State::Available | State::Missing(_) => String::new(),
        _ => status(bundle, state),
    };
    format!("{:<26} {shown}{quiet}", bundle.label)
        .trim_end()
        .to_string()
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
        lines.push(tr!("Turn recommendations back on").to_string());
    }
    let shown = lines.join("\n");
    lines.push(back().to_string());
    let labels: Vec<&str> = lines.iter().map(String::as_str).collect();
    let picked = match app.console.pick(tr!("Language servers"), &labels)? {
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
        .brief(tr!("Language server recommendations are on again."))
}

fn manage(app: &mut App, bundle: &Bundle, state: &State) -> Result<(), String> {
    let manifest = bundle.manifest()?;
    let quiet = never(app, bundle);
    let fields = vec![
        (tr!("Status"), status(bundle, state)),
        (
            tr!("Server"),
            format!("{} {}", manifest.server, manifest.version),
        ),
        (tr!("Files"), bundle.extensions.join(" ")),
        (tr!("License"), manifest.license.clone()),
    ];
    let mut actions = match state {
        State::Installed(version) if *version == manifest.version => vec![Action::Remove],
        State::Installed(_) => vec![Action::Update, Action::Remove],
        State::Missing(_) => Vec::new(),
        State::Available | State::Configured(_) => vec![Action::Install],
    };
    actions.push(if quiet {
        Action::RecommendAgain
    } else {
        Action::NeverRecommend
    });
    actions.push(Action::Back);
    let choices: Vec<&str> = actions.iter().map(|action| action.label()).collect();
    let picked = app.console.fields(bundle.label, &fields, &choices)?;
    match picked.and_then(|at| actions.get(at)).copied() {
        Some(Action::Install | Action::Update) => install(app, bundle),
        Some(Action::Remove) => remove(app, bundle),
        Some(Action::NeverRecommend | Action::RecommendAgain) => {
            let listed = bundle::never(&config(app), bundle.language, !quiet);
            app.session.set_section(NEVER, Some(listed))?;
            let said = match quiet {
                true => tr!(
                    "The {} language server will be recommended again.",
                    bundle.label
                ),
                false => tr!(
                    "The {} language server will not be recommended again.",
                    bundle.label
                ),
            };
            app.console.brief(&said)
        }
        _ => Ok(()),
    }
}
