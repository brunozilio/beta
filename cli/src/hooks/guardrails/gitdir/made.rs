const MAKES: &str = "$(mktemp ";
const UNSURE: [&str; 13] = [
    "eval", "source", "read", "declare", "typeset", "local", "printf", "mapfile", "ln", "link",
    "mv", "mount", "symlink",
];

fn words(text: &str) -> impl Iterator<Item = &str> {
    let part = |each: char| !(each.is_ascii_alphanumeric() || each == '_');
    text.split(part).filter(|word| !word.is_empty())
}

fn fresh(asked: &str) -> bool {
    let plain = |each: char| each.is_ascii_alphanumeric() || "/._- '\"=".contains(each);
    let mut asked_for = asked.split_whitespace();
    let folder = asked_for
        .clone()
        .any(|word| ["-d", "--directory"].contains(&word));
    folder
        && asked.chars().all(plain)
        && asked_for.all(|word| !word.starts_with("--dry") && !(short(word) && word.contains('u')))
}

fn short(word: &str) -> bool {
    word.starts_with('-') && !word.starts_with("--")
}

pub(super) fn folders(command: &str) -> Vec<String> {
    if words(command).any(|word| UNSURE.contains(&word)) {
        return Vec::new();
    }
    let starts = command.match_indices(MAKES).map(|(at, _)| at);
    let made = starts.filter_map(|at| {
        let before = command[..at].trim_end_matches('"').strip_suffix('=')?;
        let name = words(before).last().filter(|name| before.ends_with(name))?;
        let asked = &command[at + MAKES.len()..];
        let asked = &asked[..asked.find(')')?];
        fresh(asked).then(|| name.to_string())
    });
    made.filter(|name| once(command, name)).collect()
}

fn once(command: &str, name: &str) -> bool {
    let bytes = command.as_bytes();
    let part = |at: usize| {
        bytes
            .get(at)
            .is_some_and(|each| each.is_ascii_alphanumeric() || *each == b'_')
    };
    let mut set = 0;
    for (at, _) in command.match_indices(name) {
        let end = at + name.len();
        if part(end) || (at > 0 && part(at - 1)) {
            continue;
        }
        let used = command[..at].ends_with(['$', '-'])
            || (command[..at].ends_with("${") && command[end..].starts_with('}'));
        set += usize::from(!used);
    }
    set == 1
}

pub(super) fn below(folders: &[String], written: &str) -> bool {
    folders.iter().any(|name| {
        let rest = written
            .strip_prefix(&format!("${name}/"))
            .or_else(|| written.strip_prefix(&format!("${{{name}}}/")));
        rest.is_some_and(|rest| !rest.split('/').any(|part| part == "..") && !rest.contains('$'))
    })
}

#[cfg(test)]
mod tests;
