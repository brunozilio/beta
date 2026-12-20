use super::{CONFIG, Worktrees, under};
use crate::hooks::guardrails::moves::pieces;
use crate::hooks::guardrails::plain::refusal;
use crate::hooks::guardrails::secrets::lexer::{LOOSE, Token, tokens};
use crate::hooks::guardrails::workspace::{expanded, resolve};
use json::Value;
use sdk::Attempt;

const WORKFLOWS: &str = "workflows";
pub(in crate::hooks::guardrails) const OWN: [&str; 3] = ["config.json", "plugins", "watches"];
const SCHEDULE: &str = "CronCreate";

struct Kept {
    entries: Vec<String>,
    folders: Vec<String>,
}

impl Kept {
    fn covers(&self, path: &str) -> bool {
        self.folders.iter().any(|folder| path == folder)
            || self
                .entries
                .iter()
                .any(|entry| path == entry || under(entry, path))
    }
}

pub(in crate::hooks::guardrails) fn mentioned(command: &str) -> Vec<String> {
    let home = command.replace("${HOME}", "~").replace("$HOME", "~");
    let folder = toolbox::brand::folder();
    let mut found: Vec<String> = Vec::new();
    for token in tokens(&home) {
        let Token::Word(word) = token else {
            continue;
        };
        for piece in pieces(&word) {
            let known = piece.split(LOOSE).next().unwrap_or_default();
            let pathlike = known.contains('/') || known == ".." || known.starts_with(&folder);
            if pathlike && !found.iter().any(|each| each == known) {
                found.push(known.to_string());
            }
        }
    }
    found
}

fn scheduled(attempt: &Attempt) -> bool {
    let durable = matches!(attempt.args.get("durable"), Some(Value::Bool(true)));
    let workflow = attempt.args.get("workflow").and_then(Value::as_str);
    attempt.tool == SCHEDULE && durable && workflow.is_some_and(|name| !name.trim().is_empty())
}

impl Worktrees {
    fn kept(&self, attempt: &Attempt) -> Kept {
        let folder = toolbox::brand::folder();
        let checkouts = self.checkouts();
        let mut bases = vec![
            resolve(attempt.root, ""),
            resolve(&attempt.files.real(attempt.root), ""),
        ];
        if !self.home.is_empty() {
            bases.push(resolve(&self.home, ""));
            bases.push(resolve(&attempt.files.real(&self.home), ""));
        }
        bases.extend(checkouts.iter().cloned());
        bases.dedup();
        let mut kept = Kept {
            entries: Vec::new(),
            folders: Vec::new(),
        };
        for base in &bases {
            let own = format!("{base}/{folder}");
            kept.entries.push(format!("{own}/{WORKFLOWS}"));
            if !checkouts.contains(base) {
                kept.entries
                    .extend(CONFIG.iter().map(|name| format!("{own}/{name}")));
            }
            kept.folders.push(own);
        }
        if !self.home.is_empty() {
            let own = format!("{}/{}", self.home, sys::brand::home());
            kept.entries
                .extend(OWN.iter().map(|name| format!("{own}/{name}")));
        }
        kept
    }

    fn reached_by(&self, attempt: &Attempt, paths: &[String]) -> Option<String> {
        let kept = self.kept(attempt);
        let Some(command) = attempt.args.get("command").and_then(Value::as_str) else {
            return paths.iter().find(|path| kept.covers(path)).cloned();
        };
        refusal(command)?;
        let root = resolve(attempt.root, "");
        let place = paths.first().unwrap_or(&root);
        let named = mentioned(command).into_iter().map(|named| {
            expanded(&self.home, place, &named).unwrap_or_else(|| resolve(place, &named))
        });
        std::iter::once(place.clone())
            .chain(named)
            .find(|path| kept.covers(path))
    }

    pub(in crate::hooks::guardrails) fn confirm(&self, attempt: &Attempt) -> Option<String> {
        if scheduled(attempt) {
            return Some(
                "this arms a durable schedule that starts a workflow with no one attending, whose steps may run shell commands; allow it only if you asked for this schedule".to_string(),
            );
        }
        if attempt.read_only {
            return None;
        }
        let paths: Vec<String> = attempt
            .paths
            .iter()
            .map(|path| {
                expanded(&self.home, attempt.root, path)
                    .unwrap_or_else(|| resolve(attempt.root, path))
            })
            .collect();
        let path = self.reached_by(attempt, &paths)?;
        Some(format!(
            "this changes {path}, the harness's own configuration (settings, hooks, skills, agents, workflows, or your config.json, plugins and watches), which later sessions and runs load as trusted and may run without asking; allow it only if you asked for this change"
        ))
    }
}

#[cfg(test)]
mod tests;
