mod git;
mod programs;
mod split;

use crate::tools::reading::reads_words;

pub fn refusal(command: &str) -> Option<String> {
    let Some(segments) = split::segments(command) else {
        return Some("a substitution, variable, subshell or redirection".to_string());
    };
    segments
        .iter()
        .find(|owned| {
            let words: Vec<&str> = owned.iter().map(String::as_str).collect();
            !simple(&words)
        })
        .map(|owned| format!("`{}`", owned.join(" ")))
}

pub fn reads(command: &str) -> bool {
    split::segments(command).is_some_and(|segments| {
        segments.iter().all(|owned| {
            let words: Vec<&str> = owned.iter().map(String::as_str).collect();
            reading(&words)
        })
    })
}

fn reading(words: &[&str]) -> bool {
    match words {
        ["git", rest @ ..] => reads_words(words) || git::reads(rest),
        ["xargs", rest @ ..] => programs::xargs(rest).is_some_and(reading),
        _ => simple(words),
    }
}

fn simple(words: &[&str]) -> bool {
    if reads_words(words) {
        return true;
    }
    if words.iter().any(|word| word.starts_with("--output")) {
        return false;
    }
    match words {
        ["git", rest @ ..] => git::plain(rest),
        ["gh", rest @ ..] => programs::gh(rest),
        ["xargs", rest @ ..] => programs::xargs(rest).is_some_and(simple),
        [program, rest @ ..] => programs::reads(program, rest),
        [] => false,
    }
}

#[cfg(test)]
mod tests;
