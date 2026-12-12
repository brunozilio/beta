use super::config::{self, Properties};
use super::found::{Found, Kind, Stack};
use super::link::Located;
use super::repositories::{configuration, hidden, name, tested};
use super::{MAX_DEPTH, MAX_FILE_BYTES, MAX_FILES, clients, messaging, mounts, routes};
use crate::tools::walk::{looks_binary, readable};
use sdk::ToolCtx;

pub fn scan(
    ctx: &ToolCtx,
    repo: usize,
    path: &str,
    deeper: &[&String],
    budget: &mut usize,
    notes: &mut Vec<String>,
) -> (Vec<&'static str>, Vec<Located>) {
    let entries = match readable(ctx.files, ctx.root, path, MAX_DEPTH) {
        Ok(entries) => entries,
        Err(problem) => {
            notes.push(format!("{}: {problem}", name(ctx.root, path)));
            return (Vec::new(), Vec::new());
        }
    };
    let inside = format!("{}/", ctx.root.trim_end_matches('/'));
    let mut properties = Properties::new();
    let mut counted: Vec<(Stack, usize)> = Vec::new();
    let mut located = Vec::new();
    let mut mounted = Vec::new();
    for entry in entries {
        let file = entry.path;
        let nested = deeper
            .iter()
            .any(|other| file.starts_with(&format!("{other}/")));
        let stack = Stack::of(&file);
        let wanted = stack.is_some() || configuration(&file);
        let within = file.strip_prefix(&format!("{path}/")).unwrap_or(&file);
        if nested || !wanted || tested(&file) || hidden(within) {
            continue;
        }
        if *budget == 0 {
            notes.push(format!(
                "stopped after {MAX_FILES} files; pass a narrower folder"
            ));
            break;
        }
        *budget -= 1;
        let Ok(text) = ctx.files.read(&file) else {
            continue;
        };
        if text.len() > MAX_FILE_BYTES || looks_binary(&text) {
            continue;
        }
        let shown = file.strip_prefix(&inside).unwrap_or(&file).to_string();
        if stack.is_some() {
            mounted.extend(mounts::read(&text));
        }
        let found = read_one(&file, &text, stack, &mut properties);
        if let Some(stack) = stack {
            count(&mut counted, stack);
        }
        located.extend(found.into_iter().map(|found| Located {
            repo,
            file: shown.clone(),
            found,
        }));
    }
    settle(&mut located, &properties);
    mounts::apply(&mut located, mounted, &properties);
    counted.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    (
        counted
            .into_iter()
            .map(|(stack, _)| stack.label())
            .collect(),
        located,
    )
}

fn count(counted: &mut Vec<(Stack, usize)>, stack: Stack) {
    match counted.iter_mut().find(|(known, _)| *known == stack) {
        Some((_, count)) => *count += 1,
        None => counted.push((stack, 1)),
    }
}

fn read_one(
    file: &str,
    text: &str,
    stack: Option<Stack>,
    properties: &mut Properties,
) -> Vec<Found> {
    if config::settings_file(file) {
        config::read(file, text, properties);
    }
    if stack.is_none() {
        return clients::scan(text, false);
    }
    let text = match stack {
        Some(Stack::Rust) => text.split("#[cfg(test)]").next().unwrap_or(text),
        _ => text,
    };
    let mut found = routes::scan(file, text);
    found.extend(messaging::scan(text));
    found.extend(clients::scan(text, true));
    for (declaration, declared) in crate::tools::repo_map::outline(file, text) {
        if messaging::contract(&declaration, &declared) {
            found.push(Found::new(Kind::Contract, "", declared, 0));
        }
    }
    found
}

fn settle(located: &mut Vec<Located>, properties: &Properties) {
    located.retain_mut(|item| {
        let channel = matches!(item.found.kind, Kind::Publishes | Kind::Consumes);
        if !channel || !item.found.name.starts_with("${") {
            return true;
        }
        match config::resolve(&item.found.name, properties) {
            Some(value) => {
                item.found.name = value;
                true
            }
            None => false,
        }
    });
}
