use super::super::args;

const MARK: &str = "\u{1e}cwd=";
const NO_PIPEFAIL: &str = "\u{1e}nopipefail";
const PIPEFAIL: &str =
    "if (set -o pipefail) 2>/dev/null; then set -o pipefail; else __unpiped=1; fi\n";
const SIGPIPE: &str = "[ \"$__status\" -ne 141 ] || [ -n \"${__unpiped:-}\" ] || __status=0\n";
const UNPIPED: &str = "[ -z \"${__unpiped:-}\" ] || printf '\\036nopipefail\\n'\n";

pub(super) fn wrapped(command: &str, piped: bool) -> String {
    let (before, after) = match piped {
        true => (PIPEFAIL, SIGPIPE),
        false => ("", ""),
    };
    format!(
        "{before}{command}\n__status=$?\n{after}printf '\\n\\036cwd=%s\\n' \"$(pwd -P 2>/dev/null)\"\n{UNPIPED}exit $__status"
    )
}

pub(super) fn unpiped(text: &str) -> bool {
    text.rfind(MARK)
        .is_some_and(|at| text[at..].lines().any(|line| line == NO_PIPEFAIL))
}

pub(super) fn split(text: &str) -> (String, Option<String>) {
    let Some(at) = text.rfind(MARK) else {
        return (text.to_string(), None);
    };
    let printed = text[..at].strip_suffix('\n').unwrap_or(&text[..at]);
    let rest = &text[at + MARK.len()..];
    let folder = rest.lines().next().unwrap_or_default().trim();
    let folder = (!folder.is_empty()).then(|| folder.to_string());
    (printed.to_string(), folder)
}

pub(super) fn target(command: &str) -> Option<&str> {
    let rest = command.trim_start().strip_prefix("cd")?;
    if !rest.is_empty() && !rest.starts_with([' ', '\t', '&', ';', '|', '\n']) {
        return None;
    }
    let target = rest
        .split(['&', ';', '|', '\n'])
        .next()
        .unwrap_or_default()
        .trim()
        .trim_matches(['\'', '"']);
    match target {
        "" => Some("~"),
        "-" => None,
        named => Some(named),
    }
}

pub(in crate::tools) fn ahead(command: &str) -> Option<&str> {
    let target = target(command)?;
    let after = command.find(target)? + target.len();
    let rest = command[after..].trim_start_matches(['\'', '"', ' ', '\t']);
    let known = !target.starts_with(['/', '~']) && !target.contains(['$', '`', '\\']);
    (known && !rest.starts_with("||")).then_some(target)
}

pub(super) fn entered(current: &str, command: &str) -> String {
    match target(command) {
        None => current.to_string(),
        Some(home) if home.starts_with('~') => home.to_string(),
        Some(unknown) if unknown.contains(['$', '`']) => current.to_string(),
        Some(absolute) if absolute.starts_with('/') => normal(absolute),
        Some(relative) => normal(&args::resolve(current, relative)),
    }
}

fn normal(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    format!("/{}", parts.join("/"))
}

#[cfg(test)]
mod tests;
