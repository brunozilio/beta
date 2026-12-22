use crate::card::item_id;
use crate::mapping::plain_path;
use crate::threads::{Changed, find};
use crate::value::{cut, figure, object, string, text, whole};
use json::Value;

pub const FINDINGS: usize = 8;
const GIVEN: usize = 200;
const TITLE: usize = 90;
const DETAIL: usize = 300;
const ANSWER: usize = 200_000;
const UNREAD: &str = "that model's answer could not be read; ask again or choose another model";

#[derive(Debug, Default, PartialEq)]
pub struct Checked {
    pub findings: Vec<Value>,
    pub left: usize,
}

fn unseen(each: char) -> bool {
    let hidden = matches!(each, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{feff}');
    hidden
        || matches!(each, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}')
        || matches!(each, '\u{2060}'..='\u{206f}' | '\u{e0000}'..='\u{e007f}')
}

fn line(value: &Value, name: &str, longest: usize) -> String {
    let given = cut(text(value, name), longest * 4);
    let plain = |each: char| if each.is_control() { ' ' } else { each };
    let seen: String = given
        .chars()
        .filter(|each| !unseen(*each))
        .map(plain)
        .collect();
    let words = seen.split_whitespace().collect::<Vec<_>>().join(" ");
    match words.chars().count() > longest {
        true => format!("{}…", cut(&words, longest - 1).trim_end()),
        false => words,
    }
}

fn finding(given: &Value, lines: &[Changed]) -> Option<Value> {
    let title = line(given, "title", TITLE);
    let path = plain_path(given.get("file"), "file").ok()?;
    let side = match given.get("side") {
        None | Some(Value::Null) => "new",
        Some(side) => side.as_str().filter(|side| ["old", "new"].contains(side))?,
    };
    let number = whole(given, "line").and_then(|line| u64::try_from(line).ok())?;
    let found = find(lines, &path, side, number).filter(|_| !title.is_empty())?;
    Some(object(vec![
        ("id", string(item_id())),
        ("state", string("open")),
        ("title", string(title)),
        ("detail", string(line(given, "detail", DETAIL))),
        ("path", string(path)),
        ("side", string(side)),
        ("line", figure(number)),
        ("code", string(&found.text)),
        ("gone", Value::Bool(false)),
    ]))
}

fn same(one: &Value, other: &Value) -> bool {
    let at = |value: &Value| (whole(value, "line"), text(value, "side").to_string());
    text(one, "path") == text(other, "path")
        && text(one, "title") == text(other, "title")
        && at(one) == at(other)
}

pub fn read(answer: &str, lines: &[Changed]) -> Result<Checked, String> {
    let from = answer.find('{');
    let to = answer.rfind('}');
    let inside = from.zip(to).and_then(|(from, to)| answer.get(from..=to));
    let inside = inside.filter(|inside| inside.len() <= ANSWER);
    let given = inside.and_then(|inside| json::parse(inside).ok());
    let given = given.as_ref().and_then(|given| given.get("findings"));
    let given = given.and_then(Value::as_array).ok_or(UNREAD)?;
    let mut found = Checked::default();
    for each in given.iter().take(GIVEN) {
        match finding(each, lines) {
            Some(one) if found.findings.iter().any(|kept| same(kept, &one)) => {}
            Some(one) if found.findings.len() < FINDINGS => found.findings.push(one),
            _ => found.left += 1,
        }
    }
    found.left += given.len().saturating_sub(GIVEN);
    Ok(found)
}

#[cfg(test)]
mod tests;
