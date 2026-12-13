const MAX_SIGNATURE: usize = 160;
const JAVA_TYPES: [&str; 5] = ["class", "interface", "enum", "record", "@interface"];
const JAVA_MODIFIERS: [&str; 12] = [
    "public",
    "protected",
    "private",
    "static",
    "final",
    "abstract",
    "sealed",
    "non-sealed",
    "default",
    "synchronized",
    "native",
    "strictfp",
];
const STATEMENTS: [&str; 16] = [
    "return", "new", "throw", "else", "if", "for", "while", "switch", "catch", "case", "do", "try",
    "yield", "assert", "super", "this",
];
const SCRIPT_PREFIXES: [&str; 11] = [
    "export",
    "default",
    "declare",
    "abstract",
    "async",
    "public",
    "private",
    "protected",
    "static",
    "readonly",
    "override",
];
const SCRIPT_KINDS: [&str; 7] = [
    "class",
    "interface",
    "enum",
    "type",
    "function",
    "function*",
    "namespace",
];
const SCRIPT_VARIABLES: [&str; 3] = ["const", "let", "var"];
const CYPRESS_COMMANDS: [&str; 2] = ["Cypress.Commands.add(", "Cypress.Commands.overwrite("];
const RUST_PREFIXES: [&str; 5] = ["async", "unsafe", "const", "extern", "default"];
const RUST_KINDS: [&str; 4] = ["fn", "struct", "enum", "trait"];
const RUST_TESTS: &str = "#[cfg(test)]";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub line: usize,
    pub text: String,
    pub name: Option<String>,
}

pub(super) type Name = Option<String>;
type Finder = fn(&str) -> Option<Name>;

fn finder(path: &str) -> Option<Finder> {
    let extension = path.rsplit_once('.').map(|(_, extension)| extension)?;
    match extension {
        "java" => Some(java),
        "py" => Some(python),
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => Some(script),
        "rs" => Some(rust),
        "go" => Some(super::stacks::go),
        "cs" => Some(super::stacks::csharp),
        "kt" | "kts" => Some(super::stacks::kotlin),
        _ => None,
    }
}

pub fn supported(path: &str) -> bool {
    finder(path).is_some()
}

pub fn extract(path: &str, text: &str) -> Vec<Declaration> {
    let Some(find) = finder(path) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut in_comment = false;
    for (index, line) in text.lines().enumerate() {
        let code = line.trim();
        if code.starts_with(RUST_TESTS) && path.ends_with(".rs") {
            break;
        }
        if in_comment || code.starts_with("/*") {
            in_comment = !code.contains("*/");
            continue;
        }
        if code.starts_with("//") || code.starts_with('*') || code.starts_with('#') {
            continue;
        }
        if let Some(name) = find(line) {
            found.push(Declaration {
                line: index + 1,
                text: signature(line),
                name,
            });
        }
    }
    found
}

fn signature(line: &str) -> String {
    let line = line.trim_end();
    let line = line.strip_suffix('{').map_or(line, str::trim_end);
    match line.char_indices().nth(MAX_SIGNATURE) {
        Some((cut, _)) => format!("{}...", &line[..cut]),
        None => line.to_string(),
    }
}

pub(super) fn leading(word: &str) -> Option<String> {
    let name: String = word
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$')
        .collect();
    let starts = name.chars().next()?;
    (!starts.is_ascii_digit()).then_some(name)
}

pub(super) fn named(name: Option<String>) -> Option<Name> {
    name.map(Some)
}

fn java(line: &str) -> Option<Name> {
    let code = line.trim();
    if code.starts_with("package ") {
        return Some(None);
    }
    let words: Vec<&str> = code.split_whitespace().collect();
    if let Some(at) = words.iter().position(|word| JAVA_TYPES.contains(word)) {
        let modifiers = &words[..at];
        if modifiers
            .iter()
            .all(|word| JAVA_MODIFIERS.contains(word) || word.starts_with('@'))
        {
            return named(words.get(at + 1).and_then(|word| leading(word)));
        }
    }
    named(method(code))
}

pub(super) fn method(code: &str) -> Option<String> {
    let head = &code[..code.find('(')?];
    if head.contains('=') || head.contains('"') || head.contains('.') {
        return None;
    }
    let words: Vec<&str> = head.split_whitespace().collect();
    let (first, name) = (words.first()?, words.last()?);
    if words.len() < 2 || STATEMENTS.contains(first) || STATEMENTS.contains(name) {
        return None;
    }
    let name = leading(name)?;
    let ends = [')', '{', ',', ';'];
    let declared = ends.iter().any(|end| code.ends_with(*end)) || code.contains(" throws ");
    declared.then_some(name)
}

fn python(line: &str) -> Option<Name> {
    let code = line.trim_start();
    let code = code.strip_prefix("async ").unwrap_or(code);
    let rest = code
        .strip_prefix("def ")
        .or_else(|| code.strip_prefix("class "))?;
    named(leading(rest))
}

fn script(line: &str) -> Option<Name> {
    let code = line.trim();
    if let Some(name) = cypress(code) {
        return Some(Some(name));
    }
    let words: Vec<&str> = code.split_whitespace().collect();
    let skipped = words
        .iter()
        .take_while(|word| SCRIPT_PREFIXES.contains(word))
        .count();
    let kind = words.get(skipped)?;
    let next = words.get(skipped + 1).copied().unwrap_or_default();
    let exported = words.first() == Some(&"export");
    let top = !line.starts_with(char::is_whitespace);
    if SCRIPT_KINDS.contains(kind) {
        return named(leading(next));
    }
    if SCRIPT_VARIABLES.contains(kind) && (exported || (top && code.contains("=>"))) {
        return named(leading(next));
    }
    if skipped > 0 && !exported && kind.contains('(') {
        return named(leading(kind));
    }
    None
}

fn cypress(code: &str) -> Option<String> {
    let rest = CYPRESS_COMMANDS
        .iter()
        .find_map(|start| code.strip_prefix(start))?;
    let quote = rest.chars().next().filter(|c| "'\"`".contains(*c))?;
    let name = rest[1..].split(quote).next()?;
    (!name.is_empty()).then(|| name.to_string())
}

fn rust(line: &str) -> Option<Name> {
    let code = line.trim();
    let words: Vec<&str> = code.split_whitespace().collect();
    let skipped = words
        .iter()
        .take_while(|word| {
            word.starts_with("pub") || word.starts_with('"') || RUST_PREFIXES.contains(word)
        })
        .count();
    let kind = words.get(skipped)?;
    if RUST_KINDS.contains(kind) {
        return named(leading(words.get(skipped + 1)?));
    }
    if *kind == "impl" || kind.starts_with("impl<") {
        return Some(None);
    }
    None
}

#[cfg(test)]
mod tests;
