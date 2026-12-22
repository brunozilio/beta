use super::secrets::lexer::{Token, tokens};

pub use toolbox::shell::{base, program, verb};

const SHELLS: [&str; 5] = ["sh", "bash", "zsh", "dash", "ksh"];
const EXECUTES: [&str; 3] = ["-exec", "-execdir", "-ok"];
const DEPTH: usize = 3;
const WRAPPERS: [&str; 17] = [
    "time", "command", "builtin", "exec", "sudo", "doas", "env", "nohup", "nice", "xargs",
    "timeout", "stdbuf", "setsid", "ionice", "chronic", "flock", "taskset",
];

pub fn launched(words: &[String]) -> Vec<(&str, &[String])> {
    let Some((name, rest)) = program(words) else {
        return Vec::new();
    };
    let wrapped = name.starts_with('-') || WRAPPERS.contains(&name);
    let mut found = vec![(name, rest)];
    if wrapped {
        let named = rest
            .iter()
            .enumerate()
            .filter(|(_, word)| !word.starts_with('-'));
        found.extend(named.map(|(at, word)| (base(word), &rest[at + 1..])));
    }
    found
}

pub fn runs(words: &[String]) -> Vec<(&str, &[String])> {
    let mut found = launched(words);
    let after = words.iter().enumerate();
    let after = after.filter(|(_, word)| EXECUTES.contains(&word.as_str()));
    found.extend(after.filter_map(|(at, _)| Some((base(words.get(at + 1)?), &words[at + 2..]))));
    found
}

pub fn all(command: &str) -> Vec<Vec<String>> {
    nested(command, DEPTH)
}

fn nested(command: &str, depth: usize) -> Vec<Vec<String>> {
    let mut all = vec![Vec::new()];
    let mut target = false;
    for token in tokens(command) {
        match token {
            Token::Word(_) if std::mem::take(&mut target) => {}
            Token::Word(word) => all.last_mut().map_or((), |words| words.push(word)),
            Token::Break => all.push(Vec::new()),
            Token::ReadFrom | Token::NotRead => target = true,
        }
    }
    all.retain(|words| !words.is_empty());
    if depth == 0 {
        return all;
    }
    let scripts: Vec<String> = all.iter().flat_map(|words| scripts(words)).collect();
    for script in scripts {
        all.extend(nested(&script, depth - 1));
    }
    all
}

pub fn layers(command: &str) -> Vec<String> {
    let mut found = vec![command.to_string()];
    let mut from = 0;
    for _ in 0..DEPTH {
        let fresh: Vec<String> = found[from..]
            .iter()
            .flat_map(|layer| nested(layer, 0))
            .flat_map(|words| scripts(&words))
            .collect();
        from = found.len();
        found.extend(fresh);
    }
    found
}

fn scripts(words: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let rest = &words[at + 1..];
        match base(word) {
            "eval" => found.push(rest.join(" ")),
            shell if SHELLS.contains(&shell) => found.extend(script(rest).cloned()),
            _ => {}
        }
    }
    found
}

fn script(rest: &[String]) -> Option<&String> {
    let flag =
        |word: &String| word.starts_with('-') && !word.starts_with("--") && word.contains('c');
    rest.get(rest.iter().position(flag)? + 1)
}

#[cfg(test)]
mod tests;
