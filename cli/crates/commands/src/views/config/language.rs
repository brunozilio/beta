use super::App;
use crate::slash::back;
use builtin::hooks::language::{self, LANGUAGE_KEY};
use words::tr;

pub(super) const DEFAULT: &str = "default";
pub(super) const LANGUAGES: [&str; 6] = [
    "English",
    "Portuguese",
    "Spanish",
    "French",
    "German",
    "Italian",
];

pub(super) fn pick_language(app: &mut App) -> Result<(), String> {
    let current = chosen_language(app).to_string();
    let mut names = vec![DEFAULT];
    names.extend(LANGUAGES);
    let mut labels: Vec<String> = names
        .iter()
        .map(|name| language_label(name, &current))
        .collect();
    labels.extend([tr!("Other"), back()].map(str::to_string));
    let shown: Vec<&str> = labels.iter().map(String::as_str).collect();
    match app.console.pick(language_title(), &shown)? {
        Some(at) if at < names.len() => set_language(app, names[at]),
        Some(at) if at == names.len() => typed_language(app),
        _ => Ok(()),
    }
}

fn language_label(name: &str, current: &str) -> String {
    let about = match name {
        DEFAULT => format!("  {}", tr!("the language you write in")),
        _ => String::new(),
    };
    let mark = if name.eq_ignore_ascii_case(current) {
        tr!("  (current)")
    } else {
        ""
    };
    format!("{name}{about}{mark}")
}

fn typed_language(app: &mut App) -> Result<(), String> {
    match app.console.text(language_title())? {
        Some(typed) if !typed.trim().is_empty() => set_language(app, &typed),
        _ => Ok(()),
    }
}

pub(super) fn set_language(app: &mut App, wanted: &str) -> Result<(), String> {
    let wanted = wanted.trim();
    let known = LANGUAGES
        .iter()
        .find(|name| name.eq_ignore_ascii_case(wanted));
    let value = language::checked(known.copied().unwrap_or(wanted))?;
    app.session.set_section(LANGUAGE_KEY, value)?;
    words::choose(chosen_language(app));
    app.menus(&[]);
    let said = match chosen_language(app) {
        DEFAULT => tr!("The agent replies in the language you write in").to_string(),
        language => tr!("The agent replies in {} from the next message", language),
    };
    app.console.brief(&said)
}

pub(super) fn chosen_language<'a>(app: &'a App) -> &'a str {
    language::chosen(app.session.section(LANGUAGE_KEY))
}

fn language_title() -> &'static str {
    tr!("Language of the screen and of the agent's replies")
}
