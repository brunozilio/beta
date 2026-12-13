use super::super::args;

const MARK: &str = "\u{1e}cwd=";

pub(super) fn wrapped(command: &str) -> String {
    format!(
        "{command}\n__status=$?\nprintf '\\n\\036cwd=%s\\n' \"$(pwd -P 2>/dev/null)\"\nexit $__status"
    )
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
    let rest = command.trim_start().strip_prefix("cd ")?;
    let target = rest
        .split(['&', ';', '|', '\n'])
        .next()
        .unwrap_or_default()
        .trim()
        .trim_matches(['\'', '"']);
    (!matches!(target, "" | "~" | "-")).then_some(target)
}

pub(super) fn entered(current: &str, command: &str) -> String {
    match target(command) {
        None => current.to_string(),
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
