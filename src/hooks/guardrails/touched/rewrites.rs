use super::super::commands::base;

const RUNNERS: [&str; 22] = [
    "npx", "npm", "pnpm", "yarn", "bun", "bunx", "node", "deno", "python", "python3", "uv", "uvx",
    "poetry", "pipx", "bundle", "dotnet", "go", "cargo", "mvn", "gradle", "gradlew", "make",
];
const PASSED: [&str; 5] = ["exec", "run", "dlx", "x", "tool"];
const BUILDS: [&str; 3] = ["mvn", "gradle", "gradlew"];
const TASKS: [&str; 2] = ["apply", "format"];
const WHOLE: [(&str, &str); 5] = [
    ("cargo", "fmt"),
    ("cargo", "fix"),
    ("go", "fmt"),
    ("go", "fix"),
    ("dotnet", "format"),
];
const FLAGS: [&str; 5] = ["--write", "--fix", "--in-place", "--apply", "--replace"];
const SHORT: [(&str, &str); 9] = [
    ("prettier", "w"),
    ("gofmt", "w"),
    ("goimports", "w"),
    ("shfmt", "w"),
    ("clang-format", "i"),
    ("autopep8", "i"),
    ("yapf", "i"),
    ("rubocop", "aA"),
    ("ktlint", "F"),
];
const TOOLS: [&str; 5] = ["black", "isort", "rustfmt", "stylua", "swiftformat"];
const VERBS: [(&str, &str); 4] = [
    ("ruff", "format"),
    ("terraform", "fmt"),
    ("dprint", "fmt"),
    ("php-cs-fixer", "fix"),
];
const SPOKEN: [&str; 5] = ["format", "fmt", "fix", "check", "lint"];
const CHECKS: [&str; 7] = [
    "--check",
    "--diff",
    "--dry-run",
    "--verify-no-changes",
    "--list-different",
    "--help",
    "--version",
];

pub enum Rewrite {
    Whole,
    Paths(Vec<String>),
}

fn flag(word: &str) -> bool {
    word.starts_with('-')
}

fn long(word: &str) -> bool {
    let name = word.split('=').next().unwrap_or(word);
    FLAGS.contains(&name) || name.starts_with("--fix-")
}

fn short(tool: &str, word: &str) -> bool {
    let letters = SHORT.iter().find(|(known, _)| *known == tool);
    let given = word.strip_prefix('-').filter(|rest| !rest.starts_with('-'));
    letters
        .zip(given)
        .is_some_and(|((_, letters), given)| given.chars().any(|c| letters.contains(c)))
}

fn tool<'a>(name: &'a str, rest: &'a [String]) -> (&'a str, &'a [String]) {
    if !RUNNERS.contains(&name) {
        return (name, rest);
    }
    let named = |word: &String| !flag(word) && !PASSED.contains(&word.as_str());
    match rest.iter().position(named) {
        Some(at) => (base(&rest[at]), &rest[at + 1..]),
        None => (name, rest),
    }
}

fn whole(name: &str, tool: &str, rest: &[String]) -> bool {
    let task = |word: &String| {
        let word = word.to_lowercase();
        !flag(&word) && TASKS.iter().any(|task| word.contains(task))
    };
    WHOLE.contains(&(name, tool))
        || (name == "cargo" && tool == "clippy" && rest.iter().any(|word| long(word)))
        || (BUILDS.contains(&name) && rest.iter().any(task))
}

pub fn rewrite(name: &str, rest: &[String]) -> Option<Rewrite> {
    if name == "git" || rest.iter().any(|word| CHECKS.contains(&word.as_str())) {
        return None;
    }
    let (tool, after) = tool(name, rest);
    if whole(name, tool, rest) {
        return Some(Rewrite::Whole);
    }
    let spoken = after.iter().find(|word| !flag(word));
    let verb = spoken.is_some_and(|verb| VERBS.contains(&(tool, verb.as_str())));
    let flagged = rest.iter().any(|word| long(word) || short(tool, word));
    if !(flagged || verb || TOOLS.contains(&tool)) {
        return None;
    }
    let place = |word: &&String| !flag(word) && !SPOKEN.contains(&word.as_str());
    let paths: Vec<String> = after.iter().filter(place).cloned().collect();
    Some(match paths.is_empty() {
        true => Rewrite::Whole,
        false => Rewrite::Paths(paths),
    })
}
