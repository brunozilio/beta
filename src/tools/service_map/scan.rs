use super::config::{self, Properties};
use super::found::{Found, Kind, Stack};
use super::link::Located;
use super::repositories::{configuration, hidden, name, tested};
use super::{MAX_DEPTH, MAX_FILE_BYTES, MAX_FILES, clients, messaging, mounts, routes};
use crate::tools::walk::{looks_binary, readable};
use sdk::ToolCtx;

#[derive(Default)]
pub struct Scanned {
    pub stacks: Vec<&'static str>,
    pub located: Vec<Located>,
    pub names: Vec<String>,
    pub tests: usize,
}

pub fn scan(
    ctx: &ToolCtx,
    repo: usize,
    path: &str,
    deeper: &[&String],
    budget: &mut usize,
    notes: &mut Vec<String>,
) -> Scanned {
    let entries = match readable(ctx.files, ctx.root, path, MAX_DEPTH) {
        Ok(entries) => entries,
        Err(problem) => {
            notes.push(format!("{}: {problem}", name(ctx.root, path)));
            return Scanned::default();
        }
    };
    let mut scanned = Scanned::default();
    let inside = format!("{}/", ctx.root.trim_end_matches('/'));
    let mut properties = Properties::new();
    let mut counted: Vec<(Stack, usize)> = Vec::new();
    let mut mounted = Vec::new();
    for entry in entries {
        let file = entry.path;
        if deeper
            .iter()
            .any(|other| file.starts_with(&format!("{other}/")))
        {
            continue;
        }
        let stack = Stack::of(&file);
        let within = file.strip_prefix(&format!("{path}/")).unwrap_or(&file);
        listed(&mut scanned, &file, within, stack);
        let wanted = stack.is_some() || configuration(&file);
        if !wanted || tested(&file) || hidden(within) {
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
        if let Some(stack) = stack {
            mounted.extend(mounts::read(&text));
            count(&mut counted, stack);
            scanned.tests += usize::from(stack == Stack::Rust && text.contains("#[test]"));
        }
        let found = read_one(&file, &text, stack, &mut properties);
        scanned
            .located
            .extend(found.into_iter().map(|found| Located {
                repo,
                file: shown.clone(),
                found,
            }));
    }
    settle(&mut scanned.located, &properties);
    mounts::apply(&mut scanned.located, mounted, &properties);
    scanned.stacks = ranked(counted);
    scanned
}

fn listed(scanned: &mut Scanned, file: &str, within: &str, stack: Option<Stack>) {
    scanned.names.push(within.to_string());
    if stack.is_some() && tested(file) {
        scanned.tests += 1;
    }
}

fn ranked(mut counted: Vec<(Stack, usize)>) -> Vec<&'static str> {
    counted.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    counted
        .into_iter()
        .map(|(stack, _)| stack.label())
        .collect()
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
        if messaging::contract(&declaration, &declared) && !messaging::behaviour(text, &declared) {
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
