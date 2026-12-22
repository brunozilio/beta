pub(crate) mod flags;
mod git;
mod named;
mod programs;
mod scripts;
mod split;

use crate::tools::reading::reads_words;

pub use named::named;

pub fn refusal(command: &str) -> Option<String> {
    let Some(segments) = split::segments(command) else {
        return Some(
            "a substitution, variable, subshell or redirection, or a word the shell would rewrite (braces, `~`, `$'...'`, a glob that could become an option)"
                .to_string(),
        );
    };
    segments
        .iter()
        .find(|segment| !simple(&segment.borrowed(), segment.globbed()))
        .map(|segment| format!("`{}`", segment.words.join(" ")))
}

pub fn reads(command: &str) -> bool {
    split::segments(command).is_some_and(|segments| {
        segments
            .iter()
            .all(|segment| reading(&segment.borrowed(), segment.globbed()))
    })
}

fn only(command: &str) -> Option<split::Segment> {
    let mut segments = split::segments(command)?;
    let only = segments.pop().filter(|_| segments.is_empty())?;
    only.inputs.is_empty().then_some(only)
}

pub fn words(command: &str) -> Option<Vec<String>> {
    only(command).map(|only| only.words)
}

pub fn expanded(command: &str, words: usize) -> Vec<(usize, usize)> {
    let mut found = only(command).map_or(Vec::new(), |only| only.patterns);
    found.retain(|(word, _)| *word < words);
    found
}

fn reading(words: &[&str], globbed: bool) -> bool {
    match words {
        ["git", rest @ ..] => git::reads(rest),
        _ => simple(words, globbed),
    }
}

fn simple(words: &[&str], globbed: bool) -> bool {
    if reads_words(words) {
        return true;
    }
    if words.iter().any(|word| word.starts_with("--output")) {
        return false;
    }
    match words {
        ["git", rest @ ..] => git::plain(rest),
        ["gh", rest @ ..] => programs::gh(rest),
        ["xargs", rest @ ..] => programs::xargs(rest),
        ["uniq", ..] if globbed => false,
        [program, rest @ ..] => programs::reads(program, rest),
        [] => false,
    }
}

#[cfg(test)]
mod tests;
