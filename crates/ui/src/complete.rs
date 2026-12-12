use super::editor::{Line, MenuEntry, menu_matches};
use super::mention::Known;

mod paths;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Command,
    Argument,
    Mention,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
    pub entries: Vec<MenuEntry>,
}

pub struct Sources<'a> {
    pub commands: &'a [MenuEntry],
    pub arguments: &'a [(String, Vec<MenuEntry>)],
    pub known: &'a Known,
    pub symbols: paths::Reader<'a>,
}

pub fn complete(line: &Line, sources: &Sources<'_>) -> Option<Completion> {
    let found = commands(line, sources.commands)
        .or_else(|| arguments(line, sources.arguments))
        .or_else(|| mentions(line, sources))?;
    (!found.entries.is_empty()).then_some(found)
}

pub fn apply(line: &Line, completion: &Completion, entry: &MenuEntry) -> Line {
    let mut text = line.text.clone();
    text.replace_range(
        completion.start..completion.end,
        &format!("{} ", entry.name),
    );
    let cursor = completion.start + entry.name.len() + 1;
    Line { text, cursor }
}

pub fn open(
    line: &Line,
    completion: &Completion,
    entry: &MenuEntry,
    symbols: paths::Reader<'_>,
) -> Option<Line> {
    let path = entry.name.strip_prefix('#')?;
    let opened = if path.ends_with('/') {
        entry.name.clone()
    } else if !path.contains(':') && !symbols(path).is_empty() {
        format!("{}:", entry.name)
    } else {
        return None;
    };
    let mut text = line.text.clone();
    text.replace_range(completion.start..completion.end, &opened);
    let cursor = completion.start + opened.len();
    Some(Line { text, cursor })
}

pub fn back(line: &Line, completion: &Completion) -> Option<Line> {
    let typed = line.text[completion.start..completion.end].strip_prefix('#')?;
    let folder = match typed.rsplit_once(':') {
        Some((file, _)) => &file[..file.rfind('/').map_or(0, |at| at + 1)],
        None => {
            let current = typed[..typed.rfind('/')?].trim_end_matches('/');
            &current[..current.rfind('/').map_or(0, |at| at + 1)]
        }
    };
    let back = format!("#{folder}");
    let mut text = line.text.clone();
    text.replace_range(completion.start..completion.end, &back);
    let cursor = completion.start + back.len();
    Some(Line { text, cursor })
}

fn commands(line: &Line, entries: &[MenuEntry]) -> Option<Completion> {
    let found = menu_matches(&line.text, entries);
    if found.is_empty() {
        return None;
    }
    let entries = found
        .iter()
        .map(|&index| MenuEntry {
            name: format!("/{}", entries[index].name),
            description: entries[index].description.clone(),
        })
        .collect();
    Some(Completion {
        start: 0,
        end: line.text.len(),
        kind: Kind::Command,
        entries,
    })
}

fn arguments(line: &Line, arguments: &[(String, Vec<MenuEntry>)]) -> Option<Completion> {
    if line.cursor != line.text.len() {
        return None;
    }
    let (command, typed) = line.text.strip_prefix('/')?.split_once(' ')?;
    if typed.contains(' ') {
        return None;
    }
    let (_, choices) = arguments.iter().find(|(name, _)| name == command)?;
    let typed_lower = typed.to_lowercase();
    let mut found: Vec<(bool, &MenuEntry)> = choices
        .iter()
        .filter(|entry| entry.name != typed)
        .map(|entry| (entry.name.to_lowercase(), entry))
        .filter(|(name, _)| name.contains(&typed_lower))
        .map(|(name, entry)| (!name.starts_with(&typed_lower), entry))
        .collect();
    found.sort_by_key(|(later, _)| *later);
    let entries = found.into_iter().map(|(_, entry)| entry.clone()).collect();
    Some(Completion {
        start: line.text.len() - typed.len(),
        end: line.text.len(),
        kind: Kind::Argument,
        entries,
    })
}

fn mentions(line: &Line, sources: &Sources<'_>) -> Option<Completion> {
    let known = sources.known;
    let before = &line.text[..line.cursor];
    let start = before.rfind([' ', '\n']).map_or(0, |at| at + 1);
    let word = &before[start..];
    let entries = if let Some(typed) = word.strip_prefix('#') {
        paths::functions(known, typed, sources.symbols).unwrap_or_else(|| {
            let mut entries = paths::level(known, typed);
            entries.extend(paths::deep(known, &typed.to_lowercase()));
            entries
        })
    } else if let Some(typed) = word.strip_prefix('@') {
        named(&known.agents, '@', &typed.to_lowercase())
    } else {
        let typed = word.strip_prefix('/').filter(|_| start > 0)?;
        named(&known.skills, '/', &typed.to_lowercase())
    };
    Some(Completion {
        start,
        end: line.cursor,
        kind: Kind::Mention,
        entries,
    })
}

fn named(entries: &[MenuEntry], sigil: char, query: &str) -> Vec<MenuEntry> {
    let mut found: Vec<(bool, &MenuEntry)> = entries
        .iter()
        .map(|entry| (entry.name.to_lowercase(), entry))
        .filter(|(name, _)| name.contains(query))
        .map(|(name, entry)| (!name.starts_with(query), entry))
        .collect();
    found.sort_by_key(|(later, _)| *later);
    found
        .into_iter()
        .map(|(_, entry)| MenuEntry {
            name: format!("{sigil}{}", entry.name),
            description: entry.description.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests;
