use super::{install, remove, state};
use crate::app::App;
use crate::slash::{CONNECTED, back};
use builtin::tools::lsp::bundle::{Bundle, State};
use words::tr;

#[derive(Clone, Copy)]
enum Action {
    Install,
    Update,
    Remove,
    Back,
}

impl Action {
    fn label(self) -> &'static str {
        match self {
            Action::Install => tr!("Install"),
            Action::Update => tr!("Update"),
            Action::Remove => tr!("Remove"),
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
        State::Missing(why) => words::translate(why),
    }
}

fn line((bundle, state): &(Bundle, State)) -> String {
    let shown = match state {
        State::Available | State::Missing(_) => String::new(),
        _ => status(bundle, state),
    };
    format!("{:<26} {shown}", bundle.label)
        .trim_end()
        .to_string()
}

pub fn choose(app: &mut App) -> Result<(), String> {
    let bundles = app.languages.bundles.clone();
    let states: Vec<(Bundle, State)> = bundles
        .into_iter()
        .map(|bundle| (bundle, state(app, &bundle)))
        .collect();
    let mut lines: Vec<String> = states.iter().map(line).collect();
    let shown = lines.join("\n");
    lines.push(back().to_string());
    let labels: Vec<&str> = lines.iter().map(String::as_str).collect();
    let picked = match app.console.pick(tr!("Language servers"), &labels)? {
        Some(at) if at + 1 < labels.len() => at,
        Some(_) => return Ok(()),
        None if app.interactive => return Ok(()),
        None => return app.console.notice(&shown),
    };
    if let Some((bundle, state)) = states.get(picked) {
        manage(app, bundle, state)?;
    }
    match app.interactive {
        true => choose(app),
        false => Ok(()),
    }
}

fn manage(app: &mut App, bundle: &Bundle, state: &State) -> Result<(), String> {
    let manifest = bundle.manifest()?;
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
    actions.push(Action::Back);
    let choices: Vec<&str> = actions.iter().map(|action| action.label()).collect();
    let picked = app.console.fields(bundle.label, &fields, &choices)?;
    match picked.and_then(|at| actions.get(at)).copied() {
        Some(Action::Install | Action::Update) => install(app, bundle),
        Some(Action::Remove) => remove(app, bundle),
        _ => Ok(()),
    }
}
