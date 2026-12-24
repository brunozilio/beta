use crate::card::Card;
use crate::concluding::read;
use crate::delivery::keep;
use crate::flow::Flow;
use crate::git;
use crate::github;
use crate::opinion::print;
use crate::prompts::describing;
use crate::pulls;
use crate::reviewing::{BROKE, MOVED, PRINT, STEP, tell, told};
use crate::reviving::pull;
use crate::tasks::{self, home_of, path_of};
use crate::titles;
use crate::value::{set, text};
use json::Value;

const STEPS: [&str; 3] = ["commit", "push", "create"];
const COMMIT: usize = 0;
const PUSH: usize = 1;
const CREATE: usize = 2;

pub(crate) type Ready = (Vec<usize>, Result<(), String>);

fn place(step: &str) -> usize {
    STEPS.iter().position(|each| *each == step).unwrap_or(0)
}

fn during<T>(
    flow: &Flow,
    (id, step): (&str, usize),
    work: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    flow.store.changed((id, false), |card| {
        let shown = step.max(place(told(card, BROKE)));
        tell(card, STEP, STEPS[shown]);
    });
    let done = work();
    if done.is_err() {
        flow.store.edit(id, |card| tell(card, BROKE, STEPS[step]));
    }
    done
}

pub(crate) fn readied(flow: &Flow, card: &Card, trees: &[Value]) -> Result<Ready, String> {
    let programs = &flow.programs_for(card)?;
    let subject = titles::subject(&titles::told(card));
    let mut ready = Vec::new();
    for (at, tree) in trees.iter().enumerate() {
        if pull(tree).is_some() {
            continue;
        }
        let path = path_of(tree);
        if git::dirty(programs, &path) {
            let commits = || git::commit_all(programs, &path, &subject);
            during(flow, (card.id(), COMMIT), commits)?;
        }
        if git::ahead(programs, &path, text(tree, "base")) > 0 {
            ready.push(at);
        }
    }
    let moved = || print(&tasks::changes(&flow.programs, card)) != told(card, PRINT);
    if !ready.is_empty() && read(card) && moved() {
        return Err(MOVED.to_string());
    }
    let mut pushed = Vec::new();
    for at in ready {
        let tree = &trees[at];
        let pushes = || git::push(programs, &path_of(tree), text(tree, "branch"));
        if let Err(why) = during(flow, (card.id(), PUSH), pushes) {
            return Ok((pushed, Err(why)));
        }
        pushed.push(at);
    }
    Ok((pushed, Ok(())))
}

pub(crate) fn opened(
    flow: &Flow,
    card: &Card,
    (tree, summary): (&Value, &str),
) -> Result<Value, String> {
    let programs = &flow.programs_for(card)?;
    let title = titles::told(card);
    let title = match (card.text("key"), card.text("source")) {
        (key, "jira") if !key.is_empty() => format!("{key}: {title}"),
        _ => title,
    };
    let body = describing(card, summary);
    let (base, branch) = (text(tree, "base"), text(tree, "branch"));
    let creates = || {
        let place = (home_of(tree), base, branch);
        github::create(programs, (&place.0, place.1, place.2), (&title, &body))
    };
    during(flow, (card.id(), CREATE), creates)
}

pub(crate) fn kept(flow: &Flow, id: &str, (trees, at): (&mut [Value], usize), made: Value) {
    flow.did(id, "pull request open", &[("pull", text(&made, "url"))]);
    let told = pulls::opened(&made, &trees[at]);
    set(&mut trees[at], "pull", made.clone());
    flow.store.change(id, |card| {
        keep(card, trees);
        if card.0.get("pull").is_none_or(|pull| *pull == Value::Null) {
            card.set("pull", made);
        }
        card.push(told);
    });
}
