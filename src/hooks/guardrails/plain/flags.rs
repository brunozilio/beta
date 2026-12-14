pub fn short_has(word: &str, letters: &str) -> bool {
    shorts(word).is_some_and(|rest| rest.chars().any(|c| letters.contains(c)))
}

pub fn shorts(word: &str) -> Option<&str> {
    word.strip_prefix('-')
        .filter(|rest| !rest.is_empty() && !rest.starts_with('-'))
}

pub fn abbreviates(word: &str, flag: &str) -> bool {
    let name = word.split('=').next().unwrap_or(word);
    name.len() > 2 && name.starts_with("--") && (flag.starts_with(name) || name.starts_with(flag))
}

pub fn named(word: &str, flags: &[&str]) -> bool {
    let name = word.split('=').next().unwrap_or(word);
    flags.contains(&name)
}
