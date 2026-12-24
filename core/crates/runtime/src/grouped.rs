use crate::call::Call;
use crate::run::{Control, Job};
use sdk::{Attempt, Show, Tool};
use std::collections::{BTreeMap, VecDeque};

const UNEVEN: &str = "A hook's groups for these calls do not name each call exactly once; they run as the runtime groups them";

pub(crate) fn groups(job: &Job, calls: &[Call], control: &mut dyn Control) -> Vec<Vec<usize>> {
    let tools: Vec<Option<&dyn Tool>> =
        calls.iter().map(|call| job.tool(&call.name).ok()).collect();
    let asked = asked(job, calls, &tools, control);
    let groups = match asked {
        Some(groups) if partition(&groups, calls.len()) => alone(groups, &tools),
        Some(_) => {
            job.ctx.front.show(&Show::Note(UNEVEN));
            standing(job, calls)
        }
        None => standing(job, calls),
    };
    in_turns(groups, &tools)
}

fn in_turns(groups: Vec<Vec<usize>>, tools: &[Option<&dyn Tool>]) -> Vec<Vec<usize>> {
    let mut known = tools.iter().flatten();
    if !known.any(|tool| tool.one_at_a_time()) {
        return groups;
    }
    let turn = |tool: &Option<&dyn Tool>| {
        let own = tool.filter(|tool| tool.one_at_a_time());
        own.map(|tool| tool.name())
    };
    let turns: Vec<Option<&str>> = tools.iter().map(turn).collect();
    let mut waiting: BTreeMap<&str, VecDeque<usize>> = BTreeMap::new();
    for (at, name) in turns.iter().enumerate() {
        if let Some(name) = name {
            waiting.entry(name).or_default().push_back(at);
        }
    }
    let mut split = Vec::new();
    for group in groups {
        let mut rounds: Vec<Vec<usize>> = Vec::new();
        let mut taken: BTreeMap<&str, usize> = BTreeMap::new();
        for at in group {
            let (mut round, mut next) = (0, at);
            if let Some(name) = turns[at] {
                let before = taken.entry(name).or_default();
                round = *before;
                *before += 1;
                let first = waiting.get_mut(name).and_then(VecDeque::pop_front);
                next = first.unwrap_or(at);
            }
            if round == rounds.len() {
                rounds.push(Vec::new());
            }
            rounds[round].push(next);
        }
        split.extend(rounds);
    }
    split
}

fn asked(
    job: &Job,
    calls: &[Call],
    tools: &[Option<&dyn Tool>],
    control: &mut dyn Control,
) -> Option<Vec<Vec<usize>>> {
    let root = job.ctx.real_root();
    let paths: Vec<Vec<String>> = calls
        .iter()
        .zip(tools)
        .map(|(call, tool)| {
            tool.map(|tool| job.paths(tool, &call.input))
                .unwrap_or_default()
        })
        .collect();
    let attempts: Vec<Attempt> = calls
        .iter()
        .zip(tools)
        .zip(&paths)
        .map(|((call, tool), paths)| Attempt {
            tool: &call.name,
            args: &call.input,
            read_only: tool.is_some_and(|tool| tool.read_only_for(&call.input)),
            edits: tool.is_some_and(|tool| tool.edits()) && !paths.is_empty(),
            paths,
            root: &root,
            files: job.ctx.files,
            skill: tool.and_then(|tool| tool.skill()),
        })
        .collect();
    control.groups(&attempts)
}

fn standing(job: &Job, calls: &[Call]) -> Vec<Vec<usize>> {
    let together = calls.len() > 1 && calls.iter().all(|call| job.concurrent(call));
    match together {
        true => vec![(0..calls.len()).collect()],
        false => (0..calls.len()).map(|at| vec![at]).collect(),
    }
}

fn partition(groups: &[Vec<usize>], count: usize) -> bool {
    let mut seen = vec![false; count];
    for at in groups.iter().flatten() {
        match seen.get_mut(*at) {
            Some(slot) if !*slot => *slot = true,
            _ => return false,
        }
    }
    seen.into_iter().all(|slot| slot)
}

fn alone(groups: Vec<Vec<usize>>, tools: &[Option<&dyn Tool>]) -> Vec<Vec<usize>> {
    let calling = |at: &usize| tools[*at].is_some_and(|tool| tool.calls_tools());
    let mut split = Vec::new();
    for group in groups.into_iter().filter(|group| !group.is_empty()) {
        let (own, rest): (Vec<usize>, Vec<usize>) = group.into_iter().partition(calling);
        split.extend(own.into_iter().map(|at| vec![at]));
        if !rest.is_empty() {
            split.push(rest);
        }
    }
    split
}

#[cfg(test)]
mod tests;
