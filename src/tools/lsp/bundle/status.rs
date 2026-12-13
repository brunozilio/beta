use super::{Bundle, Runtime};
use json::Value;
use sdk::ports::Shell;

const JAVA_WAIT_MS: u64 = 15_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Installed(String),
    Configured(String),
    Available,
    Missing(String),
}

fn words(entry: &Value) -> Vec<&str> {
    let command = entry.get("command").and_then(Value::as_str);
    let args = entry
        .get("args")
        .and_then(Value::as_array)
        .unwrap_or_default();
    let args = args.iter().filter_map(Value::as_str);
    command.into_iter().chain(args).collect()
}

fn installed(entry: &Value, folder: &str) -> Option<String> {
    let inside = format!("{folder}/");
    words(entry).into_iter().find_map(|word| {
        let at = word.find(&inside)?;
        let version = word[at + inside.len()..].split('/').next()?;
        (!version.is_empty() && version != "data").then(|| version.to_string())
    })
}

pub fn java_major(said: &str) -> Option<u32> {
    let (_, rest) = said.split_once("version \"")?;
    let quoted = rest.split('"').next()?;
    let release = quoted.strip_prefix("1.").unwrap_or(quoted);
    let digits: String = release.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn java(shell: &dyn Shell, folder: &str) -> Option<u32> {
    let said = shell.run("java -version 2>&1", folder, JAVA_WAIT_MS).ok()?;
    (said.status == 0).then(|| java_major(&said.text)).flatten()
}

fn runtime(bundle: &Bundle, shell: &dyn Shell, home: &str) -> State {
    let Runtime::Java(least) = bundle.runtime else {
        return State::Available;
    };
    match java(shell, home) {
        Some(found) if found >= least => State::Available,
        Some(found) => State::Missing(format!("needs Java {least}+, found {found}")),
        None => State::Missing(format!("needs Java {least}+, found none")),
    }
}

pub fn state(bundle: &Bundle, config: &Value, home: &str, shell: &dyn Shell) -> State {
    let configured = config.get("lsp").and_then(|lsp| lsp.get(bundle.language));
    let Some(entry) = configured else {
        return runtime(bundle, shell, home);
    };
    let server = bundle.manifest().map(|manifest| manifest.server);
    let folder = format!("{home}/lsp/{}", server.unwrap_or_default());
    match installed(entry, &folder) {
        Some(version) => State::Installed(version),
        None => State::Configured(words(entry).first().unwrap_or(&"").to_string()),
    }
}

#[cfg(test)]
mod tests;
