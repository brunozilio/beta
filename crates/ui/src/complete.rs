use super::editor::{Line, MenuEntry, menu_matches};
use super::mention::Known;

const FILE_MATCHES: usize = 50;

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
}

pub fn complete(line: &Line, sources: &Sources<'_>) -> Option<Completion> {
    let found = commands(line, sources.commands)
        .or_else(|| arguments(line, sources.arguments))
        .or_else(|| mentions(line, sources.known))?;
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

fn mentions(line: &Line, known: &Known) -> Option<Completion> {
    let before = &line.text[..line.cursor];
    let start = before.rfind([' ', '\n']).map_or(0, |at| at + 1);
    let query = before[start..].strip_prefix('@')?.to_lowercase();
    let named = |entries: &[MenuEntry]| -> Vec<MenuEntry> {
        let mut found: Vec<(bool, &MenuEntry)> = entries
            .iter()
            .map(|entry| (entry.name.to_lowercase(), entry))
            .filter(|(name, _)| name.contains(&query))
            .map(|(name, entry)| (!name.starts_with(&query), entry))
            .collect();
        found.sort_by_key(|(later, _)| *later);
        found
            .into_iter()
            .map(|(_, entry)| MenuEntry {
                name: format!("@{}", entry.name),
                description: entry.description.clone(),
            })
            .collect()
    };
    let mut entries = named(&known.agents);
    entries.extend(named(&known.skills));
    entries.extend(files(&known.dirs, &query));
    entries.extend(files(&known.files, &query));
    Some(Completion {
        start,
        end: line.cursor,
        kind: Kind::Mention,
        entries,
    })
}

fn files(files: &[String], query: &str) -> Vec<MenuEntry> {
    let mut found: Vec<(bool, &String)> = files
        .iter()
        .filter(|path| path.to_lowercase().contains(query))
        .map(|path| (!base_name(path).to_lowercase().starts_with(query), path))
        .collect();
    found.sort_by_key(|(later, path)| (*later, path.len()));
    found
        .into_iter()
        .take(FILE_MATCHES)
        .map(|(_, path)| MenuEntry {
            name: format!("@{path}"),
            description: String::new(),
        })
        .collect()
}

fn base_name(path: &str) -> &str {
    let path = path.trim_end_matches('/');
    path.rsplit('/').next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str) -> MenuEntry {
        MenuEntry {
            name: name.to_string(),
            description: String::new(),
        }
    }

    fn names(completion: &Completion) -> Vec<&str> {
        completion.entries.iter().map(|e| e.name.as_str()).collect()
    }

    fn sources<'a>(
        commands: &'a [MenuEntry],
        arguments: &'a [(String, Vec<MenuEntry>)],
        known: &'a Known,
    ) -> Sources<'a> {
        Sources {
            commands,
            arguments,
            known,
        }
    }

    fn known(files: &[&str]) -> Known {
        Known {
            files: files.iter().map(|path| path.to_string()).collect(),
            ..Known::default()
        }
    }

    #[test]
    fn slash_completes_command_names() {
        let commands = [entry("model"), entry("memory")];
        let found = complete(&Line::of("/mo"), &sources(&commands, &[], &known(&[]))).unwrap();
        assert_eq!(names(&found), vec!["/model"]);
        assert_eq!(found.kind, Kind::Command);
        let line = apply(&Line::of("/mo"), &found, &found.entries[0]);
        assert_eq!(line, Line::of("/model "));
    }

    #[test]
    fn command_arguments_complete_after_the_space() {
        let arguments = [(
            "model".to_string(),
            vec![entry("granite4"), entry("qwen3"), entry("qwen3-coder")],
        )];
        let none = known(&[]);
        let source = sources(&[], &arguments, &none);
        let found = complete(&Line::of("/model qw"), &source).unwrap();
        assert_eq!(names(&found), vec!["qwen3", "qwen3-coder"]);
        assert_eq!(found.kind, Kind::Argument);
        let line = apply(&Line::of("/model qw"), &found, &found.entries[1]);
        assert_eq!(line.text, "/model qwen3-coder ");
        assert!(complete(&Line::of("/model qwen3 x"), &source).is_none());
        let levels = [("effort".to_string(), vec![entry("default"), entry("low")])];
        let found = complete(&Line::of("/effort l"), &sources(&[], &levels, &none)).unwrap();
        assert_eq!(names(&found), vec!["low", "default"]);
        assert!(complete(&Line::of("/effort x"), &source).is_none());
    }

    #[test]
    fn at_sign_completes_files_with_name_matches_first() {
        let files = known(&[
            "src/lib.rs",
            "docs/calib.md",
            "crates/ui/src/lib.rs",
            "README.md",
        ]);
        let source = sources(&[], &[], &files);
        let found = complete(&Line::of("read @lib"), &source).unwrap();
        assert_eq!(
            names(&found),
            vec!["@src/lib.rs", "@crates/ui/src/lib.rs", "@docs/calib.md"]
        );
        let line = apply(&Line::of("read @lib"), &found, &found.entries[0]);
        assert_eq!(line.text, "read @src/lib.rs ");
        assert!(complete(&Line::of("mail me@x"), &source).is_none());
        assert!(complete(&Line::of("@zzz"), &source).is_none());
    }

    #[test]
    fn at_sign_offers_agents_then_skills_then_folders_then_files() {
        let mut known = Known {
            skills: vec![entry("planning")],
            agents: vec![entry("plan"), entry("explore")],
            ..Known::default()
        };
        known.set_files(vec!["src/plan.rs".to_string(), "plans/q1.md".to_string()]);
        let found = complete(&Line::of("ask @pla"), &sources(&[], &[], &known)).unwrap();
        assert_eq!(
            names(&found),
            vec![
                "@plan",
                "@planning",
                "@plans/",
                "@src/plan.rs",
                "@plans/q1.md"
            ]
        );
        assert_eq!(found.kind, Kind::Mention);
        let line = apply(&Line::of("ask @pla"), &found, &found.entries[0]);
        assert_eq!(line.text, "ask @plan ");
    }
}
