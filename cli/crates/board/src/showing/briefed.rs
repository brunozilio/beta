use crate::value::{set, string, text};
use json::Value;

const HOMES: [&str; 2] = ["/home/", "/Users/"];

pub(super) struct Briefed {
    field: &'static str,
    said: String,
    whole: Option<String>,
}

fn shortened(words: &str, root: &str) -> String {
    let inside = match root.trim_end_matches('/') {
        "" => words.to_string(),
        root => words.replace(&format!("{root}/"), ""),
    };
    HOMES
        .iter()
        .fold(inside, |words, home| tilded(&words, home))
}

fn tilded(words: &str, home: &str) -> String {
    let mut out = String::with_capacity(words.len());
    let mut rest = words;
    while let Some(at) = rest.find(home) {
        let (before, tail) = rest.split_at(at);
        out.push_str(before);
        let name = &tail[home.len()..];
        let end = name.find(|each: char| !(each.is_alphanumeric() || "._-".contains(each)));
        let end = end.unwrap_or(name.len());
        let begins =
            !before.ends_with(|each: char| each.is_alphanumeric() || "/._-~".contains(each));
        let taken = home.len() + end;
        match begins && end > 0 {
            true => out.push('~'),
            false => out.push_str(&tail[..taken]),
        }
        rest = &tail[taken..];
    }
    out.push_str(rest);
    out
}

pub(super) fn of(language: &str, item: &Value, root: &str) -> Option<Briefed> {
    let (name, field) = match text(item, "kind") {
        "tool" | "agent" if text(item, "status") == "failed" => ("output", "told"),
        "ask" => ("reason", "reason"),
        _ => return None,
    };
    let words = text(item, name).trim();
    let said = words::brief(language, &shortened(words, root), &toolbox::brand::title())?;
    Some(Briefed {
        field,
        said,
        whole: (name == field).then(|| words.to_string()),
    })
}

impl Briefed {
    pub(super) fn put(self, item: &mut Value) {
        set(item, self.field, string(self.said));
        if let Some(whole) = self.whole {
            set(item, "whole", string(whole));
        }
    }
}
