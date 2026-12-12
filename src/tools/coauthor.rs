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
hooks=$(GIT_CONFIG_COUNT=$((${GIT_CONFIG_COUNT:-1} - 1)) git config --type=path --get core.hooksPath)
[ -n "$hooks" ] || hooks=$(git rev-parse --git-common-dir)/hooks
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
mod tests {
    use super::{HOOKS, hooked, install, mark, script};
    use sdk::ports::Files;
    use testkit::Memory;

    #[test]
    fn the_hook_signs_only_a_commit_the_agent_makes_and_hands_on_to_the_repository_hook() {
        let script = script();
        assert!(script.contains(&format!("[ -n \"${{{}:-}}\" ]", mark())));
        assert!(script.contains(&format!("--trailer '{}'", sys::brand::trailer())));
        assert!(script.contains("exec \"$hooks/$name\" \"$@\""));
        assert!(!script.contains("{mark}") && !script.contains("{trailer}"));
    }

    #[test]
    fn every_hook_is_written_once_and_made_runnable() {
        let disk = Memory::default();
        disk.output(0, "");
        assert_eq!(install(&disk, &disk, "/h").unwrap(), "/h/git-hooks");
        for name in HOOKS {
            assert_eq!(
                disk.read(&format!("/h/git-hooks/{name}")).unwrap(),
                script()
            );
        }
        assert_eq!(disk.commands(), vec!["/bin/chmod 755 ./*"]);
        disk.output(1, "denied");
        assert!(install(&disk, &disk, "/h").unwrap_err().contains("denied"));
    }

    #[test]
    fn the_hooks_folder_is_added_after_the_settings_already_given() {
        let mut variables = vec![("PATH".to_string(), "/bin".to_string())];
        hooked(&mut variables, "/h/git-hooks");
        assert_eq!(&variables[1].0, "GIT_CONFIG_KEY_0");
        assert_eq!(
            variables[3],
            ("GIT_CONFIG_COUNT".to_string(), "1".to_string())
        );
        let mut given = vec![("GIT_CONFIG_COUNT".to_string(), "2".to_string())];
        hooked(&mut given, "/h/git-hooks");
        assert_eq!(
            given[0],
            ("GIT_CONFIG_KEY_2".to_string(), "core.hooksPath".to_string())
        );
        assert_eq!(given[1].1, "/h/git-hooks");
        assert_eq!(given[2].1, "3");
    }
}
