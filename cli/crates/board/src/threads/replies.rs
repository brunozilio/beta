use crate::card::Card;
use crate::flow::Flow;
use crate::machine::now;
use crate::people::Person;
use crate::queue::Waiting;
use crate::threads::edits::{self, AGENT};
use crate::threads::model::{Thread, read_all, values};
use crate::threads::{NOTHING, prompts};

const FIXED: &str = "fixed:";
const KEPT: &str = "kept:";

pub type Reply = (String, String);

fn after<'a>(words: &'a str, lead: &str) -> Option<&'a str> {
    let head = words.get(..lead.len())?;
    head.eq_ignore_ascii_case(lead)
        .then(|| words[lead.len()..].trim())
}

fn answered(threads: &mut [Thread], (id, words): &Reply, at: u64) -> bool {
    let fixed = after(words, FIXED);
    let said = fixed.or_else(|| after(words, KEPT)).unwrap_or(words);
    let Ok(said) = edits::plain(said) else {
        return false;
    };
    let own = |each: &&mut Thread| each.id == *id && each.sent > 0 && each.resolved.is_none();
    let Some(thread) = threads.iter_mut().find(own) else {
        return false;
    };
    edits::answer(thread, said, fixed.is_some(), at)
}

pub fn told(card: &mut Card, replies: &[Reply]) -> bool {
    let mut threads = read_all(&card.0);
    let at = now();
    let mut any = false;
    for reply in replies {
        any |= answered(&mut threads, reply, at);
    }
    if any {
        card.set("threads", values(&threads));
    }
    any
}

pub fn earlier(card: &Card) -> Vec<(String, Vec<String>)> {
    let raised = |each: &Thread| {
        let first = each.comments.first()?;
        let reader = !first.from.is_empty() && first.from != AGENT;
        let answers = each.comments.iter().filter(|each| each.from == AGENT);
        let answers: Vec<String> = answers.map(|each| each.text.clone()).collect();
        let told = format!("{}: {}", each.path, first.text.replace('\n', " "));
        (reader && !answers.is_empty()).then_some((told, answers))
    };
    read_all(&card.0).iter().filter_map(raised).collect()
}

pub fn unsettled(card: &Card) -> bool {
    let person = |each: &Thread| each.comments.iter().any(|one| one.from.is_empty());
    let all = read_all(&card.0);
    all.iter()
        .any(|each| each.resolved.is_none() && person(each))
}

impl Flow {
    pub(crate) fn hands(&self, id: &str, only: &[String], by: &Person) -> Result<(), String> {
        let card = self.card(id)?;
        let threads = read_all(&card.0);
        let wanted = |each: &&Thread| each.pending() && only.contains(&each.id);
        let pending: Vec<&Thread> = threads.iter().filter(wanted).collect();
        if pending.is_empty() {
            return Err(NOTHING.to_string());
        }
        let taken: Vec<(String, u64)> = pending
            .iter()
            .map(|each| (each.id.clone(), each.rev))
            .collect();
        let said = Waiting {
            text: prompts::message(&pending, false),
            images: Vec::new(),
            effort: card.text("effort").to_string(),
            by: by.clone(),
        };
        if self.runner.running(id) {
            self.enqueue(id, &said)?;
        } else {
            self.unsaid(id, &said);
        }
        self.store.change(id, |card| {
            let mut threads = read_all(&card.0);
            edits::sent(&mut threads, &taken, now());
            card.set("threads", values(&threads));
        });
        Ok(())
    }

    pub(crate) fn noted_replies(&self, id: &str, replies: &[Reply]) {
        if !replies.is_empty() {
            self.store.change(id, |card| told(card, replies));
        }
    }
}

#[cfg(test)]
mod tests;
