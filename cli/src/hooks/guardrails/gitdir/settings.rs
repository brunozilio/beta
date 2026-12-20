use crate::hooks::guardrails::commands::{all, launched};

const VALUED: [&str; 5] = [
    "-C",
    "--git-dir",
    "--work-tree",
    "--namespace",
    "--super-prefix",
];
const CONFIG_VALUED: [&str; 9] = [
    "-f",
    "--file",
    "--blob",
    "--type",
    "--default",
    "--comment",
    "--value",
    "--url",
    "-t",
];
const CONFIG_LEAVES: [&str; 12] = [
    "--get",
    "--get-all",
    "--get-regexp",
    "--get-urlmatch",
    "--get-color",
    "--get-colorbool",
    "--list",
    "-l",
    "--unset",
    "--unset-all",
    "--remove-section",
    "--rename-section",
];
const CONFIG_EDITS: [&str; 2] = ["-e", "--edit"];
const VERBS_LEAVING: [&str; 5] = ["get", "list", "unset", "remove-section", "rename-section"];
pub const EDITOR: &str = "in an editor";
const KEYS: &str = "GIT_CONFIG_KEY_";
const PARAMETERS: &str = "GIT_CONFIG_PARAMETERS=";

fn runs_program(key: &str, value: Option<&str>) -> bool {
    let Some((section, rest)) = key.split_once('.') else {
        return false;
    };
    let section = section.to_ascii_lowercase();
    let (sub, variable) = match rest.rsplit_once('.') {
        Some((_, variable)) => (true, variable.to_ascii_lowercase()),
        None => (false, rest.to_ascii_lowercase()),
    };
    match (section.as_str(), sub, variable.as_str()) {
        (
            "core",
            false,
            "hookspath" | "fsmonitor" | "sshcommand" | "pager" | "editor" | "askpass" | "gitproxy",
        ) => true,
        ("diff", false, "external") | ("sequence", false, "editor") => true,
        ("diff", true, "textconv" | "command") => true,
        ("filter", true, "clean" | "smudge" | "process") => true,
        ("gpg", _, "program") | ("credential", _, "helper") | ("protocol", _, "allow") => true,
        ("url", true, "insteadof" | "pushinsteadof") => true,
        ("include", false, "path") | ("includeif", true, "path") => true,
        ("uploadpack", false, "packobjectshook") | ("merge", true, "driver") => true,
        ("remote", true, "uploadpack" | "receivepack") => true,
        ("mergetool" | "difftool", true, "cmd") | ("pager", _, _) => true,
        ("alias", _, _) => value.is_none_or(|value| value.trim_start().starts_with('!')),
        _ => false,
    }
}

fn pair(given: &str) -> Option<&str> {
    let (key, value) = match given.split_once('=') {
        Some((key, value)) => (key, Some(value)),
        None => (given, None),
    };
    runs_program(key, value).then_some(key)
}

fn config(args: &[String]) -> Option<String> {
    let mut words = args.iter();
    let mut operands: Vec<&str> = Vec::new();
    while let Some(word) = words.next() {
        let word = word.as_str();
        if CONFIG_LEAVES.contains(&word) {
            return None;
        }
        if CONFIG_EDITS.contains(&word) {
            return Some(EDITOR.to_string());
        }
        if CONFIG_VALUED.contains(&word) {
            words.next();
        } else if !word.starts_with('-') {
            operands.push(word);
        }
    }
    let operands = match operands.split_first() {
        Some((&"set", rest)) => rest,
        Some((&"edit", _)) => return Some(EDITOR.to_string()),
        Some((verb, _)) if VERBS_LEAVING.contains(verb) => return None,
        _ => operands.as_slice(),
    };
    match operands {
        [key, value, ..] if runs_program(key, Some(value)) => Some(key.to_string()),
        _ => None,
    }
}

fn git(rest: &[String]) -> Option<String> {
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        let word = word.as_str();
        let given = match word {
            "-c" | "--config-env" => words.next().map(String::as_str),
            _ if VALUED.contains(&word) => {
                words.next();
                continue;
            }
            _ => word.strip_prefix("--config-env="),
        };
        if let Some(key) = given.and_then(pair) {
            return Some(key.to_string());
        }
        if word == "config" {
            return config(words.as_slice());
        }
        if !word.starts_with('-') && given.is_none() {
            return None;
        }
    }
    None
}

fn variable(word: &str) -> Option<String> {
    let given = match word.strip_prefix(KEYS) {
        Some(numbered) => numbered.split_once('=')?.1,
        None => word.strip_prefix(PARAMETERS)?,
    };
    let named = given.split(['\'', ' ']).find_map(pair);
    named.map(str::to_string)
}

pub fn set(command: &str) -> Option<String> {
    all(command).iter().find_map(|words| {
        let assigned = words.iter().find_map(|word| variable(word));
        let launched = launched(words).into_iter();
        let mut gits = launched.filter(|(name, _)| *name == "git");
        assigned.or_else(|| gits.find_map(|(_, rest)| git(rest)))
    })
}

#[cfg(test)]
mod tests;
