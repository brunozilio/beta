use crate::card::item_id;
use crate::mapping::plain_path;
use crate::risk::{FIELD, Risk};
use crate::threads::{Changed, find};
use crate::titles::flat;
use crate::value::{cut, figure, object, set, string, text, whole};
use json::Value;

pub const FINDINGS: usize = 8;
pub const SERIOUS: &str = "serious";
const GIVEN: usize = 200;
const TITLE: usize = 90;
const DETAIL: usize = 300;
const WHY: usize = 160;
const DROPPED: usize = 8;
const DROPPED_LENGTH: usize = 500;
const ANSWER: usize = 200_000;
const UNREAD: &str = "that model's answer could not be read; ask again or choose another model";

#[derive(Debug, Default, PartialEq)]
pub struct Checked {
    pub findings: Vec<Value>,
    pub left: usize,
    pub risk: Option<Risk>,
    pub dropped: Vec<Value>,
}

impl Checked {
    fn drops(&mut self, given: &Value) {
        self.left += 1;
        if self.dropped.len() < DROPPED {
            self.dropped
                .push(string(cut(&given.to_json(), DROPPED_LENGTH)));
        }
    }

    pub fn join(&mut self, other: Checked) {
        self.left += other.left;
        let both = self.risk.take().zip(other.risk);
        self.risk = both.map(|(mine, theirs)| mine.joined(theirs));
        self.dropped.extend(other.dropped);
        self.dropped.truncate(DROPPED);
        for one in other.findings {
            if !self.findings.iter().any(|kept| same(kept, &one)) {
                self.findings.push(one);
            }
        }
    }
}

fn line(value: &Value, name: &str, longest: usize) -> String {
    let given = cut(text(value, name), longest * 4);
    let words = flat(&given);
    match words.chars().count() > longest {
        true => format!("{}…", cut(&words, longest - 1).trim_end()),
        false => words,
    }
}

fn named(given: Option<&Value>, lines: &[Changed]) -> Option<String> {
    let whole = given.and_then(Value::as_str);
    let whole = whole.filter(|file| file.starts_with('/') && !file.split('/').any(|at| at == ".."));
    let Some(whole) = whole else {
        return plain_path(given, "file").ok();
    };
    let ends = |path: &&str| {
        let before = whole.strip_suffix(path);
        before.is_some_and(|before| before.ends_with('/'))
    };
    let paths = lines.iter().map(|line| line.path.as_str()).filter(ends);
    paths.max_by_key(|path| path.len()).map(str::to_string)
}

fn finding(given: &Value, lines: &[Changed]) -> Option<Value> {
    let title = line(given, "title", TITLE);
    let path = named(given.get("file"), lines)?;
    let side = match given.get("side") {
        None | Some(Value::Null) => "new",
        Some(side) => side.as_str().filter(|side| ["old", "new"].contains(side))?,
    };
    let number = whole(given, "line").and_then(|line| u64::try_from(line).ok())?;
    let found = find(lines, &path, side, number).filter(|_| !title.is_empty())?;
    let mut finding = object(vec![
        ("id", string(item_id())),
        ("state", string("open")),
        ("title", string(title)),
        ("detail", string(line(given, "detail", DETAIL))),
        ("path", string(path)),
        ("side", string(side)),
        ("line", figure(number)),
        ("code", string(&found.text)),
        ("gone", Value::Bool(false)),
    ]);
    if let Some(serious @ Value::Bool(_)) = given.get(SERIOUS) {
        set(&mut finding, SERIOUS, serious.clone());
    }
    Some(finding)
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
    let scored = given.as_ref().and_then(|given| given.get(FIELD));
    let risk = scored.and_then(|scored| Risk::read(scored, line(scored, "why", WHY)));
    let given = given.as_ref().and_then(|given| given.get("findings"));
    let given = given.and_then(Value::as_array).ok_or(UNREAD)?;
    let mut found = Checked {
        risk,
        ..Checked::default()
    };
    for each in given.iter().take(GIVEN) {
        match finding(each, lines) {
            Some(one) if found.findings.iter().any(|kept| same(kept, &one)) => {}
            Some(one) if found.findings.len() < FINDINGS => found.findings.push(one),
            _ => found.drops(each),
        }
    }
    found.left += given.len().saturating_sub(GIVEN);
    Ok(found)
}

#[cfg(test)]
mod tests;
