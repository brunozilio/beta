use super::{base, program, steps};

const SHELLS: [&str; 5] = ["sh", "bash", "dash", "zsh", "ksh"];
const ENDINGS: [&str; 2] = [": command not found", ": not found"];

fn told(line: &str) -> Option<&str> {
    let said = ENDINGS.iter().find_map(|end| line.strip_suffix(end))?;
    let (shell, rest) = said.split_once(": ")?;
    let (number, name) = rest
        .strip_prefix("line ")
        .unwrap_or(rest)
        .split_once(": ")?;
    let numbered = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    (numbered && SHELLS.contains(&base(shell))).then_some(name)
}

pub fn missing<'a>(command: &str, printed: &'a str) -> Option<&'a str> {
    let all = steps(command);
    let ran = |name: &str| {
        let mut named = all.iter().filter_map(|(_, words)| program(words));
        named.any(|(each, _)| each == name)
    };
    printed.lines().filter_map(told).find(|name| ran(name))
}

#[cfg(test)]
mod tests;
