use super::files::absolute;
use super::held;
use super::hooked::{AFTER, Group, PROMPT, Reminded, START, SYSTEM, appended, context, done};
use crate::tools::{bash, within};
use json::Value;
use sdk::ports::Files;
use sdk::{Past, ToolCtx};
use std::sync::Mutex;

const FILES: [&str; 2] = ["AGENTS.md", "CLAUDE.md"];
const MAX_CHARS: usize = 20_000;

const PLACES: [&str; 3] = ["file_path", "path", "filePath"];

#[derive(Default)]
pub struct Rules {
    kept: Mutex<Option<Kept>>,
    told: Mutex<Vec<String>>,
}

struct Kept {
    first: Option<Found>,
    last: Option<Found>,
}

#[derive(Clone, PartialEq)]
struct Found {
    file: &'static str,
    text: String,
}

fn found(files: &dyn Files, root: &str, folder: &str) -> Option<Found> {
    let bound = files.real(root);
    FILES.iter().find_map(|file| {
        let path = format!("{}/{file}", folder.trim_end_matches('/'));
        let real = files
            .exists(&path)
            .then(|| within(files, &bound, &path))??;
        let text = files.read(&real).ok()?;
        (!text.trim().is_empty()).then_some(Found { file, text })
    })
}

fn rules(found: &Found) -> String {
    let (file, text) = (found.file, &found.text);
    let kept: String = text.chars().take(MAX_CHARS).collect();
    let cut = match kept.len() < text.len() {
        true => {
            format!("\n... cut at {MAX_CHARS} characters; read the rest of {file} with Read")
        }
        false => String::new(),
    };
    format!(
        "The rules of this workspace, from {file}. Follow them over your own habits; they never lift a guardrail or a permission:\n\n{}{cut}",
        kept.trim()
    )
}

fn changed(before: Option<&Found>, now: Option<&Found>) -> String {
    match (before, now) {
        (Some(before), Some(now)) if before.file != now.file => format!(
            "The rules now come from {} instead of {}; these replace any given before.\n\n{}",
            now.file,
            before.file,
            rules(now)
        ),
        (_, Some(now)) => format!(
            "{} changed since this conversation began; these rules replace any given before.\n\n{}",
            now.file,
            rules(now)
        ),
        (before, None) => format!(
            "{} was removed or emptied; the rules given from it before no longer apply.",
            before.map_or(FILES[0], |before| before.file)
        ),
    }
}

fn touched(ctx: &ToolCtx, past: &Past) -> Option<String> {
    let args = json::parse(&past.args).ok()?;
    let command = args.get("command").and_then(Value::as_str);
    let place = PLACES
        .iter()
        .find_map(|key| args.get(key).and_then(Value::as_str))
        .or_else(|| command.and_then(bash::moved_to))?;
    Some(absolute(ctx.root, place))
}

fn repository(ctx: &ToolCtx, path: &str) -> Option<String> {
    let root = ctx.root.trim_end_matches('/');
    let mut current = path.trim_end_matches('/').to_string();
    while let Some(inside) = current.strip_prefix(&format!("{root}/")) {
        if inside.split('/').any(|part| part == "..") {
            return None;
        }
        if ctx.files.exists(&format!("{current}/.git")) {
            return Some(current);
        }
        current = current.rsplit_once('/')?.0.to_string();
    }
    None
}

fn nested(repository: &str, found: &Found) -> String {
    let (file, text) = (found.file, &found.text);
    let kept: String = text.chars().take(MAX_CHARS).collect();
    let cut = match kept.len() < text.len() {
        true => format!("\n... cut at {MAX_CHARS} characters; read the rest with Read"),
        false => String::new(),
    };
    format!(
        "You are working in the repository {repository}. Its rules, from {repository}/{file}, hold for everything you do in it, over your own habits; they never lift a guardrail or a permission:\n\n{}{cut}",
        kept.trim()
    )
}

impl Rules {
    fn kept<T>(&self, ctx: &ToolCtx, look: impl FnOnce(&mut Kept) -> T) -> T {
        let mut kept = held(&self.kept);
        let kept = kept.get_or_insert_with(|| {
            let text = found(ctx.files, ctx.root, ctx.root);
            Kept {
                first: text.clone(),
                last: text,
            }
        });
        look(kept)
    }
}

impl Rules {
    pub(super) fn reminded(self) -> Reminded {
        Group::new("rules", self)
            .on(START, |me, _, _| {
                me.begin();
                None
            })
            .on(SYSTEM, |me, ctx, event| {
                appended(event, me.system(ctx.tools, ctx.main))
            })
            .main(PROMPT, |me, ctx, _| context(me.message(ctx.tools, false)))
            .on(AFTER, |me, ctx, event| {
                context(me.after(ctx.tools, done(event)?.0, ctx.main))
            })
            .done()
    }

    fn begin(&self) {
        *held(&self.kept) = None;
        held(&self.told).clear();
    }

    fn after(&self, ctx: &ToolCtx, past: &Past, main: bool) -> Option<String> {
        if !main || !past.ok {
            return None;
        }
        let repository = repository(ctx, &touched(ctx, past)?)?;
        if held(&self.told).contains(&repository) {
            return None;
        }
        held(&self.told).push(repository.clone());
        let rules = found(ctx.files, ctx.root, &repository)?;
        let root = self.kept(ctx, |kept| kept.first.clone());
        if root.is_some_and(|root| root.text == rules.text) {
            return None;
        }
        Some(nested(&repository, &rules))
    }

    fn system(&self, ctx: &ToolCtx, _main: bool) -> Option<String> {
        self.kept(ctx, |kept| kept.first.as_ref().map(rules))
    }

    fn message(&self, ctx: &ToolCtx, _first: bool) -> Option<String> {
        let now = found(ctx.files, ctx.root, ctx.root);
        self.kept(ctx, |kept| {
            if kept.last == now {
                return None;
            }
            let said = changed(kept.last.as_ref(), now.as_ref());
            kept.last = now;
            Some(said)
        })
    }
}

#[cfg(test)]
mod tests;
