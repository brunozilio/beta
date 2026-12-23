use crate::card::Card;
use crate::outline::title_of;
use crate::value::{string, text};
use json::Value;

pub const BY: &str = "titleBy";
pub const HAND: &str = "hand";
pub const REQUEST: &str = "request";
pub const MODEL: &str = "model";
const PLAN: &str = "plan";
const UNDERSTOOD: &str = "titleUnderstood";
const LINE: usize = 60;
const TYPED: usize = 80;
const LONGEST: usize = 200;
const WHOLE: usize = 120;
const PULL: usize = 240;
const HEADER: usize = 72;
const WORDS: usize = 3;
const CUT: char = '…';
const KINDS: [&str; 9] = [
    "feat", "fix", "refactor", "perf", "test", "docs", "build", "ci", "chore",
];
const SMALL: [&str; 63] = [
    "a", "à", "al", "als", "an", "and", "as", "at", "au", "aux", "by", "com", "con", "da", "das",
    "de", "del", "della", "dem", "den", "der", "des", "di", "do", "dos", "du", "e", "el", "em",
    "en", "et", "for", "from", "i", "il", "im", "in", "la", "las", "le", "les", "los", "mit", "na",
    "nas", "no", "nos", "o", "of", "on", "or", "os", "ou", "para", "per", "por", "pour", "the",
    "to", "um", "uma", "und", "with",
];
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

fn dangles(word: &str) -> bool {
    let bare = word.trim_matches(|each: char| !each.is_alphanumeric());
    bare.is_empty() || SMALL.contains(&bare.to_lowercase().as_str())
}

pub fn shortened(text: &str, longest: usize) -> String {
    let line = flat(text);
    if line.chars().count() <= longest {
        return line;
    }
    let kept: String = line.chars().take(longest).collect();
    let whole = line.chars().nth(longest) == Some(' ');
    let kept = match kept.rfind(' ').filter(|_| !whole) {
        Some(at) => &kept[..at],
        None => &kept,
    };
    let mut words: Vec<&str> = kept.split(' ').collect();
    while words.len() > 1 && words.last().is_some_and(|word| dangles(word)) {
        words.pop();
    }
    let ends = |each: char| ",;:.-([{\"'…".contains(each);
    words.join(" ").trim_end_matches(ends).to_string()
}

fn clipped(text: &str) -> String {
    match flat(text) {
        line if line.chars().count() <= LINE => line,
        line => format!("{}{CUT}", shortened(&line, LINE - 1)),
    }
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

fn opening(text: &str) -> String {
    let marks = |each: char| each.is_whitespace() || "#>*-".contains(each);
    let mut lines = text.lines().map(|line| line.trim_start_matches(marks));
    let first = lines.find(|line| !line.trim().is_empty());
    sentence(&flat(first.unwrap_or(text))).to_string()
}

pub fn provisional(text: &str) -> String {
    clipped(&opening(text))
}

pub fn named(first: &str, rest: &str) -> Named {
    if first.trim().is_empty() {
        return Named {
            title: provisional(rest),
            description: rest.trim().to_string(),
            by: REQUEST,
        };
    }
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
    let ends = |each: char| each.is_whitespace() || "\"'`“”‘’«»*#…".contains(each);
    let line = flat(line);
    let bare = line.trim_matches(ends);
    let bare = bare
        .strip_suffix('.')
        .unwrap_or(bare)
        .trim_end_matches(ends);
    (!bare.is_empty()).then(|| shortened(bare, WHOLE))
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

pub fn ours(card: &Card) -> bool {
    [REQUEST, MODEL, PLAN].contains(&card.text(BY))
}

pub fn understood(card: &mut Card) -> bool {
    let tells = |item: &Value| match text(item, "kind") {
        "plan" => true,
        "result" => !text(item, "text").trim().is_empty(),
        _ => false,
    };
    let first = card.0.get(UNDERSTOOD).is_none() && ours(card) && card.items().iter().any(tells);
    if first {
        card.set(UNDERSTOOD, Value::Bool(true));
    }
    first
}

pub fn agreed(card: &mut Card, title: &str) -> bool {
    let ours = ours(card);
    if ours {
        say(card, title, MODEL);
    }
    ours
}

pub fn planned(card: &mut Card, plan: Value) {
    card.push(plan);
    outlined(card);
}

fn plan_title(card: &Card) -> Option<String> {
    let plans = card.items().iter().rev();
    let mut plans = plans.filter(|item| text(item, "kind") == "plan");
    let plan = plans.find(|item| item.get("fixed").is_none())?;
    let outline = plan.get("outline").map_or("", |each| text(each, "title"));
    made(outline).or_else(|| made(&title_of(text(plan, "plan"))))
}

fn outlined(card: &mut Card) {
    if card.is(BY, REQUEST)
        && let Some(title) = plan_title(card)
    {
        say(card, &title, PLAN);
    }
}

pub fn told(card: &Card) -> String {
    let title = card.text("title");
    if !card.is(BY, REQUEST) && !(ours(card) && title.ends_with(CUT)) {
        return shortened(title, PULL);
    }
    let first = || match card.text("description") {
        "" => title.to_string(),
        whole => opening(whole),
    };
    let found = plan_title(card).unwrap_or_else(first);
    shortened(found.trim_end_matches(CUT), PULL)
}

fn conventional(title: &str) -> bool {
    let head = title.split_once(": ").map_or("", |(head, _)| head);
    let kind = head.trim_end_matches('!');
    let scoped = kind
        .split_once('(')
        .filter(|(_, scope)| scope.ends_with(')'));
    KINDS.contains(&scoped.map_or(kind, |(kind, _)| kind))
}

pub fn subject(title: &str) -> String {
    match conventional(title) {
        true => shortened(title, HEADER),
        false => shortened(&format!("feat: {}", title.to_lowercase()), HEADER),
    }
}

fn raw(card: &Card) -> bool {
    let long = card.text("title").chars().count();
    let alone = card.text("description").trim().is_empty();
    let ours = !card.is("source", "jira") && card.text(BY).is_empty();
    ours && ((alone && long > LINE) || long >= LONGEST)
}

fn repaired(card: &mut Card) -> bool {
    let by = [MODEL, PLAN].into_iter().find(|by| card.is(BY, by));
    let Some(by) = by.filter(|_| card.text("title").ends_with(CUT)) else {
        return false;
    };
    let (title, by) = match plan_title(card) {
        Some(title) => (title, PLAN),
        None => (
            shortened(card.text("title").trim_end_matches(CUT), WHOLE),
            by,
        ),
    };
    say(card, &title, by);
    true
}

pub fn settled(card: &mut Card) -> bool {
    if !raw(card) {
        return repaired(card);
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
