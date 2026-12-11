use crate::editor::MenuEntry;
use crate::mention::Known;

const DEEP_MATCHES: usize = 50;

pub type Reader<'a> = &'a dyn Fn(&str) -> Vec<String>;

pub fn level(known: &Known, query: &str) -> Vec<MenuEntry> {
    let folder = &query[..query.rfind('/').map_or(0, |at| at + 1)];
    let rest = query[folder.len()..].to_lowercase();
    let mut entries = ranked(&known.dirs, folder, &rest);
    entries.extend(ranked(&known.files, folder, &rest));
    entries.into_iter().map(entry).collect()
}

fn ranked<'a>(paths: &'a [String], folder: &str, rest: &str) -> Vec<&'a str> {
    let mut found: Vec<(bool, String, &str)> = paths
        .iter()
        .filter_map(|path| {
            let head = path.get(..folder.len())?;
            let child = &path[folder.len()..];
            let direct = !child.is_empty() && !child.trim_end_matches('/').contains('/');
            let lower = child.to_lowercase();
            (head.eq_ignore_ascii_case(folder) && direct && lower.contains(rest))
                .then(|| (!lower.starts_with(rest), lower, path.as_str()))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, _, path)| path).collect()
}

pub fn functions(known: &Known, typed: &str, symbols: Reader<'_>) -> Option<Vec<MenuEntry>> {
    let (path, rest) = typed.rsplit_once(':')?;
    if !known.files.iter().any(|file| file == path) {
        return None;
    }
    let rest = rest.to_lowercase();
    let mut found: Vec<(bool, String)> = symbols(path)
        .into_iter()
        .map(|name| (name.to_lowercase(), name))
        .filter(|(lower, _)| lower.contains(&rest))
        .map(|(lower, name)| (!lower.starts_with(&rest), name))
        .collect();
    found.sort_by_key(|(later, _)| *later);
    let entries = found.into_iter().map(|(_, name)| MenuEntry {
        name: format!("#{path}:{name}"),
        description: String::new(),
    });
    Some(entries.collect())
}

pub fn deep(known: &Known, query: &str) -> Vec<MenuEntry> {
    if query.is_empty() || query.contains('/') {
        return Vec::new();
    }
    let below = |path: &&String| path.trim_end_matches('/').contains('/');
    let mut found: Vec<(bool, &String)> = known
        .dirs
        .iter()
        .chain(&known.files)
        .filter(below)
        .map(|path| (base_name(path).to_lowercase(), path))
        .filter(|(name, _)| name.contains(query))
        .map(|(name, path)| (!name.starts_with(query), path))
        .collect();
    found.sort_by_key(|(later, path)| (*later, path.len()));
    found
        .into_iter()
        .take(DEEP_MATCHES)
        .map(|(_, path)| entry(path))
        .collect()
}

fn entry(path: &str) -> MenuEntry {
    MenuEntry {
        name: format!("#{path}"),
        description: String::new(),
    }
}

fn base_name(path: &str) -> &str {
    let path = path.trim_end_matches('/');
    path.rsplit('/').next().unwrap_or(path)
}
