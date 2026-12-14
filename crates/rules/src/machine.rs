const MACHINE_MODULES: [&str; 4] = ["fs", "process", "net", "env"];
const MACHINE_CALLS: [&str; 3] = ["io::stdin", "io::stdout", "io::stderr"];
const LENT_PORTS: [&str; 7] = [
    "files", "shell", "vault", "env", "browser", "callback", "launcher",
];
const LENT_TRAITS: [&str; 6] = [
    "Files::",
    "Shell::",
    "Vault::",
    "Environment::",
    "Browser::",
    "Callback::",
];

fn compact(source: &str) -> String {
    source.chars().filter(|c| !c.is_whitespace()).collect()
}

fn grouped(compact: &str) -> Vec<String> {
    let mut modules = Vec::new();
    for group in compact.split("std::{").skip(1) {
        let mut depth = 0usize;
        let mut item = String::new();
        for c in group.chars() {
            match c {
                '}' if depth == 0 => break,
                '{' => depth += 1,
                '}' => depth -= 1,
                ',' if depth == 0 => modules.push(std::mem::take(&mut item)),
                _ if depth == 0 => item.push(c),
                _ => {}
            }
        }
        modules.push(item);
    }
    modules
}

fn continues(rest: &str) -> bool {
    rest.chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
}

pub fn machine_uses(source: &str) -> Vec<String> {
    let compact = compact(source);
    let heads: Vec<String> = grouped(&compact)
        .iter()
        .map(|item| item.split("::").next().unwrap_or_default().to_string())
        .collect();
    let mut found: Vec<String> = MACHINE_MODULES
        .iter()
        .filter(|module| {
            let direct = format!("std::{module}");
            let named = compact.split(&direct).skip(1).any(|rest| !continues(rest));
            named || heads.iter().any(|head| head == *module)
        })
        .map(|module| format!("std::{module}"))
        .collect();
    found.extend(
        MACHINE_CALLS
            .iter()
            .filter(|call| compact.contains(*call))
            .map(|call| format!("std::{call}")),
    );
    found
}

fn calls_port(compact: &str, port: &str) -> bool {
    let mark = format!("{port}.");
    compact.match_indices(&mark).any(|(at, _)| {
        let before = compact[..at].chars().last();
        let after = &compact[at + mark.len()..];
        let method: String = after
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
            && !method.is_empty()
            && after[method.len()..].starts_with('(')
    })
}

pub fn port_calls(source: &str) -> Vec<String> {
    let compact = compact(source);
    let mut found: Vec<String> = LENT_TRAITS
        .iter()
        .filter(|name| compact.contains(*name))
        .map(|name| name.to_string())
        .collect();
    let called = LENT_PORTS.iter().filter(|port| calls_port(&compact, port));
    found.extend(called.map(|port| format!("{port}.<call>")));
    found
}

#[cfg(test)]
mod tests;
