use crate::value::cut;
use toolbox::shell::lexer::LOOSE;
use toolbox::shell::{program, steps};

pub const GATE: u64 = 3;
const WHOLE: u64 = 2;
const PART: u64 = 1;
const COMMAND: usize = 200;
const PRINTED: usize = 10;
const NAMED: [&str; 4] = ["test", "spec", "check", "jest"];
const GOALS: [&str; 6] = ["test", "tests", "check", "checks", "verify", "ci"];
const BUILDERS: [&str; 9] = [
    "make", "gmake", "just", "task", "gradle", "gradlew", "mvn", "mvnw", "rake",
];
const RUNNERS: [&str; 13] = [
    "jest",
    "vitest",
    "pytest",
    "py.test",
    "mocha",
    "ava",
    "rspec",
    "phpunit",
    "ctest",
    "tox",
    "nox",
    "unittest",
    "playwright",
];
const PACKAGERS: [&str; 5] = ["npm", "pnpm", "yarn", "bun", "deno"];
const LANGUAGES: [&str; 6] = ["go", "dotnet", "swift", "mix", "flutter", "dart"];
const READERS: [&str; 34] = [
    "cat", "grep", "egrep", "fgrep", "rg", "sed", "awk", "ls", "cd", "echo", "printf", "git",
    "head", "tail", "find", "fd", "rm", "cp", "mv", "mkdir", "touch", "less", "wc", "tee", "sort",
    "chmod", "test", "[", "[[", "gh", "curl", "export", "code", "diff",
];
const DRY: [&str; 7] = [
    "--no-run",
    "--list",
    "--help",
    "-h",
    "--version",
    "--collect-only",
    "--dry-run",
];
const PARTS: [&str; 16] = [
    "-p",
    "--package",
    "--lib",
    "--bin",
    "--bins",
    "--test",
    "--doc",
    "--example",
    "-k",
    "-t",
    "-g",
    "--grep",
    "-run",
    "--filter",
    "--testNamePattern",
    "--test-name-pattern",
];
const VALUED: [&str; 12] = [
    "-j",
    "--jobs",
    "--features",
    "-F",
    "--target",
    "--profile",
    "--manifest-path",
    "-C",
    "-c",
    "--config",
    "-n",
    "--reporter",
];

type Found = (bool, u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub command: String,
    pub wide: u64,
    pub known: bool,
    pub alone: bool,
    pub asked: Option<String>,
    pub most: Option<usize>,
}

fn named(word: &str) -> bool {
    let word = word.to_lowercase();
    NAMED.iter().any(|name| word.contains(name))
}

fn places(rest: &[String]) -> Vec<&str> {
    let mut found = Vec::new();
    let mut words = rest.iter().map(String::as_str);
    while let Some(word) = words.next() {
        match word {
            flag if VALUED.contains(&flag) => {
                words.next();
            }
            flag if flag.starts_with('-') => {}
            place => found.push(place),
        }
    }
    found
}

fn picks(rest: &[String]) -> bool {
    rest.iter().any(|word| {
        let flag = word.split_once('=').map_or(word.as_str(), |(flag, _)| flag);
        PARTS.contains(&flag)
    })
}

fn extent(rest: &[String], skipped: usize) -> u64 {
    let chosen = places(rest);
    let mut chosen = chosen.iter().skip(skipped);
    let part = picks(rest) || chosen.any(|place| !place.contains("..."));
    if part { PART } else { WHOLE }
}

fn inside<'a>(name: &str, rest: &'a [String]) -> Option<&'a [String]> {
    let first = rest.first().map_or("", String::as_str);
    let after = |count: usize| rest.get(count..);
    match name {
        "timeout" => {
            let flags = rest.iter().take_while(|word| word.starts_with('-')).count();
            after(flags + 1)
        }
        "npx" | "bunx" => after(rest.iter().take_while(|word| word.starts_with('-')).count()),
        "uv" | "poetry" | "pipenv" | "bundle" if matches!(first, "run" | "exec") => after(1),
        "npm" | "pnpm" | "yarn" if matches!(first, "exec" | "dlx") => after(1),
        name if name.starts_with("python") && first == "-m" => after(1),
        _ => None,
    }
}

