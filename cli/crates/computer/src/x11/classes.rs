use super::apps::Entry;
use crate::port::Window;
use std::path::Path;

fn aliases(entry: &Entry) -> [&str; 2] {
    let id = entry.app.id.as_str();
    let last = id.rsplit('.').next().unwrap_or(id);
    let program = entry.command.first();
    let program = program.and_then(|each| Path::new(each).file_name()?.to_str());
    [last, program.unwrap_or_default()]
}

fn known<'a>(class: &str, installed: &'a [Entry]) -> Option<&'a str> {
    let exact = installed
        .iter()
        .find(|each| each.app.id.eq_ignore_ascii_case(class));
    if let Some(entry) = exact {
        return Some(&entry.app.id);
    }
    let mut found: Vec<&str> = installed
        .iter()
        .filter(|each| {
            aliases(each)
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(class))
        })
        .map(|each| each.app.id.as_str())
        .collect();
    found.dedup_by(|one, other| one.eq_ignore_ascii_case(other));
    match found.as_slice() {
        [only] => Some(only),
        _ => None,
    }
}

pub fn named(mut windows: Vec<Window>, installed: &[Entry]) -> Vec<Window> {
    for window in &mut windows {
        if let Some(id) = known(&window.app, installed) {
            window.app = id.to_string();
        }
    }
    windows
}
