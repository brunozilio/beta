use super::leads::led;
use super::matching::captured;
use super::{Catalog, NESTING, catalog, fill, languages, said, translated};
use std::fmt::Display;

const DECLINED: &str = "; the person declined this call";
const UNCONFIRMED: &str = "; only the person can allow this call";
const PROGRAM: usize = 2;

type Brief = (&'static str, &'static str, &'static [usize]);

const REASONS: [Brief; 28] = [
    (
        "this publishes work whose review has not ended. {}",
        "it publishes the work before the review ends",
        &[],
    ),
    (
        "the last {} calls all failed; {}",
        "the last {} calls failed",
        &[0],
    ),
    (
        "`{}` keeps running until it is stopped, {}",
        "this command never ends by itself",
        &[],
    ),
    (
        "this sets {}, which makes later git commands {}",
        "it changes {}, which can run programs",
        &[0],
    ),
    (
        "this writes in {}, inside a git folder, {}",
        "it writes in {}, inside a git folder",
        &[0],
    ),
    (
        "`{}` skips the repository's git hooks, {}",
        "it skips the git hooks",
        &[],
    ),
    (
        "this command writes {} in place, and that file has another name {}",
        "{} is shared with another file",
        &[0],
    ),
    (
        "this exact call was already made {} times in a row; {}",
        "the same call ran {} times in a row",
        &[0],
    ),
    (
        "this exact call just failed; {}",
        "the same call just failed",
        &[],
    ),
    (
        "the last calls alternate between the same two calls {}",
        "the same two calls keep repeating",
        &[],
    ),
    (
        "/{} reaches outside the sandbox this session runs in{}",
        "/{} reaches outside the sandbox",
        &[0],
    ),
    (
        "{} is in the computer's /tmp, {}",
        "{} is outside the sandbox",
        &[0],
    ),
    (
        "{} is outside the sandbox this session runs in, {}",
        "{} is outside the sandbox",
        &[0],
    ),
    (
        "this command reads every file under {}, more than {}",
        "it reads all of {}, where credentials may be",
        &[0],
    ),
    (
        "this command reads {}, a protected file {}",
        "{} usually holds credentials",
        &[0],
    ),
    (
        "{} usually holds credentials; {}",
        "{} usually holds credentials",
        &[0],
    ),
    (
        "this command writes what looks like a real {} ({}) to a file{}",
        "it writes what looks like a real {} ({})",
        &[0, 1],
    ),
    (
        "this writes what looks like a real {} ({}) to a file{}",
        "it writes what looks like a real {} ({})",
        &[0, 1],
    ),
    (
        "this saves what looks like a {} ({}) in the agent's memory{}",
        "it saves what looks like a {} ({}) in memory",
        &[0, 1],
    ),
    (
        "{} is inside {}, where the program keeps {}",
        "{} holds {}'s settings and sign-ins",
        &[1, PROGRAM],
    ),
    (
        "{} is outside the workspace {}",
        "{} is outside the workspace",
        &[0],
    ),
    (
        "this command changes folder in a way {}",
        "the command changes folder midway",
        &[],
    ),
    (
        "this command names {}, which is in a main checkout{}",
        "{} is in the main code",
        &[0],
    ),
    (
        "{} is a main checkout and {}",
        "only reading is allowed in the main code",
        &[],
    ),
    (
        "{} is in a main checkout, which is never edited{}",
        "{} is in the main code",
        &[0],
    ),
    (
        "{} is the configuration of the harness in a main checkout {}",
        "{} holds the agent's settings",
        &[0],
    ),
    (
        "this changes {}, the agent's own configuration, {}",
        "it changes {}, the agent's own settings",
        &[0],
    ),
    (
        "this schedules a workflow that runs with nobody watching {}",
        "it schedules a workflow with nobody watching",
        &[],
    ),
];

const ALONE: [Brief; 3] = [
    (
        "plan mode is on: write your plan to {}",
        "nothing changes before the plan is approved",
        &[],
    ),
    (
        "the person declined this call; {}",
        "this was not allowed",
        &[],
    ),
    (
        "this call needs the person's approval and no one can give it {}",
        "nobody was there to allow it",
        &[],
    ),
];

pub fn brief(language: &str, text: &str, program: &str) -> Option<String> {
    let catalog = languages::find(language).and_then(catalog);
    let Some(led) = led(text) else {
        return Some(raised(&short(catalog, &ALONE, (text, program))?));
    };
    let fact = short(catalog, &REASONS, (led.reason, program))?;
    let lead = match led.asks {
        true if text.contains(DECLINED) => "Refused: {}",
        true if !text.contains(UNCONFIRMED) => return Some(raised(&fact)),
        _ => "Blocked: {}",
    };
    Some(fill(said(catalog, lead), &[&fact]))
}

fn short(
    catalog: Option<&'static Catalog>,
    known: &[Brief],
    (text, program): (&str, &str),
) -> Option<String> {
    let found = known
        .iter()
        .find_map(|(opening, fact, takes)| Some((captured(opening, text)?, fact, takes)));
    let (mut values, fact, takes) = found?;
    for value in &mut values {
        if let Some(catalog) = catalog.filter(|_| value.contains(' ')) {
            *value = translated(catalog, value, NESTING, &|hole| hole.contains(' '));
        }
    }
    values.resize(PROGRAM, String::new());
    values.push(program.to_string());
    let taken = takes.iter().filter_map(|at| values.get(*at));
    let taken: Vec<&dyn Display> = taken.map(|value| value as &dyn Display).collect();
    Some(fill(said(catalog, fact), &taken))
}

fn raised(fact: &str) -> String {
    let mut letters = fact.chars();
    match letters.next() {
        Some(first) if first.is_alphabetic() => first.to_uppercase().chain(letters).collect(),
        _ => fact.to_string(),
    }
}

#[cfg(test)]
mod tests;