fn packaged(rest: &[String]) -> Option<Found> {
    let places = places(rest);
    let skipped = match (places.first()?, places.get(1)) {
        (&"run", Some(script)) if named(script) => 2,
        (&("test" | "t"), _) => 1,
        (script, _) if *script != "run" && named(script) => 1,
        _ => return None,
    };
    Some((true, extent(rest, skipped)))
}

fn cargo(rest: &[String]) -> Option<Found> {
    let own = rest.iter().take_while(|word| *word != "--").count();
    let rest: Vec<String> = rest[..own]
        .iter()
        .filter(|word| !word.starts_with('+'))
        .cloned()
        .collect();
    match places(&rest)[..] {
        ["test" | "t", ..] => Some((true, extent(&rest, 1))),
        ["nextest", ..] => Some((true, extent(&rest, 2))),
        _ => None,
    }
}

fn found(words: &[String]) -> Option<Found> {
    let (name, rest) = program(words)?;
    if let Some(inner) = inside(name, rest) {
        return found(inner);
    }
    if READERS.contains(&name) || rest.iter().any(|word| DRY.contains(&word.as_str())) {
        return None;
    }
    let first = places(rest).first().copied().unwrap_or_default();
    match name {
        name if BUILDERS.contains(&name) => {
            let goals = places(rest);
            let whole = goals.iter().any(|goal| GOALS.contains(goal));
            let part = || goals.iter().any(|goal| named(goal)).then_some((true, PART));
            whole.then_some((true, GATE)).or_else(part)
        }
        "cargo" => cargo(rest),
        name if PACKAGERS.contains(&name) => packaged(rest),
        name if LANGUAGES.contains(&name) => (first == "test").then(|| (true, extent(rest, 1))),
        "node" if rest.iter().any(|word| word == "--test") => {
            let part = !places(rest).is_empty();
            Some((true, if part { PART } else { WHOLE }))
        }
        name if RUNNERS.contains(&name) => Some((
            true,
            extent(rest, usize::from(matches!(first, "run" | "test"))),
        )),
        name => (named(name) || named(first)).then_some((false, PART)),
    }
}

fn most(words: &[String]) -> Option<usize> {
    let (name, rest) = program(words)?;
    if !matches!(name, "head" | "tail") {
        return None;
    }
    let count = |word: &String| {
        let digits = word.trim_start_matches("--lines=").trim_start_matches("-n");
        digits.trim_start_matches('-').parse().ok()
    };
    Some(rest.iter().find_map(count).unwrap_or(PRINTED))
}

fn asked(words: &[String]) -> Option<String> {
    let (name, rest) = program(words)?;
    let said = rest.join(" ");
    let at = said.find(LOOSE)?;
    (name == "echo").then(|| said[..at].to_string())
}

fn shown(words: &[String]) -> String {
    let plain = |word: &String| word.replace(LOOSE, "*");
    let words: Vec<String> = words.iter().map(plain).collect();
    cut(&words.join(" "), COMMAND)
}

pub fn run(command: &str) -> Option<Run> {
    let steps = steps(command);
    let all: Vec<(usize, Found)> = steps
        .iter()
        .enumerate()
        .filter_map(|(at, (_, words))| Some((at, found(words)?)))
        .collect();
    let wide = all.iter().map(|(_, (_, wide))| *wide).max()?;
    let (at, (known, _)) = *all.iter().find(|(_, (_, each))| *each == wide)?;
    let after = || {
        steps[at + 1..]
            .iter()
            .filter(|(_, words)| !words.is_empty())
    };
    let next = after().next().filter(|_| command.contains("$?"));
    Some(Run {
        command: shown(&steps[at].1),
        wide,
        known,
        alone: after().all(|(by, _)| by == "&&"),
        asked: next.and_then(|(_, words)| asked(words)),
        most: steps.iter().filter_map(|(_, words)| most(words)).min(),
    })
}
