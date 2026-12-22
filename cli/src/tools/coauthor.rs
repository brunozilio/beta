use sdk::ports::{Files, Shell};

const FOLDER: &str = "git-hooks";
const COUNT: &str = "GIT_CONFIG_COUNT";
const TIMEOUT_MS: u64 = 10_000;

pub const HOOKS: [&str; 23] = [
    "applypatch-msg",
    "pre-applypatch",
    "post-applypatch",
    "pre-commit",
    "pre-merge-commit",
    "prepare-commit-msg",
    "commit-msg",
    "post-commit",
    "pre-rebase",
    "post-checkout",
    "post-merge",
    "pre-push",
    "pre-receive",
    "update",
    "proc-receive",
    "post-receive",
    "post-update",
    "reference-transaction",
    "push-to-checkout",
    "pre-auto-gc",
    "post-rewrite",
    "sendemail-validate",
    "post-index-change",
];

const SCRIPT: &str = r#"#!/bin/sh
name=${0##*/}
if [ "$name" = prepare-commit-msg ] && [ -n "${{mark}:-}" ]; then
    git interpret-trailers --in-place --if-exists addIfDifferent --trailer '{trailer}' "$1" || exit 1
fi
here=$(cd "${0%/*}" && pwd -P)
hooks=$(GIT_CONFIG_COUNT=$((${GIT_CONFIG_COUNT:-1} - 1)) git config --type=path --get core.hooksPath 2>/dev/null)
[ -n "$hooks" ] || hooks=$(git rev-parse --git-common-dir 2>/dev/null)/hooks || exit 0
[ -x "$hooks/$name" ] || exit 0
[ "$(cd "$hooks" && pwd -P)" = "$here" ] && exit 0
exec "$hooks/$name" "$@"
"#;

pub fn mark() -> String {
    sys::brand::variable("AGENT")
}

pub fn script() -> String {
    SCRIPT
        .replace("{mark}", &mark())
        .replace("{trailer}", &sys::brand::trailer())
}

pub fn install(files: &dyn Files, shell: &dyn Shell, home: &str) -> Result<String, String> {
    let folder = format!("{home}/{FOLDER}");
    let script = script();
    for name in HOOKS {
        let path = format!("{folder}/{name}");
        if files.read(&path).ok().as_deref() != Some(script.as_str()) {
            files.write(&path, &script)?;
        }
    }
    let made = shell.run("/bin/chmod 755 ./*", &folder, TIMEOUT_MS)?;
    match made.status {
        0 => Ok(folder),
        _ => Err(format!(
            "the git hooks in {folder} could not be made runnable: {}",
            made.text.trim()
        )),
    }
}

pub fn hooked(variables: &mut Vec<(String, String)>, folder: &str) {
    let given = variables.iter().find(|(name, _)| name == COUNT);
    let count = given.and_then(|(_, value)| value.parse::<usize>().ok());
    let count = count.unwrap_or(0);
    variables.retain(|(name, _)| name != COUNT);
    variables.push((
        format!("GIT_CONFIG_KEY_{count}"),
        "core.hooksPath".to_string(),
    ));
    variables.push((format!("GIT_CONFIG_VALUE_{count}"), folder.to_string()));
    variables.push((COUNT.to_string(), (count + 1).to_string()));
}

#[cfg(test)]
mod tests;
