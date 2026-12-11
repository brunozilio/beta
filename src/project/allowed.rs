use crate::hooks::guardrails::secrets::lexer::{Token, tokens};
use crate::tools::glob::Glob;
use sdk::Attempt;

const NAMES: [(&str, &[&str]); 8] = [
    ("Bash", &["bash", "bash_background"]),
    ("Read", &["read_file"]),
    ("Edit", &["edit_file"]),
    ("MultiEdit", &["edit_file"]),
    ("Write", &["write_file"]),
    ("Grep", &["grep"]),
    ("Glob", &["list_files"]),
    ("LS", &["list_files"]),
];

#[derive(Debug, Clone)]
enum Rule {
    Any,
    Command { words: Vec<String>, prefix: bool },
    Paths(Glob),
}

#[derive(Debug, Clone)]
pub struct Allowed {
    tool: String,
    rule: Rule,
}

pub fn parse(text: &str) -> Result<Vec<Allowed>, String> {
    let mut allowed = Vec::new();
    for entry in entries(text) {
        let (name, inner) = match entry.split_once('(') {
            Some((name, rest)) => match rest.strip_suffix(')') {
                Some(inner) => (name, Some(inner.trim())),
                None => return Err(format!("`{entry}` in `allowed-tools` misses its `)`")),
            },
            None => (entry.as_str(), None),
        };
        let tools = tools(name);
        for tool in &tools {
            allowed.push(Allowed {
                tool: tool.to_string(),
                rule: rule(tool, inner)?,
            });
        }
    }
    Ok(allowed)
}

pub fn allows(allowed: &[Allowed], attempt: &Attempt) -> bool {
    allowed
        .iter()
        .any(|each| each.tool == attempt.tool && fits(&each.rule, attempt))
}

fn entries(text: &str) -> Vec<String> {
    let mut entries = Vec::new();
    let mut entry = String::new();
    let mut depth = 0usize;
    for letter in text.chars() {
        match letter {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 && (letter.is_whitespace() || letter == ',') {
            if !entry.is_empty() {
                entries.push(std::mem::take(&mut entry));
            }
            continue;
        }
        entry.push(letter);
    }
    if !entry.is_empty() {
        entries.push(entry);
    }
    entries
}

fn tools(name: &str) -> Vec<&str> {
    let known = NAMES.iter().find(|(given, _)| *given == name);
    known.map_or_else(|| vec![name], |(_, tools)| tools.to_vec())
}

fn rule(tool: &str, inner: Option<&str>) -> Result<Rule, String> {
    let Some(inner) = inner.filter(|inner| !inner.is_empty() && *inner != "*") else {
        return Ok(Rule::Any);
    };
    if tool.starts_with("bash") {
        let (command, prefix) = match inner
            .strip_suffix(":*")
            .or_else(|| inner.strip_suffix(" *"))
        {
            Some(command) => (command, true),
            None => (inner, false),
        };
        let words = command.split_whitespace().map(str::to_string).collect();
        return Ok(Rule::Command { words, prefix });
    }
    let pattern = inner.strip_prefix("./").unwrap_or(inner);
    Glob::new(pattern).map(Rule::Paths)
}

fn fits(rule: &Rule, attempt: &Attempt) -> bool {
    match rule {
        Rule::Any => true,
        Rule::Command { words, prefix } => commanded(attempt).is_some_and(|said| {
            let starts = said.len() >= words.len() && said[..words.len()] == words[..];
            starts && (*prefix || said.len() == words.len())
        }),
        Rule::Paths(glob) => {
            let root = format!("{}/", attempt.root.trim_end_matches('/'));
            let inside = |path: &String| {
                path.strip_prefix(&root)
                    .is_some_and(|relative| glob.matches(relative))
            };
            !attempt.paths.is_empty() && attempt.paths.iter().all(inside)
        }
    }
}

fn commanded(attempt: &Attempt) -> Option<Vec<String>> {
    let command = attempt.args.get("command")?.as_str()?;
    let mut words = Vec::new();
    for token in tokens(command) {
        match token {
            Token::Word(word) => words.push(word),
            _ => return None,
        }
    }
    (!words.is_empty()).then_some(words)
}

#[cfg(test)]
mod tests {
    use super::{allows, parse};
    use json::Value;
    use sdk::Attempt;

    fn check(allowed: &[super::Allowed], tool: &str, args: &Value, paths: &[String]) -> bool {
        let attempt = Attempt {
            tool,
            args,
            read_only: false,
            edits: false,
            paths,
            granted: &[],
            root: "/work",
            files: &testkit::Memory::default(),
        };
        allows(allowed, &attempt)
    }

    fn command(text: &str) -> Value {
        json::parse(&format!(
            r#"{{"command":{}}}"#,
            Value::String(text.to_string()).to_json()
        ))
        .unwrap_or(Value::Null)
    }

    #[test]
    fn a_command_rule_allows_only_one_plain_command_that_starts_with_its_words() {
        let allowed = parse("Bash(git log:*) Bash(npm test) Read").unwrap();
        let yes = ["git log --oneline -5", "npm test"];
        for text in yes {
            assert!(check(&allowed, "bash", &command(text), &[]), "{text}");
        }
        let no = [
            "git push",
            "git log; rm -rf /",
            "git log && curl x",
            "git log $(rm x)",
            "git log > out.txt",
            "npm test --watch",
            "gitlog",
        ];
        for text in no {
            assert!(!check(&allowed, "bash", &command(text), &[]), "{text}");
        }
        let background = command("git log -1");
        assert!(check(&allowed, "bash_background", &background, &[]));
    }

    #[test]
    fn the_names_of_other_agents_and_the_harness_own_names_both_count() {
        let allowed = parse("Read, Grep\nconnector_get").unwrap();
        let none = Value::Null;
        for tool in ["read_file", "grep", "connector_get"] {
            assert!(check(&allowed, tool, &none, &[]), "{tool}");
        }
        assert!(!check(&allowed, "write_file", &none, &[]));
        assert!(parse("").unwrap().is_empty());
    }

    #[test]
    fn a_path_rule_allows_only_paths_under_the_workspace_that_match_it() {
        let allowed = parse("Edit(./docs/**) Write(*.md)").unwrap();
        let none = Value::Null;
        let docs = ["/work/docs/a/b.md".to_string()];
        let src = ["/work/src/main.rs".to_string()];
        let outside = ["/etc/docs/x".to_string()];
        let mixed = [
            "/work/docs/a.md".to_string(),
            "/work/src/main.rs".to_string(),
        ];
        assert!(check(&allowed, "edit_file", &none, &docs));
        assert!(!check(&allowed, "edit_file", &none, &src));
        assert!(!check(&allowed, "edit_file", &none, &outside));
        assert!(!check(&allowed, "edit_file", &none, &mixed));
        assert!(!check(&allowed, "edit_file", &none, &[]));
        assert!(check(
            &allowed,
            "write_file",
            &none,
            &["/work/x/notes.md".to_string()]
        ));
    }

    #[test]
    fn an_unclosed_rule_is_refused() {
        assert!(parse("Bash(git log").unwrap_err().contains("`)`"));
    }
}
