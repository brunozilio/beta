use super::args;
use super::bash::place;
use crate::hooks::guardrails::apart;
use crate::modes::Contained;
use json::Value;
use sdk::ToolCtx;
use sdk::ports::Files;

pub const ONLY_READ: &str = "Until the plan is approved, commands see the task's files read only and have no network; ask for the change in the plan";
const REFUSED: &str = "Read-only file system";

#[derive(Clone, Default)]
pub struct Placed {
    start: Option<String>,
    contained: Contained,
}

fn folder(files: &dyn Files, path: &str) -> bool {
    files.list(path).is_ok()
}

impl Placed {
    pub fn new(trees: &[String], contained: Contained) -> Placed {
        let start = match trees {
            [only] => Some(only.clone()),
            _ => None,
        };
        Placed { start, contained }
    }

    pub(super) fn start(&self, ctx: &ToolCtx) -> Option<String> {
        let inside = |start: &&String| {
            let rest = start.strip_prefix(ctx.root.trim_end_matches('/'));
            rest.is_some_and(|rest| rest.starts_with('/'))
        };
        let start = self.start.as_ref().filter(inside)?;
        folder(ctx.files, start).then(|| start.clone())
    }

    pub(super) fn variable(&self, tool: &str, input: &Value) -> Option<String> {
        self.contained
            .frozen(tool, input)
            .then(toolbox::tasks::frozen)
    }
}

pub(super) fn explained(text: String, frozen: bool) -> String {
    match frozen && text.contains(REFUSED) {
        true => format!("{text}\n\n{ONLY_READ}"),
        false => text,
    }
}

pub(super) fn background<'a>(mark: &'a str, frozen: &'a Option<String>) -> Vec<(&'a str, &'a str)> {
    let names = std::iter::once(mark).chain(frozen.as_deref());
    names.map(|name| (name, "1")).collect()
}

pub(super) fn base<const N: usize>(
    ctx: &ToolCtx,
    command: &str,
    (current, others): (String, [Option<String>; N]),
) -> String {
    let Some(target) = place::ahead(command).filter(|_| !apart(ctx.root, &current)) else {
        return current;
    };
    let leads = |base: &String| ctx.files.list(&args::resolve(base, target)).is_ok();
    if leads(&current) {
        return current;
    }
    others.into_iter().flatten().find(leads).unwrap_or(current)
}

#[cfg(test)]
mod tests;
