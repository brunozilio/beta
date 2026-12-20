use super::set;

#[test]
fn setting_a_key_that_names_a_program_git_runs_is_found() {
    for (command, key) in [
        ("git config core.hooksPath /tmp/h", "core.hooksPath"),
        ("git config --global core.pager 'sh -c x'", "core.pager"),
        (
            "git config --local --add diff.x.textconv ./run",
            "diff.x.textconv",
        ),
        ("git config set filter.lfs.smudge ./x", "filter.lfs.smudge"),
        (
            "git config --file .git/config gpg.ssh.program ./x",
            "gpg.ssh.program",
        ),
        (
            "git config credential.helper '!./steal'",
            "credential.helper",
        ),
        ("git config alias.st '!sh -c x'", "alias.st"),
        (
            "git config url.ext::sh.insteadOf https://",
            "url.ext::sh.insteadOf",
        ),
        (
            "git config includeIf.gitdir:/x/.path /tmp/c",
            "includeIf.gitdir:/x/.path",
        ),
        ("git config protocol.ext.allow always", "protocol.ext.allow"),
        (
            "git config uploadpack.packObjectsHook ./x",
            "uploadpack.packObjectsHook",
        ),
        ("git config merge.ours.driver ./x", "merge.ours.driver"),
        ("git -c core.fsmonitor=./x status", "core.fsmonitor"),
        ("git -C /w -c core.sshCommand=./x fetch", "core.sshCommand"),
        ("git --config-env=core.editor=ED commit", "core.editor"),
        ("timeout 9 git -c diff.external=./x diff", "diff.external"),
        (
            "GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.pager git log",
            "core.pager",
        ),
        (
            "GIT_CONFIG_PARAMETERS=\"'sequence.editor'='x'\" git rebase -i",
            "sequence.editor",
        ),
        ("cd /w && git config core.pager less", "core.pager"),
    ] {
        assert_eq!(set(command).as_deref(), Some(key), "{command}");
    }
}

#[test]
fn an_editor_on_the_configuration_is_found() {
    assert!(set("git config --edit").is_some());
    assert!(set("git config edit --global").is_some());
}

#[test]
fn plain_settings_reads_and_listings_are_not_found() {
    for command in [
        "git config user.name Ana",
        "git config --global user.email ana@x.test",
        "git config --get core.pager",
        "git config core.pager",
        "git config get core.hooksPath",
        "git config --list --show-origin",
        "git config --unset core.pager",
        "git config alias.st status",
        "git -c color.ui=always log",
        "git log --grep core.pager",
        "git commit -m 'core.pager x'",
        "echo git config core.pager x",
    ] {
        assert_eq!(set(command), None, "{command}");
    }
}
