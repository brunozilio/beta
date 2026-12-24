use crate::threads::Reply;
use crate::value::cut;

const REMEMBER: &str = "remember";
const FORGET: &str = "forget";
const NOTE: &str = "note-";
const ID: usize = 64;
const LONGEST: usize = 500;
const FENCES: [&str; 2] = ["```", "~~~"];

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Fact {
    pub note: Option<u64>,
    pub text: String,
}

impl Fact {
    pub fn new(words: &str) -> Fact {
        Fact {
            note: None,
            text: words.to_string(),
        }
    }
}

#[derive(Debug, Default)]
pub struct Passed {
    pub shown: String,
    pub held: String,
    pub facts: Vec<Fact>,
    pub replies: Vec<Reply>,
}

impl Passed {
    fn takes(&mut self, line: &str) -> bool {
        if let Some(facts) = facts(line) {
            noted(&mut self.facts, facts);
            return true;
        }
        let reply = reply(line);
        let found = reply.is_some();
        self.replies.extend(reply);
        found
    }
}

fn bare(line: &str) -> &str {
    let line = line.trim();
    line.strip_prefix(['-', '*']).unwrap_or(line).trim_start()
}

fn numbers(words: &str) -> Option<Vec<u64>> {
    let named = words.split([',', ' ']).filter(|each| !each.is_empty());
    let named: Option<Vec<u64>> = named.map(|each| each.parse().ok()).collect();
    named.filter(|named| !named.is_empty())
}

pub fn facts(line: &str) -> Option<Vec<Fact>> {
    let (head, words) = bare(line).split_once(':')?;
    let head = head.trim().to_ascii_lowercase();
    if head == FORGET {
        let forgets = |note| Fact {
            note: Some(note),
            text: String::new(),
        };
        return Some(numbers(words)?.into_iter().map(forgets).collect());
    }
    let note = match head.strip_prefix(REMEMBER)?.trim() {
        "" => None,
        note => Some(note.parse().ok()?),
    };
    let text = cut(words.trim(), LONGEST);
    Some(vec![Fact { note, text }])
}

pub fn reply(line: &str) -> Option<Reply> {
    let bare = bare(line).trim_start_matches('`');
    let head = bare.get(..NOTE.len())?;
    let (id, words) = bare[head.len()..].split_once(':')?;
    let fits = |each: char| each.is_ascii_alphanumeric() || each == '-';
    let named = head.eq_ignore_ascii_case(NOTE)
        && (1..=ID).contains(&id.len())
        && id.contains('-')
        && id.chars().all(fits);
    let words = words.trim().trim_end_matches('`');
    named.then(|| (id.to_string(), cut(words, LONGEST)))
}

fn may(line: &str) -> bool {
    let bare = bare(line).to_ascii_lowercase();
    let bare = bare.trim_start_matches('`');
    let begins = |mark: &str| mark.starts_with(bare) || bare.starts_with(mark);
    let numbered = |mark: &str| {
        let rest = bare.strip_prefix(mark);
        let rest = rest
            .map(|rest| rest.trim_start_matches(|each: char| each == ' ' || each.is_ascii_digit()));
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
    };
    let kept = |mark: &str| mark.starts_with(bare) || numbered(mark);
    kept(REMEMBER) || kept(FORGET) || begins(NOTE)
}

fn fenced(words: &str) -> bool {
    let fence = |line: &&str| {
        FENCES
            .iter()
            .any(|mark| line.trim_start().starts_with(mark))
    };
    words.lines().filter(fence).count() % 2 == 1
}

pub fn noted(facts: &mut Vec<Fact>, fresh: Vec<Fact>) {
    for fact in fresh {
        let says = fact.note.is_some() || !fact.text.is_empty();
        if says && !facts.contains(&fact) {
            facts.push(fact);
        }
    }
}

pub fn passed(before: &str, fresh: &str) -> Passed {
    let mut whole = before.to_string();
    let mut passed = Passed::default();
    for line in fresh.split_inclusive('\n') {
        let starts = whole.is_empty() || whole.ends_with('\n');
        if starts && may(line) && !fenced(&whole) {
            if !line.ends_with('\n') {
                passed.held = line.to_string();
                break;
            }
            if passed.takes(line) {
                continue;
            }
        }
        whole.push_str(line);
    }
    passed.shown = whole;
    passed
}

pub fn parted(words: &str) -> Passed {
    let mut passed = passed("", words);
    let held = std::mem::take(&mut passed.held);
    if !passed.takes(&held) {
        passed.shown.push_str(&held);
    }
    if passed.shown.len() != words.len() {
        passed.shown.truncate(passed.shown.trim_end().len());
    }
    passed
}

#[cfg(test)]
mod tests;
