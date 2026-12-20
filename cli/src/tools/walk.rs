use super::ignore::{self, Ignore};
use crate::hooks::guardrails::protected;
use sdk::ports::{Entry, Files};

const SKIPPED: [&str; 3] = [".git", "target", "node_modules"];
const MAX_ENTRIES: usize = 20_000;
const MAX_DEPTH: usize = 20;
const SNIFFED_BYTES: usize = 8_000;

fn name(path: &str) -> &str {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path)
}

pub fn workspace_files(files: &dyn Files, root: &str) -> Result<Vec<String>, String> {
    let inside = format!("{}/", root.trim_end_matches('/'));
    let entries = walk(files, root, root, MAX_DEPTH)?;
    Ok(entries
        .into_iter()
        .filter(|entry| !entry.folder)
        .filter_map(|entry| entry.path.strip_prefix(&inside).map(str::to_string))
        .collect())
}

pub fn looks_binary(text: &str) -> bool {
    text.bytes().take(SNIFFED_BYTES).any(|byte| byte == 0)
}

fn above(root: &str, folder: &str) -> Vec<String> {
    let root = root.trim_end_matches('/');
    let Some(rest) = folder
        .trim_end_matches('/')
        .strip_prefix(&format!("{root}/"))
    else {
        return Vec::new();
    };
    let mut current = root.to_string();
    let mut found = vec![current.clone()];
    let parts: Vec<&str> = rest.split('/').collect();
    for part in parts.iter().take(parts.len().saturating_sub(1)) {
        current = format!("{current}/{part}");
        found.push(current.clone());
    }
    found
}

pub fn within(files: &dyn Files, bound: &str, path: &str) -> Option<String> {
    let real = files.real(path);
    let inside = real
        .strip_prefix(bound.trim_end_matches('/'))
        .is_some_and(|rest| rest.starts_with('/'));
    (inside && !protected(path) && !protected(&real)).then_some(real)
}

pub fn readable(
    files: &dyn Files,
    root: &str,
    folder: &str,
    depth: usize,
) -> Result<Vec<Entry>, String> {
    let entries = walk(files, root, folder, depth)?;
    let bound = files.real(folder);
    let mut kept: Vec<Entry> = entries
        .into_iter()
        .filter(|entry| !entry.folder)
        .filter_map(|entry| within(files, &bound, &entry.path))
        .map(|path| Entry {
            path,
            folder: false,
        })
        .collect();
    kept.sort_by(|a, b| a.path.cmp(&b.path));
    kept.dedup();
    Ok(kept)
}

fn unlinked(files: &dyn Files, real: &str, entry: &Entry) -> Option<String> {
    let inner = format!("{}/{}", real.trim_end_matches('/'), name(&entry.path));
    (files.real(&entry.path) == inner).then_some(inner)
}

pub fn walk(
    files: &dyn Files,
    root: &str,
    folder: &str,
    depth: usize,
) -> Result<Vec<Entry>, String> {
    let mut ignore = Ignore::default();
    for parent in above(root, folder) {
        ignore.load(files, &parent);
    }
    let mut found = Vec::new();
    let mut pending = vec![(folder.to_string(), files.real(folder), 1)];
    while let Some((current, real, level)) = pending.pop() {
        let mut entries = files.list(&current)?;
        let home = toolbox::brand::folder();
        if entries
            .iter()
            .any(|entry| !entry.folder && name(&entry.path) == ignore::FILE)
        {
            ignore.load(files, &current);
        }
        entries.retain(|entry| {
            let named = name(&entry.path);
            !SKIPPED.contains(&named) && named != home && !ignore.ignores(&entry.path, entry.folder)
        });
        for entry in entries {
            if entry.folder
                && level < depth
                && let Some(inner) = unlinked(files, &real, &entry)
            {
                pending.push((entry.path.clone(), inner, level + 1));
            }
            found.push(entry);
        }
        if found.len() > MAX_ENTRIES {
            return Err(format!(
                "more than {MAX_ENTRIES} entries under {folder}; pass a narrower folder"
            ));
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}

#[cfg(test)]
mod tests;
