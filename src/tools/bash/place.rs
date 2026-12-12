use super::super::args;

const MARK: &str = "\u{1e}cwd=";

pub(super) fn wrapped(command: &str) -> String {
    format!("{command}\n__status=$?\nprintf '\\n\\036cwd=%s\\n' \"$(pwd -P)\"\nexit $__status")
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
mod tests {
    use super::*;

    #[test]
    fn the_folder_a_command_ends_in_is_read_off_its_output() {
        let (printed, folder) = split("hi\n\n\u{1e}cwd=/work/app\n");
        assert_eq!(printed, "hi\n");
        assert_eq!(folder.as_deref(), Some("/work/app"));
        assert_eq!(split("no mark"), ("no mark".to_string(), None));
        assert!(wrapped("make").starts_with("make\n__status=$?"));
    }

    #[test]
    fn a_leading_cd_names_where_the_command_runs() {
        let at = |command: &str| entered("/work/app", command);
        assert_eq!(at("ls"), "/work/app");
        assert_eq!(at("cd sub && make"), "/work/app/sub");
        assert_eq!(at("cd '/tmp/x'; ls"), "/tmp/x");
        assert_eq!(at("cd .. && ls"), "/work");
        assert_eq!(at("cd ../.. && ls"), "/");
        assert_eq!(target("cd ~ && ls"), None);
        assert_eq!(target("cd app/x && make"), Some("app/x"));
    }
}
