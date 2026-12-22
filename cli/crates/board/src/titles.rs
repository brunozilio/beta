use crate::card::Card;
use crate::value::{string, text};
use json::Value;

pub const BY: &str = "titleBy";
pub const HAND: &str = "hand";
pub const REQUEST: &str = "request";
pub const MODEL: &str = "model";
const PLAN: &str = "plan";
const LINE: usize = 60;
const TYPED: usize = 80;
const LONGEST: usize = 200;
const WORDS: usize = 3;
const LONG: &str = "keep the title within 200 characters; write the rest as a message";

#[derive(Debug, PartialEq)]
pub struct Named {
    pub title: String,
    pub description: String,
    pub by: &'static str,
}

fn unseen(each: char) -> bool {
    let hidden = matches!(each, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{feff}');
    hidden
        || matches!(each, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}')
        || matches!(each, '\u{2060}'..='\u{206f}' | '\u{e0000}'..='\u{e007f}')
}

pub fn flat(text: &str) -> String {
    let plain = |each: char| if each.is_control() { ' ' } else { each };
    let plain: String = text
        .chars()
        .filter(|each| !unseen(*each))
        .map(plain)
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn clipped(text: &str, longest: usize) -> String {
    let line = flat(text);
    if line.chars().count() <= longest {
        return line;
    }
    let room = longest.saturating_sub(1);
    let kept: String = line.chars().take(room).collect();
    let whole = line.chars().nth(room) == Some(' ');
    let kept = match kept.rfind(' ').filter(|_| !whole) {
        Some(at) => &kept[..at],
        None => &kept,
    };
    let ends = |each: char| each.is_whitespace() || ",;:.-".contains(each);
    format!("{}…", kept.trim_end_matches(ends))
}

fn sentence(line: &str) -> &str {
    for (at, each) in line.char_indices() {
        let next = at + each.len_utf8();
        let ends = ".!?".contains(each) && line[next..].starts_with(' ');
        if ends && line[..at].split(' ').count() >= WORDS {
            return line[..next].trim_end_matches('.');
        }
    }
    line.strip_suffix('.').unwrap_or(line)
}

pub fn provisional(text: &str) -> String {
    let marks = |each: char| each.is_whitespace() || "#>*-".contains(each);
    let mut lines = text.lines().map(|line| line.trim_start_matches(marks));
    let first = lines.find(|line| !line.trim().is_empty());
    clipped(sentence(&flat(first.unwrap_or(text))), LINE)
}

pub fn named(first: &str, rest: &str) -> Named {
    let described = !rest.trim().is_empty();
    let line = flat(first);
    let longest = if described { TYPED } else { LINE };
    if line.chars().count() <= longest && !first.trim().contains('\n') {
        return Named {
            title: line,
            description: rest.trim().to_string(),
            by: HAND,
        };
    }
    let whole = match described {
        true => format!("{first}\n{rest}"),
        false => first.to_string(),
    };
    Named {
        title: provisional(&whole),
        description: whole.trim().to_string(),
        by: REQUEST,
    }
}

pub fn made(answer: &str) -> Option<String> {
    let line = answer.lines().find(|line| !line.trim().is_empty())?;
    let ends = |each: char| each.is_whitespace() || "\"'`“”‘’«»*#".contains(each);
    let line = flat(line);
    let bare = line.trim_matches(ends);
    let bare = bare
        .strip_suffix('.')
        .unwrap_or(bare)
        .trim_end_matches(ends);
    (!bare.is_empty()).then(|| clipped(bare, LINE))
}

fn say(card: &mut Card, title: &str, by: &str) {
    card.say("title", title);
    card.say(BY, by);
}

pub fn renamed(card: &mut Card, title: &str) -> bool {
    let waits = card.is(BY, REQUEST);
    if waits {
        say(card, title, MODEL);
    }
    waits
}

pub fn planned(card: &mut Card, plan: Value) {
    card.push(plan);
    outlined(card);
}

fn outlined(card: &mut Card) {
    if !card.is(BY, REQUEST) {
        return;
    }
    let plans = card.items().iter().rev();
    let mut plans = plans.filter(|item| text(item, "kind") == "plan");
    let plan = plans.find(|item| item.get("fixed").is_none());
    let outline = plan.and_then(|plan| plan.get("outline"));
    let title = outline.and_then(|outline| made(text(outline, "title")));
    if let Some(title) = title {
        say(card, &title, PLAN);
    }
}

fn raw(card: &Card) -> bool {
    let long = card.text("title").chars().count();
    let alone = card.text("description").trim().is_empty();
    let ours = !card.is("source", "jira") && card.text(BY).is_empty();
    ours && ((alone && long > LINE) || long >= LONGEST)
}

pub fn settled(card: &mut Card) -> bool {
    if !raw(card) {
        return false;
    }
    let named = named(card.text("title"), card.text("description"));
    card.set("description", string(named.description));
    say(card, &named.title, named.by);
    outlined(card);
    true
}

pub fn edited(given: &str) -> Result<String, String> {
    let line = flat(given);
    match line.chars().count() > LONGEST {
        true => Err(LONG.to_string()),
        false => Ok(line),
    }
}

#[cfg(test)]
mod tests;
