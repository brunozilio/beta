use crate::threads::Reply;
use crate::value::cut;

const MARK: &str = "remember:";
const NOTE: &str = "note-";
const ID: usize = 64;
const LONGEST: usize = 500;
const FENCES: [&str; 2] = ["```", "~~~"];

#[derive(Debug, Default)]
pub struct Passed {
    pub shown: String,
    pub held: String,
    pub facts: Vec<String>,
    pub replies: Vec<Reply>,
}

impl Passed {
    fn takes(&mut self, line: &str) -> bool {
        if let Some(fact) = fact(line) {
            noted(&mut self.facts, fact);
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

pub fn fact(line: &str) -> Option<String> {
    let bare = bare(line);
    let head = bare.get(..MARK.len())?;
    head.eq_ignore_ascii_case(MARK)
        .then(|| cut(bare[head.len()..].trim(), LONGEST))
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
    begins(MARK) || begins(NOTE)
}

fn fenced(words: &str) -> bool {
    let fence = |line: &&str| {
        FENCES
            .iter()
            .any(|mark| line.trim_start().starts_with(mark))
    };
    words.lines().filter(fence).count() % 2 == 1
}

pub fn noted(facts: &mut Vec<String>, fact: String) {
    if !fact.is_empty() && !facts.contains(&fact) {
        facts.push(fact);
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
