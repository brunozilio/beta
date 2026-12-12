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
mod tests {
    use super::*;

    fn outline(path: &str, text: &str) -> Vec<(usize, String, String)> {
        extract(path, text)
            .into_iter()
            .map(|found| (found.line, found.text, found.name.unwrap_or_default()))
            .collect()
    }

    fn names(path: &str, text: &str) -> Vec<String> {
        extract(path, text)
            .into_iter()
            .filter_map(|found| found.name)
            .collect()
    }

    #[test]
    fn java_gives_the_package_the_types_and_the_method_signatures() {
        let text = "package com.acme.orders;\n\nimport java.util.List;\n\n@Service\npublic class OrderService implements Orders {\n    private final Repo repo;\n\n    public OrderService(Repo repo) {\n        this.repo = repo;\n    }\n\n    @Override\n    public List<Order> find(String id) throws NotFound {\n        if (id == null) {\n            throw new NotFound(id);\n        }\n        return repo.find(id);\n    }\n\n    interface Port {\n        void save(Order order);\n    }\n}\n";
        assert_eq!(
            outline("OrderService.java", text),
            vec![
                (1, "package com.acme.orders;".into(), String::new()),
                (
                    6,
                    "public class OrderService implements Orders".into(),
                    "OrderService".into()
                ),
                (
                    9,
                    "    public OrderService(Repo repo)".into(),
                    "OrderService".into()
                ),
                (
                    14,
                    "    public List<Order> find(String id) throws NotFound".into(),
                    "find".into()
                ),
                (21, "    interface Port".into(), "Port".into()),
                (22, "        void save(Order order);".into(), "save".into()),
            ]
        );
    }

    #[test]
    fn java_comments_and_calls_are_not_declarations() {
        let text = "/*\n public class Hidden {\n */\n// void gone() {\nfoo(bar);\nString s = make(1);\n} else if (ready) {\n} catch (Exception e) {\n";
        assert!(names("A.java", text).is_empty());
    }

    #[test]
    fn python_gives_classes_and_functions() {
        let text = "import os\n\nclass Repo(Base):\n    def find(self, id):\n        return None\n\nasync def main():\n    pass\n# def commented():\n";
        assert_eq!(
            outline("repo.py", text),
            vec![
                (3, "class Repo(Base):".into(), "Repo".into()),
                (4, "    def find(self, id):".into(), "find".into()),
                (7, "async def main():".into(), "main".into()),
            ]
        );
    }

    #[test]
    fn typescript_gives_classes_functions_exports_and_cypress_commands() {
        let text = "export default class LoginPage {\n  private readonly url: string;\n  public async open(user: User): Promise<void> {\n    cy.visit(this.url);\n  }\n}\nexport function login(name: string) {\n}\nexport const API = '/api';\nconst helper = (a) => a;\nexport interface Props {\n}\ntype Id = string;\nCypress.Commands.add('loginAs', (role) => {\n});\n";
        assert_eq!(
            names("login.cy.ts", text),
            vec![
                "LoginPage",
                "open",
                "login",
                "API",
                "helper",
                "Props",
                "Id",
                "loginAs"
            ]
        );
    }

    #[test]
    fn rust_gives_items_shows_impls_without_a_name_and_stops_at_the_tests() {
        let text = "pub struct Grep;\n\nimpl Tool for Grep {\n    fn name(&self) -> &'static str {\n        \"grep\"\n    }\n}\n\nimpl<T: Clone> Stack<T> {\n}\npub(crate) async fn run() {}\npub enum Kind {}\npub trait Port {}\n\n#[cfg(test)]\nmod tests {\n    fn hidden() {}\n}\n";
        assert_eq!(
            names("grep.rs", text),
            vec!["Grep", "name", "run", "Kind", "Port"]
        );
        assert_eq!(extract("grep.rs", text)[1].text, "impl Tool for Grep");
        assert_eq!(extract("grep.rs", text).len(), 7);
    }

    #[test]
    fn other_files_have_no_declarations() {
        assert!(!supported("README.md"));
        assert!(supported("src/App.tsx"));
        assert!(extract("pom.xml", "<project/>").is_empty());
    }

    #[test]
    fn long_signatures_are_cut() {
        let long = format!("def f({}):", "a, ".repeat(100));
        let found = extract("x.py", &long);
        assert!(found[0].text.ends_with("..."));
        assert!(found[0].text.chars().count() <= MAX_SIGNATURE + 3);
    }
}
