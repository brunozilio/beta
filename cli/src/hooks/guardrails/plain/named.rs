use super::programs::{ECHOES, XARGS_VALUES};
use super::split;
use crate::hooks::guardrails::resolve;

const UNREAD: [&str; 3] = ["/dev/null", "/dev/stdin", "-"];
const NO_FILES: [&str; 20] = [
    "arch", "id", "nproc", "seq", "date", "which", "type", "command", "uname", "whoami", "true",
    "pwd", "env", "printenv", "basename", "dirname", "tr", "docker", "gh", "aws",
];
const PATTERNED: [&str; 5] = ["grep", "egrep", "fgrep", "rg", "fd"];
const PATTERNS: [&str; 2] = ["-e", "--regexp"];
const PATTERN_FILES: [&str; 3] = ["-f", "--file", "--ignore-file"];
const UNPATTERNED: [&str; 2] = ["--files", "--type-list"];
const SEPARATORS: [(&str, &str); 3] = [("cut", "-d"), ("sort", "-t"), ("column", "-s")];
const AWK_VALUES: [&str; 2] = ["-F", "-v"];
const GIT_VALUES: [&str; 12] = [
    "-S",
    "-G",
    "-n",
    "--grep",
    "--author",
    "--committer",
    "--max-count",
    "--since",
    "--until",
    "--format",
    "--pretty",
    "--date",
];
const HOME: &str = "~";

pub fn named(command: &str, place: &str) -> Vec<String> {
    let Some(segments) = split::segments(command) else {
        return Vec::new();
    };
    let fed = segments
        .iter()
        .any(|segment| segment.words.first().is_some_and(|word| word == "xargs"));
    let mut base = resolve(place, "");
    let mut found = Vec::new();
    for segment in &segments {
        let words = segment.borrowed();
        if let ["cd"] = words.as_slice() {
            found.push(HOME.to_string());
            return found;
        }
        let read = operands(&words, fed);
        let inputs = segment.inputs.iter().map(String::as_str);
        let read = read.into_iter().chain(inputs);
        found.extend(
            read.filter(|word| !UNREAD.contains(word))
                .map(|word| resolve(&base, word)),
        );
        if let ["cd", folder] = words.as_slice()
            && *folder != "-"
        {
            base = resolve(&base, folder);
        }
    }
    found
}

fn operands<'a>(words: &[&'a str], fed: bool) -> Vec<&'a str> {
    match words {
        ["git", rest @ ..] => git(rest),
        ["xargs", rest @ ..] => xargs(rest, fed),
        ["awk" | "gawk" | "mawk", rest @ ..] => {
            skipping(rest, &AWK_VALUES).into_iter().skip(1).collect()
        }
        ["jq", rest @ ..] => loose(rest).into_iter().skip(1).collect(),
        [program, rest @ ..] if ECHOES.contains(program) => match fed {
            true => loose(rest),
            false => Vec::new(),
        },
        [program, ..] if NO_FILES.contains(program) => Vec::new(),
        [_, "--version"] => Vec::new(),
        [program, rest @ ..] if PATTERNED.contains(program) => patterned(program, rest),
        [program, rest @ ..] => separated(program, rest),
        [] => Vec::new(),
    }
}

fn loose<'a>(words: &[&'a str]) -> Vec<&'a str> {
    words
        .iter()
        .filter(|word| !word.starts_with('-'))
        .copied()
        .collect()
}

fn skipping<'a>(words: &[&'a str], valued: &[&str]) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        if valued.contains(word) {
            words.next();
        } else if !word.starts_with('-') {
            found.push(*word);
        }
    }
    found
}

fn separated<'a>(program: &str, words: &[&'a str]) -> Vec<&'a str> {
    let valued: Vec<&str> = SEPARATORS
        .iter()
        .filter(|(name, _)| *name == program)
        .map(|(_, flag)| *flag)
        .collect();
    skipping(words, &valued)
}

fn patterned<'a>(program: &str, words: &[&'a str]) -> Vec<&'a str> {
    let mut given = program == "rg" && words.iter().any(|word| UNPATTERNED.contains(word));
    let mut files = Vec::new();
    let mut operands = Vec::new();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        if PATTERNS.contains(word) {
            given = true;
            words.next();
        } else if PATTERN_FILES.contains(word) {
            given = true;
            files.extend(words.next().copied());
        } else if let Some(file) = word.strip_prefix("--file=") {
            given = true;
            files.push(file);
        } else if word.starts_with("--regexp=") {
            given = true;
        } else if !word.starts_with('-') {
            operands.push(*word);
        }
    }
    if !given && !operands.is_empty() {
        operands.remove(0);
    }
    files.extend(operands);
    files
}

fn git<'a>(words: &[&'a str]) -> Vec<&'a str> {
    match words {
        ["-C", folder, rest @ ..] => std::iter::once(*folder).chain(git(rest)).collect(),
        ["--no-pager", rest @ ..] => git(rest),
        ["grep", rest @ ..] => patterned("git", rest),
        [_, rest @ ..] => skipping(rest, &GIT_VALUES),
        [] => Vec::new(),
    }
}

fn xargs<'a>(words: &[&'a str], fed: bool) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(word) = words.get(at) {
        if !word.starts_with('-') {
            found.extend(operands(&words[at..], fed));
            break;
        }
        if XARGS_VALUES.contains(word) {
            if *word == "-a" {
                found.extend(words.get(at + 1).copied());
            }
            at += 1;
        }
        at += 1;
    }
    found
}

#[cfg(test)]
mod tests;
