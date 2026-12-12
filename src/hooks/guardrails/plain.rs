mod git;
mod programs;
mod split;

use crate::tools::reading::reads_words;

pub fn plain(command: &str) -> bool {
    split::segments(command).is_some_and(|segments| {
        segments.iter().all(|owned| {
            let words: Vec<&str> = owned.iter().map(String::as_str).collect();
            simple(&words)
        })
    })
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
        [program, rest @ ..] => programs::reads(program, rest),
        [] => false,
    }
}

#[cfg(test)]
mod tests;
